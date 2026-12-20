// Standalone Hyper-V backend for WSM Rust. Every mutating operation uses the
// stored GUID + marker + exact VM name, never a user-provided VM name.
use crate::wmi::{self,Obj,Scope,Val,R,one,quote};
use std::{fs,io::Write,os::windows::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf},process::Command,time::{SystemTime,UNIX_EPOCH,Instant},thread,time::Duration,sync::atomic::{AtomicBool,Ordering}};
use std::os::windows::process::CommandExt;
pub const GB:u64=1073741824;
pub fn err(e:impl std::fmt::Display)->String{e.to_string()}
pub fn sys(name:&str)->R<PathBuf>{Ok(PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot missing")?).join("System32").join(name))}
pub fn root()->R<PathBuf>{Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA missing")?).join("WindowsSandboxManagerRust").join("VMs"))}
fn wide(p:&Path)->Vec<u16>{use std::os::windows::ffi::OsStrExt;p.as_os_str().encode_wide().chain(Some(0)).collect()}
#[link(name="kernel32")]extern "system"{fn GetDriveTypeW(p:*const u16)->u32;fn GetDiskFreeSpaceExW(p:*const u16,a:*mut u64,b:*mut u64,c:*mut u64)->i32;fn GetVolumeInformationW(p:*const u16,n:*mut u16,nn:u32,serial:*mut u32,max:*mut u32,flags:*mut u32,fs:*mut u16,fsn:u32)->i32;fn MoveFileExW(old:*const u16,new:*const u16,flags:u32)->i32;fn GetCompressedFileSizeW(p:*const u16,high:*mut u32)->u32;fn SetLastError(code:u32);}
// Detect a visible VMConnect window owned by the process we launched. A
// successful process spawn alone does not mean the user can see the DVD prompt.
#[link(name="user32")]extern "system"{
 fn EnumWindows(cb:unsafe extern "system" fn(isize,isize)->i32,arg:isize)->i32;
 fn GetWindowThreadProcessId(hwnd:isize,pid:*mut u32)->u32;
 fn IsWindowVisible(hwnd:isize)->i32;
 fn GetWindowTextW(hwnd:isize,text:*mut u16,max:i32)->i32;
}
struct SetupConsole<'a>{pid:u32,name:&'a str,found:bool}
unsafe extern "system" fn setup_window(hwnd:isize,arg:isize)->i32{
 let search=&mut *(arg as *mut SetupConsole<'_>);let mut pid=0;
 GetWindowThreadProcessId(hwnd,&mut pid);
 if pid!=search.pid||IsWindowVisible(hwnd)==0{return 1}
 let mut title=[0u16;512];let n=GetWindowTextW(hwnd,title.as_mut_ptr(),title.len() as i32);
 if n>0&&String::from_utf16_lossy(&title[..n as usize]).contains(search.name){search.found=true;return 0}
 1
}
fn console_visible(pid:u32,name:&str)->bool{
 let mut search=SetupConsole{pid,name,found:false};
 unsafe{EnumWindows(setup_window,&mut search as *mut _ as isize);}search.found
}
fn setup_order(disk:String,dvd:Option<String>,mut boot_files:Vec<String>)->Vec<String>{
 if let Some(dvd)=dvd{vec![dvd,disk]}else{boot_files.push(disk);boot_files}
}
pub fn safe_dir(p:&Path)->R<()>{
 let s=p.to_str().ok_or("Invalid path")?;
 if s.len()<3||s.as_bytes()[1]!=b':'||s.as_bytes()[2]!=b'\\'||!s.as_bytes()[0].is_ascii_alphabetic()||p.components().any(|x|matches!(x,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("Use a local absolute disk path".into())}
 for a in p.ancestors(){let m=fs::symlink_metadata(a).map_err(err)?;if !m.is_dir()||m.file_attributes()&0x400!=0{return Err(format!("Unsafe or redirected folder: {}",a.display()));}}
 let r=Path::new(&s[..3]);let mut fsname=[0u16;64];unsafe{if GetDriveTypeW(wide(r).as_ptr())!=3||GetVolumeInformationW(wide(r).as_ptr(),std::ptr::null_mut(),0,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),fsname.as_mut_ptr(),64)==0{return Err("A fixed local disk is required".into())}}
 let t=String::from_utf16_lossy(&fsname[..fsname.iter().position(|&x|x==0).unwrap_or(64)]);if !matches!(t.as_str(),"NTFS"|"ReFS"){return Err("NTFS/ReFS required".into())}Ok(())
}
pub fn safe_file(p:&Path)->R<fs::Metadata>{safe_dir(p.parent().ok_or("Missing parent")?)?;let m=fs::symlink_metadata(p).map_err(err)?;if !m.is_file()||m.file_attributes()&0x400!=0{return Err("File is missing or redirected".into())}Ok(m)}
pub fn free(p:&Path,required:u64)->R<()> {safe_dir(p)?;let mut a=0;unsafe{if GetDiskFreeSpaceExW(wide(p).as_ptr(),&mut a,std::ptr::null_mut(),std::ptr::null_mut())==0{return Err(err(std::io::Error::last_os_error()));}}if a<required{Err(format!("Free space {:.1} GiB; need {:.1} GiB (temporary deployment reserve)",a as f64/GB as f64,required as f64/GB as f64))}else{Ok(())}}
pub fn size(p:&Path)->R<u64>{safe_file(p)?;allocated_size(p)}
// Move an app-owned downloaded file to a newly created local profile, without
// replacement or cross-volume copying. Never mount it as a host disk.
pub fn move_new(source:&Path,dest:&Path)->R<()>{
 safe_file(source)?;safe_dir(dest.parent().ok_or("Missing target directory")?)?;
 if dest.exists(){return Err("Target already exists; no file overwritten".into())}
 if unsafe{MoveFileExW(wide(source).as_ptr(),wide(dest).as_ptr(),8)}==0{return Err(err(std::io::Error::last_os_error()))}
 safe_file(dest)?;Ok(())
}
fn allocated_size(p:&Path)->R<u64>{let mut high=0;let path=wide(p);let low=unsafe{SetLastError(0);GetCompressedFileSizeW(path.as_ptr(),&mut high)};if low==u32::MAX&&std::io::Error::last_os_error().raw_os_error().unwrap_or(0)!=0{return Err("Cannot measure allocated file size".into())}Ok((high as u64)<<32|low as u64)}
fn folder_size(p:&Path)->R<u64>{safe_dir(p)?;folder_size_inner(p)}
fn folder_size_inner(p:&Path)->R<u64>{let mut total=0u64;for e in fs::read_dir(p).map_err(err)?{let p=e.map_err(err)?.path();let m=fs::symlink_metadata(&p).map_err(err)?;if m.file_attributes()&0x400!=0{return Err("Unexpected reparse point in VM folder".into())}total=total.checked_add(if m.is_dir(){folder_size_inner(&p)?}else if m.is_file(){allocated_size(&p)?}else{return Err("Unexpected VM folder object".into())}).ok_or("Size overflow")?;}Ok(total)}
pub fn budget(used:u64,limit:u64)->R<()> {if limit>0&&used>=limit.saturating_sub((limit/10).clamp(GB/4,2*GB)){Err(format!("Host budget reached: {:.2} / {:.2} GiB (not a hard quota)",used as f64/GB as f64,limit as f64/GB as f64))}else{Ok(())}}
pub fn unique()->String{format!("{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos())}
fn mode_ok(m:&str)->bool{matches!(m,"win10"|"win11"|"win11-21h2")}
fn builder_name(s:&str)->bool{s.strip_prefix("WSM-ImageBuilder-").map(safe_token)==Some(true)}
fn transition_state(n:u64)->bool{matches!(n,32770|32774|32773|32776|32777)}
fn invalid_state(e:&str)->bool{e.ends_with(": return 32775")||e.ends_with(": return 5")}
fn safe_token(s:&str)->bool{!s.is_empty()&&s.len()<100&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-')}
pub fn lock()->R<fs::File>{let r=root()?;fs::create_dir_all(&r).map_err(err)?;safe_dir(&r)?;fs::OpenOptions::new().read(true).write(true).create(true).share_mode(0).open(r.join("operations.lock")).map_err(|e|format!("Another Rust VM operation may be in progress: {e}"))}
// A retry selects a NEW directory. Old disks/configs and even registered
// VM objects are never renamed, detached, deleted, or overwritten.
fn retry_name(mode:&str,name:&str)->bool{
 mode_ok(mode)&&name.strip_prefix(&format!("{mode}-retry-")).map(safe_token)==Some(true)
}
pub fn profile_folder(mode:&str)->R<PathBuf>{
 if !mode_ok(mode){return Err("Invalid profile".into())}
 let root=root()?;let marker=root.join(format!("{mode}.active"));
 match fs::symlink_metadata(&marker){
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(root.join(mode)),
  Err(e)=>Err(err(e)),
  Ok(_)=>{
   if safe_file(&marker)?.len()>200{return Err("Invalid active-profile selection".into())}
   let name=fs::read_to_string(&marker).map_err(err)?;
   if !retry_name(mode,&name){return Err("Invalid active-profile selection".into())}
   Ok(root.join(name))
  }
 }
}
pub fn select_retry_folder(mode:&str)->R<PathBuf>{
 let root=root()?;safe_dir(&root)?;
 let name=format!("{mode}-retry-{}",unique());if !retry_name(mode,&name){return Err("Invalid profile".into())}
 let next=root.join(&name);if next.exists(){return Err("Retry directory collision".into())}
 let target=root.join(format!("{mode}.active"));if target.exists(){safe_file(&target)?;}
 let tmp=root.join(format!("retry-{}.tmp",unique()));
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;
 f.write_all(name.as_bytes()).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
 if unsafe{MoveFileExW(wide(&tmp).as_ptr(),wide(&target).as_ptr(),1|8)}==0{return Err(err(std::io::Error::last_os_error()))}
 Ok(next)
}
pub fn check_new_folder(mode:&str)->R<PathBuf>{
 let p=profile_folder(mode)?;
 match fs::symlink_metadata(&p){
  Ok(_)=>Err(format!("Profile directory already exists: {}. No files overwritten. If this is a failed preparation, keep it as a backup; only move it after verifying no registered VM or mounted virtual disk uses it.",p.display())),
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(p),
  Err(e)=>Err(err(e)),
 }
}
pub fn folder(mode:&str)->R<PathBuf>{
 let p=check_new_folder(mode)?;
 fs::create_dir(&p).map_err(|e|format!("Could not create new profile directory; no files overwritten: {e}"))?;
 safe_dir(&p)?;Ok(p)
}
pub struct Profile{pub mode:String,pub id:String,pub tag:String,pub folder:PathBuf,pub parent:Option<PathBuf>,pub parent_len:u64,pub parent_write:u64,pub ready:bool,pub capacity:u64,pub budget:u64,pub fixed:bool,pub snapshot:String,pub lab:bool,pub maintenance:bool}
impl Profile{
 pub fn name(&self)->String{format!("WSM-Rust-{}-{}",self.mode,self.tag)}
 pub fn marker(&self)->String{format!("WindowsSandboxManagerRust:{}",self.tag)}
 pub fn disk(&self)->PathBuf{self.folder.join("system.vhdx")}
 pub fn used(&self)->R<u64>{let n=folder_size(&self.folder)?;if let Some(p)=&self.parent{Ok(n.checked_add(size(p)?).ok_or("Size overflow")?)}else{Ok(n)}}
 pub fn check_parent(&self)->R<()> {if let Some(p)=&self.parent{let m=safe_file(p)?;if m.len()!=self.parent_len||m.last_write_time()!=self.parent_write{return Err("Base VHDX was modified; launch blocked".into());}}Ok(())}
 pub fn save(&self)->R<()> {safe_dir(&self.folder)?;let parent=match &self.parent{Some(p)=>p.to_str().ok_or("Invalid parent path encoding")?,None=>""};if parent.contains(['\n','\r']){return Err("Invalid parent path".into())}let data=format!("WSM-RUST-1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",self.mode,self.id,self.tag,parent,self.parent_len,self.parent_write,self.ready as u8,self.capacity,self.budget,self.fixed as u8,self.snapshot,self.lab as u8,self.maintenance as u8);let tmp=self.folder.join(format!("profile-{}.tmp",unique()));let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;f.write_all(data.as_bytes()).map_err(err)?;f.sync_all().map_err(err)?;drop(f);let dst=self.folder.join("profile.txt");if dst.exists(){safe_file(&dst)?;}if unsafe{MoveFileExW(wide(&tmp).as_ptr(),wide(&dst).as_ptr(),1|8)}==0{return Err(err(std::io::Error::last_os_error()));}Ok(())}
 pub fn load(mode:&str)->R<Self>{if !mode_ok(mode){return Err("Invalid profile".into())}let folder=profile_folder(mode)?;Self::load_at(mode,folder)}
 pub fn load_builder(mode:&str,path:&Path)->R<Self>{if !mode_ok(mode)||path.file_name().and_then(|n|n.to_str())!=Some("profile.txt"){return Err("Select the original WSM ImageBuilder profile.txt".into())}let folder=path.parent().ok_or("Builder folder missing")?.to_owned();if !folder.file_name().and_then(|n|n.to_str()).map(builder_name).unwrap_or(false){return Err("Not a WSM-ImageBuilder directory".into())}let p=Self::load_at(mode,folder)?;if p.lab||p.parent.is_some()||p.fixed||!p.snapshot.is_empty(){return Err("Not a standalone image builder".into())}Ok(p)}
 fn load_at(mode:&str,folder:PathBuf)->R<Self>{let path=folder.join("profile.txt");if safe_file(&path)?.len()>16384{return Err("Invalid profile file".into())}let s=fs::read_to_string(path).map_err(err)?;let a:Vec<_>=s.lines().collect();if a.len()!=14||a[0]!="WSM-RUST-1"||a[1]!=mode||!safe_token(a[2])||!safe_token(a[3]){return Err("Profile invalid".into())}fn n(s:&str)->R<u64>{s.parse().map_err(err)}fn b(s:&str)->R<bool>{match s{"0"=>Ok(false),"1"=>Ok(true),_=>Err("Invalid boolean".into())}}Ok(Self{mode:mode.into(),id:a[2].into(),tag:a[3].into(),folder,parent:if a[4].is_empty(){None}else{Some(PathBuf::from(a[4]))},parent_len:n(a[5])?,parent_write:n(a[6])?,ready:b(a[7])?,capacity:n(a[8])?,budget:n(a[9])?,fixed:b(a[10])?,snapshot:a[11].into(),lab:b(a[12])?,maintenance:b(a[13])?})}
}
// Read-only SCM diagnostics. The launcher never starts/stops system services
// or changes feature state, UAC, or WMI access-control settings by itself.
type Handle=isize;
#[repr(C)] struct ServiceStatus{kind:u32,state:u32,accepted:u32,win32_exit:u32,service_exit:u32,checkpoint:u32,wait_hint:u32}
#[link(name="advapi32")]extern "system"{
 fn OpenSCManagerW(machine:*const u16,database:*const u16,access:u32)->Handle;
 fn OpenServiceW(manager:Handle,name:*const u16,access:u32)->Handle;
 fn QueryServiceStatus(service:Handle,status:*mut ServiceStatus)->i32;
 fn CloseServiceHandle(handle:Handle)->i32;
}
#[link(name="shell32")]extern "system"{fn IsUserAnAdmin()->i32;}
pub fn elevated_admin()->bool{unsafe{IsUserAnAdmin()!=0}}
fn vmms_state()->Result<u32,u32>{unsafe{
 let last=||std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
 let scm=OpenSCManagerW(std::ptr::null(),std::ptr::null(),1);if scm==0{return Err(last())}
 let service=OpenServiceW(scm,wide(Path::new("vmms")).as_ptr(),4);
 if service==0{let code=last();CloseServiceHandle(scm);return Err(code)}
 let mut status:ServiceStatus=std::mem::zeroed();
 let ok=QueryServiceStatus(service,&mut status);let code=if ok==0{last()}else{0};
 CloseServiceHandle(service);CloseServiceHandle(scm);
 if ok==0{Err(code)}else{Ok(status.state)}
}}
fn service_hint(admin:bool,state:Result<u32,u32>)->&'static str{
 if !admin{return "Hyper-V access requires an elevated administrator session for WSM operations. Use the application's administrator prompt or Run as administrator."}
 match state{
  Err(1060)=>"Hyper-V Virtual Machine Management (vmms) is not installed. Enable the full Hyper-V Windows feature on a supported edition and restart.",
  Ok(1)=>"Hyper-V Virtual Machine Management (vmms) is stopped. Check its status in services.msc and start it manually if Hyper-V is installed.",
  Ok(2)=>"Hyper-V Virtual Machine Management (vmms) is starting. Wait a moment, then retry.",
  Ok(4)=>"VMMS is running, but the Hyper-V WMI provider returned no usable service. Check Windows Hyper-V feature and service health; do not disable UAC or security policy.",
  Ok(_)=>"Hyper-V Virtual Machine Management (vmms) is not ready. Check services.msc and retry once running.",
  Err(_)=>"Cannot read the VMMS service state. Check Hyper-V installation and service permissions.",
 }
}
fn hv_error(detail:&str)->String{format!("{}\n\nHyper-V diagnostic: {detail}\nOriginal Windows Sandbox uses a separate launcher path.",service_hint(elevated_admin(),vmms_state()))}
// Explicit read-only readiness report. Does not change feature or service state.
pub fn diagnostics()->String{
 let admin=elevated_admin();let state=vmms_state();
 let service=match state{Ok(4)=>"running".into(),Ok(1)=>"stopped".into(),Ok(n)=>format!("state {n}"),Err(1060)=>"not installed".into(),Err(n)=>format!("unavailable ({n})")};
 let mut out=format!("Hyper-V readiness report\nAdministrator: {}\nVMMS: {service}",if admin{"yes"}else{"no"});
 if !admin||state!=Ok(4){out.push_str("\n");out.push_str(service_hint(admin,state));return out}
 match (||->R<String>{let _com=wmi::Apartment::init()?;let hv=Hv::new()?;Ok(match hv.basic(){Ok(())=>"WMI: available\nBasic Session: ready".into(),Err(e)=>format!("WMI: available\nBasic Session: {e}")})})(){
  Ok(s)=>{out.push_str("\n");out.push_str(&s);},Err(e)=>{out.push_str("\n");out.push_str(&e);}
 }
 out.push_str("\nNo host settings changed. VM boot and guest installation are not tested by this report.");out
}
fn verify_idle_inventory(rows:&[(String,Option<u64>)])->R<()>{
 let mut hosts=0;
 for (caption,state) in rows{
  match caption.as_str(){
   "Hosting Computer System"=>hosts+=1,
   "Virtual Machine"=>if *state!=Some(3){return Err("Power off all Hyper-V VMs (and close Windows Sandbox if running) before proceeding. No changes attempted.".into())},
   _=>return Err("Unknown Hyper-V system type; no changes attempted".into()),
  }
 }
 if hosts!=1{return Err("Cannot verify a single Hyper-V host; no changes attempted".into())}
 Ok(())
}
pub fn self_test()->bool{
 if !builder_name("WSM-ImageBuilder-9856-1797782982479994300")||builder_name("WSM-ImageBuilder-..\\bad")||builder_name("win10")||!invalid_state("RequestStateChange: return 32775")||invalid_state("RequestStateChange: return 32769")||!transition_state(32774)||transition_state(2){return false}
 if setup_order("disk".into(),Some("dvd-1".into()),vec!["unexpected".into()])!=vec!["dvd-1","disk"]||setup_order("disk".into(),None,vec!["windows".into()])!=vec!["windows","disk"]{return false}
 if !retry_name("win10","win10-retry-123-456")||retry_name("win10","win10-retry-..\\bad")||retry_name("win10","win11-retry-123")||retry_name("bogus","bogus-retry-123"){return false}
 let host=("Hosting Computer System".to_owned(),None);
 let vm=|s|("Virtual Machine".to_owned(),s);
 if verify_idle_inventory(&[host.clone()]).is_err()||verify_idle_inventory(&[host.clone(),vm(Some(3))]).is_err()||verify_idle_inventory(&[host.clone(),vm(Some(2))]).is_ok()||verify_idle_inventory(&[host.clone(),vm(None)]).is_ok()||verify_idle_inventory(&[]).is_ok()||verify_idle_inventory(&[host.clone(),host.clone()]).is_ok()||verify_idle_inventory(&[host,("Unexpected".to_owned(),None)]).is_ok(){return false}
 service_hint(false,Ok(4)).contains("administrator")&&service_hint(true,Err(1060)).contains("not installed")&&service_hint(true,Ok(1)).contains("stopped")&&service_hint(true,Ok(2)).contains("starting")&&service_hint(true,Ok(4)).contains("WMI provider")
}
pub struct Hv{pub scope:Scope,svc:Obj}
impl Hv{
 pub fn new()->R<Self>{
  const CLS:&str="Msvm_VirtualSystemManagementService";
  let scope=Scope::connect(r"root\virtualization\v2").map_err(|e|hv_error(&e))?;
  let mut rows=scope.query("SELECT * FROM Msvm_VirtualSystemManagementService").map_err(|e|hv_error(&e))?;
  // An empty result is common when the provider/service is not yet ready or
  // UAC filters access. Never pick an arbitrary service, even on fallback.
  if rows.is_empty()&&elevated_admin()&&matches!(vmms_state(),Ok(2|4)){
   for _ in 0..4{
    rows=scope.instances(CLS).map_err(|e|hv_error(&e))?;
    if !rows.is_empty(){break}
    thread::sleep(Duration::from_millis(250));
   }
  }
  let svc=one(rows,CLS).map_err(|e|hv_error(&e))?;
  Ok(Self{scope,svc})
 }
 fn settings_list(&self,vm:&Obj)->R<Vec<Obj>>{self.scope.query(&format!("SELECT * FROM Msvm_VirtualSystemSettingData WHERE VirtualSystemIdentifier={}",quote(&vm.text("Name")?)))}
 fn settings(&self,vm:&Obj)->R<Obj>{let mut out=Vec::new();for s in self.settings_list(vm)?{if s.text("VirtualSystemType")?.eq_ignore_ascii_case("Microsoft:Hyper-V:System:Realized"){out.push(s)}}one(out,"realized settings")}
 fn resources(&self,vm:&Obj,cls:&str)->R<Vec<Obj>>{self.settings(vm)?.related(cls)}
 pub fn identity(&self,p:&Profile)->R<Obj>{let vm=one(self.scope.query(&format!("SELECT * FROM Msvm_ComputerSystem WHERE Name={}",quote(&p.id)))?,"owned VM GUID")?;if vm.text("ElementName")?!=p.name()||!self.settings(&vm)?.list("Notes")?.contains(&p.marker()){return Err("VM ownership marker mismatch".into())}Ok(vm)}
 fn own(&self,p:&Profile)->R<Obj>{let vm=self.identity(p)?;p.check_parent()?;safe_dir(&p.folder)?;safe_file(&p.disk())?;Ok(vm)}
 pub fn off(&self,p:&Profile)->R<bool>{Ok(self.identity(p)?.num("EnabledState")?==3)}
 fn require_off(&self,p:&Profile)->R<Obj>{let vm=self.own(p)?;if vm.num("EnabledState")?!=3{return Err("Power off this VM first".into())}Ok(vm)}
 fn default(&self,cls:&str,sub:&str)->R<Obj>{let mut out=Vec::new();for o in self.scope.query(&format!("SELECT * FROM {cls} WHERE ResourceSubType={}",quote(sub)))?{if o.text("InstanceID")?.to_ascii_lowercase().ends_with("default"){out.push(o)}}one(out,"default resource")}
 fn add(&self,vm:&Obj,r:&Obj,cls:&str,sub:&str)->R<Obj>{self.scope.method(&self.svc,"AddResourceSettings",vec![("AffectedConfiguration",Val::string(&self.settings(vm)?.path()?)?),("ResourceSettings",Val::strings(&[r.xml()?])?)])?;self.resource(vm,cls,sub)}
 fn resource(&self,vm:&Obj,cls:&str,sub:&str)->R<Obj>{let mut out=Vec::new();for r in self.resources(vm,cls)?{if r.text("ResourceSubType")?==sub{out.push(r)}}one(out,"resource")}
 fn modify(&self,objects:&[&Obj])->R<()> {let xml=objects.iter().map(|o|o.xml()).collect::<R<Vec<_>>>()?;self.scope.method(&self.svc,"ModifyResourceSettings",vec![("ResourceSettings",Val::strings(&xml)?)])?;Ok(())}
 fn remove(&self,objects:Vec<Obj>)->R<()>{if !objects.is_empty(){let paths=objects.iter().map(|o|o.path()).collect::<R<Vec<_>>>()?;self.scope.method(&self.svc,"RemoveResourceSettings",vec![("ResourceSettings",Val::strings(&paths)?)])?;}Ok(())}
 pub fn disk_info(&self,p:&Path)->R<String>{safe_file(p)?;self.scope.method(&self.scope.one("Msvm_ImageManagementService")?,"GetVirtualHardDiskSettingData",vec![("Path",Val::string(p.to_str().ok_or("Invalid disk path")?)?)])?.text("SettingData")}
 pub fn new_disk(&self,p:&Path,capacity:u64,parent:Option<&Path>,fixed:bool)->R<()> {
  safe_dir(p.parent().ok_or("disk parent")?)?;if p.exists(){return Err("Disk already exists".into())}
  let d=self.scope.new_obj("Msvm_VirtualHardDiskSettingData")?;d.set("Path",Val::string(p.to_str().ok_or("disk path")?)?)?;d.set("Format",Val::int(3))?;d.set("Type",Val::int(if parent.is_some(){4}else if fixed{2}else{3}))?;
  if let Some(parent)=parent{let xml=self.disk_info(parent)?;if field(&xml,"Format")? !="3"||!matches!(field(&xml,"Type")?.as_str(),"2"|"3")||!field(&xml,"ParentPath")?.is_empty(){return Err("Import requires standalone VHDX".into())}d.set("ParentPath",Val::string(parent.to_str().ok_or("parent path")?)?)?;}else{d.set("MaxInternalSize",Val::u64(capacity)?)?;d.set("LogicalSectorSize",Val::int(512))?;d.set("PhysicalSectorSize",Val::int(4096))?;if !fixed{d.set("BlockSize",Val::int(2*1024*1024))?;}}
  self.scope.method(&self.scope.one("Msvm_ImageManagementService")?,"CreateVirtualHardDisk",vec![("VirtualDiskSettingData",Val::string(&d.xml()?)?)])?;safe_file(p)?;Ok(())
 }
 pub fn capacity(&self,p:&Path)->R<u64>{field(&self.disk_info(p)?,"MaxInternalSize")?.parse().map_err(err)}
 // Validate metadata without mounting. Only a complete, standalone VHDX can
 // be adopted as a downloaded base. Bootability/Windows edition are guest checks.
 pub fn standalone(&self,p:&Path)->R<(u64,bool)>{
  let xml=self.disk_info(p)?;let kind=field(&xml,"Type")?;
  if field(&xml,"Format")?!="3"||!matches!(kind.as_str(),"2"|"3")||!field(&xml,"ParentPath")?.is_empty(){return Err("A standalone dynamic or fixed VHDX is required, no parent chain".into())}
  let cap=field(&xml,"MaxInternalSize")?.parse::<u64>().map_err(err)?;
  if cap==0||cap>2048*GB{return Err("Invalid or unsupported VHDX capacity".into())}
  for slot in self.scope.query("SELECT * FROM Msvm_StorageAllocationSettingData")?{if slot.list("HostResource")?.iter().any(|x|same(Path::new(x),p)){return Err("Downloaded VHDX is already attached".into())}}
  Ok((cap,kind=="2"))
 }
 pub fn isolate_unready(&self,p:&Profile)->R<()>{
  let vm=self.require_off(p)?;self.verify_storage(&vm,&p.disk(),&[])?;
  for cls in Self::NET_CLASSES{self.remove(self.resources(&vm,cls)?)?;}
  for cls in Self::INTEGRATION{let r=one(self.resources(&vm,cls)?,cls)?;r.set("EnabledState",Val::int(3))?;self.modify(&[&r])?;}
  for cls in Self::NET_CLASSES{if !self.resources(&vm,cls)?.is_empty(){return Err("Network adapter still present".into())}}
  for cls in Self::INTEGRATION{if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?!=3{return Err("Integration not disabled".into())}}
  Ok(())
 }
 pub fn create(&self,mode:&str,folder:PathBuf,parent:Option<PathBuf>,capacity:u64,budget_:u64,fixed:bool,ram:u64,cpu:u64)->R<Profile>{
  let tag=unique();let name=format!("WSM-Rust-{mode}-{tag}");let marker=format!("WindowsSandboxManagerRust:{tag}");let d=self.scope.new_obj("Msvm_VirtualSystemSettingData")?;
  d.set("ElementName",Val::string(&name)?)?;d.set("VirtualSystemSubType",Val::string("Microsoft:Hyper-V:SubType:2")?)?;d.set("Notes",Val::strings(&[marker])?)?;
  let root=folder.to_str().ok_or("Invalid VM folder")?;
  for k in ["ConfigurationDataRoot","SnapshotDataRoot","SwapFileDataRoot"]{d.set(k,Val::string(root)?)?;}
  if d.value("AutomaticSnapshotsEnabled").is_ok(){d.set("AutomaticSnapshotsEnabled",Val::bool(false))?;}d.set("SecureBootEnabled",Val::bool(true))?;d.set("AutomaticStartupAction",Val::int(2))?;
  self.scope.method(&self.svc,"DefineSystem",vec![("SystemSettings",Val::string(&d.xml()?)?)])?;
  let vm=one(self.scope.query(&format!("SELECT * FROM Msvm_ComputerSystem WHERE ElementName={}",quote(&name)))?,"created VM")?;
  let (len,write)=if let Some(a)=&parent{let m=safe_file(a)?;(m.len(),m.last_write_time())}else{(0,0)};
  let p=Profile{mode:mode.into(),id:vm.text("Name")?,tag,folder,parent,parent_len:len,parent_write:write,ready:false,capacity,budget:budget_,fixed,snapshot:String::new(),lab:false,maintenance:true};
  p.save()?; // incomplete profiles cannot start
  let vm=self.require_off(&p)?;let sd=self.settings(&vm)?;
  if sd.value("AutomaticSnapshotsEnabled").is_ok(){sd.set("AutomaticSnapshotsEnabled",Val::bool(false))?;}sd.set("AutomaticStartupAction",Val::int(2))?;
  self.scope.method(&self.svc,"ModifySystemSettings",vec![("SystemSettings",Val::string(&sd.xml()?)?)])?;
  if let Ok(v)=self.settings(&vm)?.value("AutomaticSnapshotsEnabled"){if v.boolean()?{return Err("Automatic checkpoints not disabled".into())}}
  if self.settings(&vm)?.num("AutomaticStartupAction")?!=2{return Err("Automatic VM startup not disabled".into())}
  self.set_resources(&p,ram,cpu)?;
  const RAS:&str="Msvm_ResourceAllocationSettingData";const SCSI:&str="Microsoft:Hyper-V:Synthetic SCSI Controller";const DRIVE:&str="Microsoft:Hyper-V:Synthetic Disk Drive";const STORE:&str="Msvm_StorageAllocationSettingData";const DISK:&str="Microsoft:Hyper-V:Virtual Hard Disk";
  let controllers=self.resources(&vm,RAS)?.into_iter().filter(|r|r.text("ResourceSubType").ok().as_deref()==Some(SCSI)).collect::<Vec<_>>();
  let c=if controllers.is_empty(){self.add(&vm,&self.default(RAS,SCSI)?,RAS,SCSI)?}else{one(controllers,"SCSI controller")?};
  let drive=self.default(RAS,DRIVE)?;drive.set("Parent",Val::string(&c.path()?)?)?;drive.set("AddressOnParent",Val::string("0")?)?;let drive=self.add(&vm,&drive,RAS,DRIVE)?;
  let disk=self.default(STORE,DISK)?;disk.set("Parent",Val::string(&drive.path()?)?)?;disk.set("HostResource",Val::strings(&[p.disk().to_string_lossy().into_owned()])?)?;self.add(&vm,&disk,STORE,DISK)?;
  let mut p=p;p.maintenance=false;p.save()?;Ok(p)
 }
 pub fn set_resources(&self,p:&Profile,ram:u64,cpu:u64)->R<()>{
  let vm=self.require_off(p)?;let m=one(self.resources(&vm,"Msvm_MemorySettingData")?,"memory")?;let c=one(self.resources(&vm,"Msvm_ProcessorSettingData")?,"CPU")?;
  for k in ["VirtualQuantity","Reservation","Limit"]{m.set(k,Val::u64(ram)?)?;}if m.value("DynamicMemoryEnabled").is_ok(){m.set("DynamicMemoryEnabled",Val::bool(false))?;}c.set("VirtualQuantity",Val::u64(cpu)?)?;self.modify(&[&m,&c])
 }
 pub fn network(&self,p:&Profile,enabled:bool,switch:&str)->R<()>{
  const LINK:&str="Msvm_EthernetPortAllocationSettingData";const ADAPTER:&str="Msvm_SyntheticEthernetPortSettingData";const SUB:&str="Microsoft:Hyper-V:Synthetic Ethernet Port";const CON:&str="Microsoft:Hyper-V:Ethernet Connection";
  let vm=self.require_off(p)?;self.remove(self.resources(&vm,LINK)?)?;if !self.resources(&vm,LINK)?.is_empty(){return Err("Network disconnection not verified".into())}
  if !enabled{return Ok(())}
  let mut switches=Vec::new();for s in self.scope.query("SELECT * FROM Msvm_VirtualEthernetSwitch")?{if s.text("ElementName")?==switch{switches.push(s)}}let sw=one(switches,"exact switch name")?;
  let adapters=self.resources(&vm,ADAPTER)?;let adapter=if adapters.is_empty(){self.add(&vm,&self.default(ADAPTER,SUB)?,ADAPTER,SUB)?}else{one(adapters,"network adapter")?};
  let link=self.default(LINK,CON)?;link.set("Parent",Val::string(&adapter.path()?)?)?;link.set("HostResource",Val::strings(&[sw.path()?])?)?;self.add(&vm,&link,LINK,CON)?;Ok(())
 }
 fn snapshots(&self,p:&Profile)->R<Vec<Obj>>{let mut out=Vec::new();for s in self.settings_list(&self.identity(p)?)?{if s.text("VirtualSystemType")?.starts_with("Microsoft:Hyper-V:Snapshot"){out.push(s)}}Ok(out)}
 fn checkpoint(&self,p:&mut Profile)->R<()>{if p.fixed||!self.snapshots(p)?.is_empty()||!p.snapshot.is_empty(){return Err("Checkpoints unavailable or foreign checkpoint present".into())}let vm=self.require_off(p)?;self.scope.method(&self.scope.one("Msvm_VirtualSystemSnapshotService")?,"CreateSnapshot",vec![("AffectedSystem",Val::string(&vm.path()?)?),("SnapshotType",Val::int(2))])?;p.snapshot=one(self.snapshots(p)?,"new checkpoint")?.text("InstanceID")?;p.save()}
 pub fn reset(&self,p:&mut Profile)->R<()>{
  if p.snapshot.is_empty(){if p.lab{return Err("Protected session marker without checkpoint; inspect Hyper-V".into())}return Ok(())}
  self.require_off(p)?;let s=one(self.snapshots(p)?,"single owned checkpoint")?;if s.text("InstanceID")?!=p.snapshot{return Err("Checkpoint identity mismatch".into())}let svc=self.scope.one("Msvm_VirtualSystemSnapshotService")?;
  self.scope.method(&svc,"ApplySnapshot",vec![("Snapshot",Val::string(&s.path()?)?)])?;
  let s=one(self.snapshots(p)?,"restored checkpoint")?;if s.text("InstanceID")?!=p.snapshot{return Err("Checkpoint identity changed".into())}
  self.scope.method(&svc,"DestroySnapshot",vec![("AffectedSnapshot",Val::string(&s.path()?)?)])?;
  if !self.snapshots(p)?.is_empty()||!same(&self.active_disk(p)?,&p.disk()){return Err("Restoration not verified; start blocked".into())}p.snapshot.clear();p.lab=false;p.save()
 }
 // Export only a standalone, fully configured, stopped owned base; never
 // copy a differencing disk, active LAB session, or host physical disk.
 pub fn export_source(&self,p:&Profile)->R<PathBuf>{
  if !p.ready||p.maintenance||p.lab||p.parent.is_some()||!p.snapshot.is_empty()||crate::install::pending(p)||crate::install::auto_pending(p){return Err("Export needs a ready standalone Windows profile with no checkpoint or pending installation".into())}
  let vm=self.require_off(p)?;if !self.snapshots(p)?.is_empty(){return Err("Remove or reset checkpoints before exporting".into())}
  let disk=self.active_disk(p)?;if !same(&disk,&p.disk()){return Err("Owned base disk not verified".into())}
  self.verify_storage(&vm,&disk,&[])?;
  let xml=self.disk_info(&disk)?;
  if field(&xml,"Format")?!="3"||!matches!(field(&xml,"Type")?.as_str(),"2"|"3")||!field(&xml,"ParentPath")?.is_empty(){return Err("Export requires a standalone VHDX".into())}
  Ok(disk)
 }
 // Called only for the freshly created one-shot builder after KVP proof.
 // Detach its *own* standalone disk. Never remove any other VM or disk.
 pub fn detach_builder_disk(&self,p:&mut Profile)->R<PathBuf>{
  if !p.folder.file_name().and_then(|x|x.to_str()).map(|x|x.starts_with("WSM-ImageBuilder-")).unwrap_or(false){return Err("Not a temporary image builder".into())}
  let disk=self.export_source(p)?;
  let vm=self.require_off(p)?;let r=self.resource(&vm,"Msvm_StorageAllocationSettingData","Microsoft:Hyper-V:Virtual Hard Disk")?;
  let files=r.list("HostResource")?;if files.len()!=1||!same(Path::new(&files[0]),&disk){return Err("Builder disk attachment mismatch".into())}
  p.maintenance=true;p.save()?;
  self.remove(vec![r])?;
  self.standalone(&disk)?;
  Ok(disk)
 }
 pub fn remove_empty_builder(&self,p:&Profile)->R<()>{
  if !p.folder.file_name().and_then(|x|x.to_str()).map(|x|x.starts_with("WSM-ImageBuilder-")).unwrap_or(false)||!p.maintenance||!matches!(fs::symlink_metadata(p.disk()),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Err("Temporary VM cleanup blocked".into())}
  let vm=self.identity(p)?;if vm.num("EnabledState")?!=3||!self.snapshots(p)?.is_empty(){return Err("Temporary VM not safely off".into())}
  for r in self.resources(&vm,"Msvm_StorageAllocationSettingData")?{if !r.list("HostResource")?.is_empty(){return Err("Temporary VM still has media".into())}}
  self.scope.method(&self.svc,"DestroySystem",vec![("AffectedSystem",Val::string(&vm.path()?)?)])?;Ok(())
 }
 pub fn active_disk(&self,p:&Profile)->R<PathBuf>{let vm=self.require_off(p)?;let r=self.resource(&vm,"Msvm_StorageAllocationSettingData","Microsoft:Hyper-V:Virtual Hard Disk")?;let files=r.list("HostResource")?;if files.len()!=1{return Err("Ambiguous disk allocation".into())}let path=PathBuf::from(&files[0]);safe_file(&path)?;if !path.parent().map(|x|same(x,&p.folder)).unwrap_or(false)||!matches!(path.extension().and_then(|s|s.to_str()),Some("vhdx"|"avhdx")){return Err("Disk outside owned folder".into())}Ok(path)}
 pub fn all_vms_off(&self)->R<()>{
  let mut rows=Vec::new();
  for vm in self.scope.query("SELECT * FROM Msvm_ComputerSystem")?{
   let caption=vm.text("Caption")?;
   let state=if caption=="Virtual Machine"{Some(vm.num("EnabledState")?)}else{None};
   rows.push((caption,state));
  }
  verify_idle_inventory(&rows)
 }
 // An incomplete profile can be left untouched and replaced as the active
 // selection only when no VM is running. Ready profiles never qualify.
 pub fn retry_candidate(&self,mode:&str)->R<Option<PathBuf>>{
  let old=profile_folder(mode)?;
  match fs::symlink_metadata(&old){
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
   Err(e)=>return Err(err(e)),
   Ok(_)=>safe_dir(&old)?,
  }
  match fs::symlink_metadata(old.join("profile.txt")){
   Ok(_)=>{let p=Profile::load(mode)?;if p.ready||p.lab||!p.snapshot.is_empty(){return Err("Existing ready/protected profile. Use it instead; no replacement allowed.".into())}},
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
   Err(e)=>return Err(err(e)),
  }
  self.all_vms_off()?;
  Ok(Some(old))
 }
 pub fn enhanced_allowed(&self)->R<bool>{self.scope.one("Msvm_VirtualSystemManagementServiceSettingData")?.boolean("EnhancedSessionModeEnabled")}
 pub fn basic(&self)->R<()>{
  if self.enhanced_allowed()?{return Err("Enhanced Session is enabled on the host. Basic Session is required to prevent local-device redirection. Turn it off in Hyper-V Settings > Enhanced Session Mode Policy, or approve WSM's one-time confirmation when starting an operation.".into())}Ok(())
 }
 // Only called after explicit, default-No consent. This is a HOST-WIDE policy,
 // never a per-VM switch. Do not alter any other setting or running VM.
 pub fn disable_enhanced_idle(&self)->R<()>{
  if !elevated_admin(){return Err("Administrator rights required for the confirmed Hyper-V policy change".into())}
  if !self.enhanced_allowed()?{return Ok(())}
  // Msvm_ComputerSystem enumerates both the physical host and VMs. Verify
  // the documented captions; any unknown state is a reason to stop.
  self.all_vms_off()?;
  let setting=self.scope.one("Msvm_VirtualSystemManagementServiceSettingData")?;
  if !setting.boolean("EnhancedSessionModeEnabled")?{return Ok(())}
  setting.set("EnhancedSessionModeEnabled",Val::bool(false))?;
  self.scope.method(&self.svc,"ModifyServiceSettings",vec![("SettingData",Val::string(&setting.xml()?)?)])
   .map_err(|e|format!("Could not apply the confirmed Basic Session policy: {e}. In Hyper-V Manager, open Hyper-V Settings > Enhanced Session Mode Policy, uncheck Allow enhanced session mode, then try again."))?;
  self.basic() // re-read actual policy, fail closed if not applied
 }
 // Only an owned file-backed disk and the exact expected read-only DVD
 // images are allowed. No pass-through disks, writable host shares, or
 // external devices are configured by this launcher.
 fn verify_storage(&self,vm:&Obj,disk:&Path,dvds:&[PathBuf])->R<()>{
  let mut disks=0;let mut seen=vec![false;dvds.len()];
  for r in self.resources(vm,"Msvm_StorageAllocationSettingData")?{
   let files=r.list("HostResource")?;let files:Vec<_>=files.iter().filter(|x|!x.trim().is_empty()).collect();if files.is_empty(){continue}
   if files.len()!=1{return Err("Ambiguous storage allocation".into())}
   let path=Path::new(files[0]);match r.text("ResourceSubType")?.as_str(){
    "Microsoft:Hyper-V:Virtual Hard Disk"=>{if !same(path,disk){return Err("Unexpected virtual hard disk".into())}safe_file(path)?;disks+=1;}
    "Microsoft:Hyper-V:Virtual CD/DVD Disk"=>{let i=dvds.iter().position(|x|same(path,x)).ok_or("Unexpected DVD image")?;if seen[i]{return Err("Duplicate DVD image".into())}safe_file(path)?;seen[i]=true;}
    _=>return Err("External storage attached".into())
   }
  }
  if disks!=1||seen.iter().any(|x|!*x){return Err("Exact VM disk/DVD allocation not verified".into())}
  let mut disk_drives=0;
  for r in self.resources(vm,"Msvm_ResourceAllocationSettingData")?{
   let sub=r.text("ResourceSubType")?.to_ascii_lowercase();
   if sub=="microsoft:hyper-v:synthetic disk drive"{if r.text("AddressOnParent")?!="0"{return Err("Unexpected disk slot".into())}disk_drives+=1;}
   if ["gpu","remote fx","remotefx","pciexpress","pci express","fibre channel","physical disk","usb","passthrough"].iter().any(|x|sub.contains(x)){return Err(format!("External device: {sub}"))}
   if sub.contains("serial")||sub.contains("com port"){for k in ["HostResource","Connection"]{if r.list(k)?.iter().any(|v|!v.is_empty()){return Err("Serial device redirected".into())}}}
  }
  if disk_drives!=1{return Err("Exactly one synthetic hard disk drive is required".into())}
  Ok(())
 }
 fn lab_devices(&self,vm:&Obj,disk:&Path,dvds:&[PathBuf])->R<()>{self.verify_storage(vm,disk,dvds)}
 fn drive_slot(&self,vm:&Obj,sub:&str,slot:&str)->R<Obj>{
  let mut found=Vec::new();for r in self.resources(vm,"Msvm_ResourceAllocationSettingData")?{
   if r.text("ResourceSubType")?==sub&&r.text("AddressOnParent")?==slot{found.push(r)}
  }one(found,"exact SCSI drive slot")
 }
 fn dvd(&self,vm:&Obj,slot:&str,path:&Path)->R<()>{
  const RAS:&str="Msvm_ResourceAllocationSettingData";const STORE:&str="Msvm_StorageAllocationSettingData";
  const SCSI:&str="Microsoft:Hyper-V:Synthetic SCSI Controller";const D:&str="Microsoft:Hyper-V:Synthetic DVD Drive";const CD:&str="Microsoft:Hyper-V:Virtual CD/DVD Disk";
  safe_file(path)?;if path.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("iso"))!=Some(true){return Err("DVD requires ISO file".into())}
  let c=self.resource(vm,RAS,SCSI)?;
  let mut existing=Vec::new();for r in self.resources(vm,RAS)?{if r.text("ResourceSubType")?==D&&r.text("AddressOnParent")?==slot{existing.push(r)}}
  let drive=if existing.is_empty(){
   let d=self.default(RAS,D)?;d.set("Parent",Val::string(&c.path()?)?)?;d.set("AddressOnParent",Val::string(slot)?)?;
   self.scope.method(&self.svc,"AddResourceSettings",vec![("AffectedConfiguration",Val::string(&self.settings(vm)?.path()?)?),("ResourceSettings",Val::strings(&[d.xml()?])?)])?;
   self.drive_slot(vm,D,slot)?
  }else{one(existing,"DVD drive slot")?};
  if self.scope.get(&drive.text("Parent")?)?.text("InstanceID")?!=c.text("InstanceID")?{return Err("Unexpected DVD controller".into())}
  let mut old=Vec::new();for r in self.resources(vm,STORE)?{if r.text("ResourceSubType")?==CD&&self.scope.get(&r.text("Parent")?)?.text("InstanceID")?==drive.text("InstanceID")?{old.push(r)}}
  if old.is_empty(){
   let r=self.default(STORE,CD)?;r.set("Parent",Val::string(&drive.path()?)?)?;r.set("HostResource",Val::strings(&[path.to_string_lossy().into_owned()])?)?;
   self.scope.method(&self.svc,"AddResourceSettings",vec![("AffectedConfiguration",Val::string(&self.settings(vm)?.path()?)?),("ResourceSettings",Val::strings(&[r.xml()?])?)])?;
  }else{
   let r=one(old,"DVD media")?;if r.list("HostResource")?.iter().any(|s|!s.trim().is_empty()){return Err("DVD already contains media".into())}
   r.set("HostResource",Val::strings(&[path.to_string_lossy().into_owned()])?)?;self.modify(&[&r])?;
  }Ok(())
 }
 fn boot_source(&self,drive:&Obj)->R<Obj>{
  let id=format!("{}\\B",drive.text("InstanceID")?);
  for _ in 0..8{
   let rows=self.scope.query(&format!("SELECT * FROM Msvm_BootSourceSettingData WHERE InstanceID={}",quote(&id)))?;
   if !rows.is_empty(){let b=one(rows,"owned firmware boot source")?;if b.num("BootSourceType")?!=1{return Err("Not a firmware drive source".into())}return Ok(b)}
   thread::sleep(Duration::from_millis(250));
  }Err("Firmware boot source not yet available. Use Hyper-V Manager to inspect firmware.".into())
 }
 fn firmware(&self,vm:&Obj,with_dvd:bool)->R<()>{
  let disk=self.drive_slot(vm,"Microsoft:Hyper-V:Synthetic Disk Drive","0")?;let b=self.boot_source(&disk)?;
  let mut boot_files=Vec::new();let sd=self.settings(vm)?;
  if !with_dvd{
   for old in sd.list("BootSourceOrder")?{
    let o=self.scope.get(&old)?;if o.num("BootSourceType")?==3{boot_files.push(o.path()?);}
   }
  }
  // Only the verified installer DVD in slot 1 is bootable during Setup.
  // The answer DVD is never a boot target.
  let dvd=if with_dvd{Some(self.boot_source(&self.drive_slot(vm,"Microsoft:Hyper-V:Synthetic DVD Drive","1")?)?.path()?)}else{None};
  let refs=setup_order(b.path()?,dvd,boot_files);
  sd.set("BootSourceOrder",Val::strings(&refs)?)?;
  self.scope.method(&self.svc,"ModifySystemSettings",vec![("SystemSettings",Val::string(&sd.xml()?)?)])?;
  let got=self.settings(vm)?.list("BootSourceOrder")?;
  if got.len()!=refs.len(){return Err("Firmware boot order not verified".into())}
  for (a,b) in got.iter().zip(refs.iter()){if self.scope.get(a)?.text("InstanceID")?!=self.scope.get(b)?.text("InstanceID")?{return Err("Firmware boot source mismatch".into())}}
  Ok(())
 }
 fn verify_firmware(&self,vm:&Obj,with_dvd:bool)->R<()>{
  if !with_dvd{return Err("Unsupported firmware verification mode".into())}
  let disk=self.boot_source(&self.drive_slot(vm,"Microsoft:Hyper-V:Synthetic Disk Drive","0")?)?;
  let dvd=self.boot_source(&self.drive_slot(vm,"Microsoft:Hyper-V:Synthetic DVD Drive","1")?)?;
  let refs=self.settings(vm)?.list("BootSourceOrder")?;
  if refs.len()!=2||self.scope.get(&refs[0])?.text("InstanceID")?!=dvd.text("InstanceID")?||self.scope.get(&refs[1])?.text("InstanceID")?!=disk.text("InstanceID")?{return Err("Firmware boot order changed".into())}Ok(())
 }
 // Configure only the exact powered-off VM created/owned by WSM.
 // Use Hyper-V's native security service; never modify host TPM/BitLocker,
 // Secure Boot policy, or Windows Setup requirement checks.
 fn security(&self,vm:&Obj)->R<Obj>{
  let mut sec=self.resources(vm,"Msvm_SecuritySettingData")?;
  if sec.is_empty(){sec=vm.related("Msvm_SecuritySettingData")?;}
  one(sec,"VM security settings")
 }
 fn enable_guest_tpm(&self,p:&Profile)->R<()>{
  if p.mode=="win10"{return Ok(())}
  let vm=self.require_off(p)?;
  if !self.settings(&vm)?.boolean("SecureBootEnabled")?{return Err("Secure Boot is disabled; cannot prepare Windows 11".into())}
  let sec=self.security(&vm)?;
  if sec.boolean("TpmEnabled")?{return Ok(())}
  if p.lab||!p.snapshot.is_empty()||!self.snapshots(p)?.is_empty(){return Err("Cannot change TPM on a protected/checkpointed VM".into())}
  sec.set("TpmEnabled",Val::bool(true))?;
  self.scope.method(&self.scope.one("Msvm_SecurityService")?,"ModifySecuritySettings",vec![("SecuritySettingData",Val::string(&sec.xml()?)?)])?;
  self.secure_guest(p,&self.require_off(p)?)
 }
 fn setup_tpm(&self,p:&Profile,automatic:bool,report:&dyn Fn(String),cancel:&AtomicBool)->R<()>{
  if p.mode=="win10"{return Ok(())}
  if !self.off(p)?{return self.secure_guest(p,&self.own(p)?)}
  report("Configuring virtual TPM through Hyper-V…".into());
  if let Err(e)=self.enable_guest_tpm(p){
   if !automatic{return Err(format!("{e} | Enable Trusted Platform Module in this VM's Hyper-V Security settings, then retry. No bypass."))}
   // Some Hyper-V versions require the Manager to provision the local
   // key protector. Wait only with the owned VM powered off, never bypass.
   let name=p.name();report(format!("TPM needs manual confirmation: {name}. Hyper-V Manager > Security > Enable Trusted Platform Module. Do not start VM. Waiting up to 10 min."));
   let _=Command::new(sys("mmc.exe")?).arg(sys("virtmgmt.msc")?).spawn();
   let started=Instant::now();
   while started.elapsed()<Duration::from_secs(600){
    if cancel.load(Ordering::Relaxed){return Err("TPM configuration cancelled".into())}
    let vm=self.require_off(p)?;
    if self.secure_guest(p,&vm).is_ok(){return Ok(())}
    thread::sleep(Duration::from_secs(2));
   }
   return Err(format!("TPM not verified on {name}; {e}"))
  }Ok(())
 }
 fn secure_guest(&self,p:&Profile,vm:&Obj)->R<()>{
  if !self.settings(vm)?.boolean("SecureBootEnabled")?{return Err("Enable Secure Boot in Hyper-V Manager".into())}
  if p.mode!="win10"{
   if !self.security(vm)?.boolean("TpmEnabled")?{return Err("Windows 11: enable TPM for this VM in Hyper-V Manager > Security, then press Start VM. No bypass.".into())}
  }Ok(())
 }
 pub fn prepare_setup(&self,p:&Profile,setup:&crate::install::Setup)->R<()>{
  let vm=self.require_off(p)?;if p.ready||p.parent.is_some()||p.lab||!p.snapshot.is_empty()||!self.snapshots(p)?.is_empty(){return Err("Setup requires a new owned blank disk".into())}
  self.verify_storage(&vm,&p.disk(),&[])?;
  for cls in Self::NET_CLASSES{self.remove(self.resources(&vm,cls)?)?;}
  for cls in Self::INTEGRATION{let r=one(self.resources(&vm,cls)?,cls)?;r.set("EnabledState",Val::int(3))?;self.modify(&[&r])?;}
  self.dvd(&vm,"1",&setup.source)?;self.dvd(&vm,"2",&setup.helper)?;
  self.verify_storage(&vm,&p.disk(),&[setup.source.clone(),setup.helper.clone()])
 }
 fn verify_setup(&self,p:&Profile,setup:&crate::install::Setup)->R<Obj>{self.verify_setup_kvp(p,setup,false)}
 fn verify_setup_kvp(&self,p:&Profile,setup:&crate::install::Setup,kvp:bool)->R<Obj>{
  if p.ready||p.maintenance||p.parent.is_some()||p.lab||!self.snapshots(p)?.is_empty(){return Err("Setup profile not ready to boot".into())}
  self.basic()?;let vm=self.own(p)?;
  self.verify_storage(&vm,&p.disk(),&[setup.source.clone(),setup.helper.clone()])?;
  // Verify the source ISO really belongs to DVD slot 1 (not answer.iso).
  let allocations=self.resources(&vm,"Msvm_StorageAllocationSettingData")?;
  for (slot,path) in [("1",&setup.source),("2",&setup.helper)]{
   let drive=self.drive_slot(&vm,"Microsoft:Hyper-V:Synthetic DVD Drive",slot)?;
   let instance=drive.text("InstanceID")?;let mut matched=0;
   for r in &allocations{
    if r.text("ResourceSubType")?!="Microsoft:Hyper-V:Virtual CD/DVD Disk"{continue}
    if self.scope.get(&r.text("Parent")?)?.text("InstanceID")?!=instance{continue}
    let files=r.list("HostResource")?;
    if files.len()!=1||!same(Path::new(&files[0]),path){return Err(format!("Incorrect DVD media in SCSI slot {slot}"))}
    matched+=1;
   }
   if matched!=1{return Err(format!("DVD slot {slot} not verified"))}
  }
  for cls in Self::NET_CLASSES{if !self.resources(&vm,cls)?.is_empty(){return Err("Installer network adapter present".into())}}
  for (i,cls) in Self::INTEGRATION.iter().enumerate(){let wanted=if kvp&&i==1{2}else{3};if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?!=wanted{return Err("Installer integration state not verified".into())}}
  self.secure_guest(p,&vm)?;Ok(vm)
 }
 pub fn boot_setup(&self,p:&Profile,setup:&crate::install::Setup,report:&dyn Fn(String),cancel:&AtomicBool)->R<()>{
  self.setup_tpm(p,setup.auto.is_some(),report,cancel)?;
  let vm=self.verify_setup(p,setup)?;
  if vm.num("EnabledState")?!=3{if setup.auto.is_some(){return Err("Builder started before KVP was prepared; recover the existing VM instead".into())}return self.connect(p)}
  self.firmware(&vm,true)?;budget(p.used()?,p.budget)?;
  // Enable KVP before displaying the console, so manual Start cannot race
  // the integration resource mutation. Never enable it for ordinary/LAB VMs.
  if setup.auto.is_some(){self.builder_kvp(p,true).map_err(|e|format!("Prepare builder KVP: {e}"))?;}
  if cancel.load(Ordering::Relaxed){return Err("Setup cancelled; VM remains off".into())}
  report("Opening VMConnect BEFORE powering on. Focus the VM window; press Space when DVD asks.".into());
  let name=p.name();let mut console=Command::new(sys("vmconnect.exe")?).arg("localhost").arg(&name).spawn().map_err(err)?;
  // Bounded wait, no polling on the UI thread. If VMConnect reuses another
  // instance or isn't visible, leave the VM OFF rather than miss the prompt.
  let start=Instant::now();
  while !console_visible(console.id(),&name){
   if cancel.load(Ordering::Relaxed){return Err("Setup cancelled; VM remains off".into())}
   if !self.off(p)?{self.verify_setup_kvp(p,setup,setup.auto.is_some())?;return Ok(())}
   if console.try_wait().map_err(err)?.is_some()||start.elapsed()>=Duration::from_secs(15){
    return Err("VMConnect window was not verified; automatic power-on skipped. The VM remains off. Open this VM in Hyper-V Manager and click Start inside its console, then press Space at the DVD prompt.".into())
   }
   thread::sleep(Duration::from_millis(200));
  }
  for sec in (1..=4).rev(){
   report(format!("Starting in {sec} s. Click inside VMConnect; press Space ONLY at the DVD boot prompt."));
   for _ in 0..5{
    if cancel.load(Ordering::Relaxed){return Err("Setup cancelled; VM remains off".into())}
    if !console_visible(console.id(),&name){return Err("VMConnect closed; VM not started automatically".into())}
    if !self.off(p)?{self.verify_setup_kvp(p,setup,setup.auto.is_some())?;return Ok(())}
    thread::sleep(Duration::from_millis(200));
   }
  }
  if cancel.load(Ordering::Relaxed){return Err("Setup cancelled; VM remains off".into())}
  // Revalidate media, isolation, power state and exact DVD-first order after
  // waiting for the console. No automatic keystrokes or security changes.
  let current=crate::install::read(p)?;let vm=self.verify_setup_kvp(p,&current,setup.auto.is_some())?;
  if vm.num("EnabledState")?!=3{return Ok(())}
  self.verify_firmware(&vm,true)?;budget(p.used()?,p.budget)?;
  if cancel.load(Ordering::Relaxed)||!console_visible(console.id(),&name){return Err("Setup cancelled or console closed; automatic power-on skipped".into())}
  let vm=self.verify_setup_kvp(p,&current,setup.auto.is_some())?;
  if vm.num("EnabledState")?!=3{return Ok(())}
  if let Err(e)=self.scope.method(&vm,"RequestStateChange",vec![("RequestedState",Val::int(2))]){
   // A manual Start racing this request is harmless only after confirming
   // the owned VM has actually started and retains its exact isolation.
   let now=self.verify_setup_kvp(p,&current,setup.auto.is_some())?;
   if !invalid_state(&e)||!matches!(now.num("EnabledState")?,2|32770){return Err(format!("Builder start: {e}"))}
   return Ok(())
  }
  if setup.auto.is_some(){
   // First boot only: type Space into this VM's synthetic keyboard, never
   // send keyboard events to the host desktop or other VMs.
   for _ in 0..4{
    if cancel.load(Ordering::Relaxed){return Err("Image builder cancelled".into())}
    thread::sleep(Duration::from_millis(750));
    let attempt=(||->R<()>{let k=one(self.identity(p)?.related("Msvm_Keyboard")?,"owned VM keyboard")?;self.scope.method(&k,"TypeKey",vec![("keyCode",Val::int(32))])?;Ok(())})();
    if attempt.is_err(){report("DVD prompt may need Space inside VMConnect; automatic keyboard unavailable.".into());break}
   }
  }
  report("VM powered on. Wait for Windows Setup; no key is needed after the first reboot.".into());
  Ok(())
 }
 // KVP can only be toggled for an off, application-owned builder VM.
 fn builder_kvp(&self,p:&Profile,enabled:bool)->R<()>{
  if !crate::install::auto_pending(p)||p.lab||p.parent.is_some()||!p.snapshot.is_empty(){return Err("Not an isolated image-builder VM".into())}
  let cls="Msvm_KvpExchangeComponentSettingData";let wanted=if enabled{2}else{3};
  for attempt in 0..8{
   let vm=self.require_off(p)?;
   let r=one(self.resources(&vm,cls)?,cls)?;
   if enabled{
    if p.ready||p.maintenance||!self.snapshots(p)?.is_empty(){return Err("Builder must be new and unready".into())}
    let setup=crate::install::read(p)?;self.verify_setup_kvp(p,&setup,r.num("EnabledState")?==2)?;
   }
   if r.num("EnabledState")?==wanted{return Ok(())}
   r.set("EnabledState",Val::int(wanted as i32))?;
   match self.modify(&[&r]){
    Ok(())=>{},
    Err(e) if invalid_state(&e)&&attempt<7=>{thread::sleep(Duration::from_millis(350));continue},
    Err(e)=>return Err(format!("Builder KVP (wanted {wanted}): {e}")),
   }
   let vm=self.require_off(p)?;
   if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?==wanted{return Ok(())}
   thread::sleep(Duration::from_millis(350));
  }
  Err("Builder KVP state not verified; VM/files preserved".into())
 }
 pub fn resume_image_builder(&self,p:&mut Profile,report:&dyn Fn(String),cancel:&AtomicBool)->R<()>{
  let setup=crate::install::read(p)?;
  if setup.auto.is_none(){return Err("Missing builder token".into())}
  self.verify_setup_kvp(p,&setup,true)?;
  self.wait_image_builder(p,report,cancel)
 }
 // Manual recovery does not attest to guest Sysprep, encryption, or edition.
 // The selected builder identity, exact storage, stopped VM and isolated
 // configuration are still verified. No guest boot, host mount or deletion.
 pub fn recover_builder_disk(&self,p:&mut Profile)->R<PathBuf>{
  if !p.folder.file_name().and_then(|n|n.to_str()).map(builder_name).unwrap_or(false)||p.lab||p.parent.is_some()||p.fixed||!p.snapshot.is_empty(){return Err("Invalid temporary builder".into())}
  if !crate::install::auto_pending(p)&&!p.ready{return Err("No image-builder marker".into())}
  let disk=p.disk();let vm=self.require_off(p)?;
  if !self.snapshots(p)?.is_empty(){return Err("Recovery blocked by checkpoints".into())}
  for cls in Self::NET_CLASSES{if !self.resources(&vm,cls)?.is_empty(){return Err("Recovery blocked: network adapter present".into())}}
  let cls=Self::INTEGRATION[0];
  if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?!=3{return Err("Recovery blocked: guest services enabled".into())}
  let mut attached=false;
  for r in self.resources(&vm,"Msvm_StorageAllocationSettingData")?{
   let files=r.list("HostResource")?;let files:Vec<_>=files.iter().filter(|s|!s.trim().is_empty()).collect();
   if files.is_empty(){continue}
   if attached||files.len()!=1||r.text("ResourceSubType")?!="Microsoft:Hyper-V:Virtual Hard Disk"||!same(Path::new(files[0]),&disk){return Err("Remove both installer DVDs from this stopped VM; unexpected storage blocks recovery".into())}
   attached=true;
  }
  let xml=self.disk_info(&disk)?;
  if field(&xml,"Format")?!="3"||field(&xml,"Type")?!="3"||!field(&xml,"ParentPath")?.is_empty()||self.capacity(&disk)?!=p.capacity{return Err("Recovery requires the exact standalone dynamic builder VHDX".into())}
  if attached{self.verify_storage(&vm,&disk,&[])?;}
  let mut count=0;for r in self.scope.query("SELECT * FROM Msvm_StorageAllocationSettingData")?{if r.list("HostResource")?.iter().any(|v|same(Path::new(v),&disk)){count+=1}}
  if count!=usize::from(attached){return Err("Recovery disk is attached elsewhere".into())}
  if crate::install::auto_pending(p){self.builder_kvp(p,false)?;}else if one(self.resources(&vm,Self::INTEGRATION[1])?,Self::INTEGRATION[1])?.num("EnabledState")?!=3{return Err("KVP still enabled".into())}
  p.maintenance=true;p.save()?;
  if attached{
   let vm=self.require_off(p)?;self.verify_storage(&vm,&disk,&[])?;
   let r=self.resource(&vm,"Msvm_StorageAllocationSettingData","Microsoft:Hyper-V:Virtual Hard Disk")?;
   self.remove(vec![r])?;
  }
  self.require_off(p)?;self.standalone(&disk)?;Ok(disk)
 }
 pub fn abort_image_builder(&self,p:&Profile)->R<()>{
  if !crate::install::auto_pending(p){return Err("Not a builder profile".into())}
  self.stop(p,true)?;self.builder_kvp(p,false)
 }
 pub fn wait_image_builder(&self,p:&mut Profile,report:&dyn Fn(String),cancel:&AtomicBool)->R<()>{
  let wait=(||->R<()>{
   let setup=crate::install::read(p)?;let token=setup.auto.ok_or("Missing builder token")?;
   let start=Instant::now();let mut ready_at=None;let mut phase=String::new();let mut tick=0u32;
   loop{
    if cancel.load(Ordering::Relaxed){return Err("Image preparation cancelled".into())}
    if start.elapsed()>Duration::from_secs(3*3600){return Err("Installation timed out; incomplete image preserved".into())}
    if let Some(t)=ready_at{if Instant::now().duration_since(t)>Duration::from_secs(180){return Err("Guest did not shut down after Sysprep".into())}}
    let vm=self.own(p)?;
    match vm.num("EnabledState")?{
     3=>{if ready_at.is_none(){return Err("VM stopped without verified successful Sysprep; not exporting".into())}break},
     2=>{},32774 if ready_at.is_some()=>{thread::sleep(Duration::from_millis(500));continue},32770 if ready_at.is_none()=>{thread::sleep(Duration::from_millis(500));continue},_=>return Err("Unexpected setup VM state; not exporting".into())
    }
    self.basic()?;
    if tick%3==0{
     self.verify_storage(&vm,&p.disk(),&[setup.source.clone(),setup.helper.clone()])?;
     for cls in Self::NET_CLASSES{if !self.resources(&vm,cls)?.is_empty(){return Err("Unexpected network adapter in builder".into())}}
     for (cls,expected) in [(Self::INTEGRATION[0],3),(Self::INTEGRATION[1],2)]{if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?!=expected{return Err("Builder integration settings changed".into())}}
     if !self.snapshots(p)?.is_empty(){return Err("Unexpected checkpoint".into())}
     budget(p.used()?,p.budget)?;free(&p.folder,2*GB)?;
    }
    let kvp=one(vm.related("Msvm_KvpExchangeComponent")?,"owned VM KVP")?;
    let items=kvp.list("GuestExchangeItems")?;
    if let Some(next)=builder_status(&items,&token)?{
     if next=="failed"{return Err("Guest edition/build check or Sysprep failed; image not ready".into())}
     if next=="encrypted"{return Err("Guest system disk is encrypted or cannot be verified as fully decrypted. A portable VHDX cannot be exported; no BitLocker settings were changed.".into())}
     if next=="ready"&&ready_at.is_none(){ready_at=Some(Instant::now());}
     if phase!=next{phase=next.to_owned();report(match next{"audit"=>"Windows installed; checking edition and preparing Sysprep…","sysprep"=>"Guest Sysprep is running…",_=>"Generalized image confirmed; waiting for clean guest shutdown…"} .into());}
    }
    if tick%15==0&&phase.is_empty(){report(format!("Waiting for installation inside Hyper-V • {} min • Cancel is available. Press Space in VMConnect if DVD prompt remains.",start.elapsed().as_secs()/60))}
    tick=tick.wrapping_add(1);for _ in 0..10{if cancel.load(Ordering::Relaxed){return Err("Image preparation cancelled".into())}thread::sleep(Duration::from_millis(200));}
   }
   if cancel.load(Ordering::Relaxed){return Err("Image preparation cancelled".into())}
   self.builder_kvp(p,false)?;
   self.verify_setup(p,&crate::install::read(p)?)?;
   self.finish_setup_inner(p)
  })();
  if let Err(e)=wait{let cleanup=if crate::install::auto_pending(p){self.abort_image_builder(p)}else{Ok(())};return Err(format!("{e} | Builder cleanup: {cleanup:?}"))}Ok(())
 }
 pub fn finish_setup(&self,p:&mut Profile)->R<()>{
  if crate::install::auto_pending(p){return Err("Automatic builder requires verified Sysprep completion; manual ready is blocked".into())}self.finish_setup_inner(p)
 }
 fn finish_setup_inner(&self,p:&mut Profile)->R<()>{
  let vm=self.require_off(p)?;let setup=crate::install::read(p)?;
  if p.maintenance||p.lab||!p.snapshot.is_empty(){return Err("Setup cannot be finalized".into())}
  self.verify_storage(&vm,&p.disk(),&[setup.source.clone(),setup.helper.clone()])?;
  let mut remove=Vec::new();for r in self.resources(&vm,"Msvm_StorageAllocationSettingData")?{
   let files=r.list("HostResource")?;if r.text("ResourceSubType")?=="Microsoft:Hyper-V:Virtual CD/DVD Disk"&&files.len()==1&&[&setup.source,&setup.helper].iter().any(|x|same(Path::new(&files[0]),x)){remove.push(r)}
  }if remove.len()!=2{return Err("Both setup media were not verified".into())}self.remove(remove)?;
  self.verify_storage(&vm,&p.disk(),&[])?;
  self.firmware(&vm,false)?;
  p.ready=true;p.save()?;crate::install::finish(p)
 }
 const NET_CLASSES:[&'static str;3]=["Msvm_EthernetPortAllocationSettingData","Msvm_SyntheticEthernetPortSettingData","Msvm_EmulatedEthernetPortSettingData"];
 const INTEGRATION:[&'static str;2]=["Msvm_GuestServiceInterfaceComponentSettingData","Msvm_KvpExchangeComponentSettingData"];
 pub fn verify_lab(&self,p:&Profile)->R<()>{self.basic()?;let vm=self.own(p)?;let iso=crate::install::check_observer(p)?;
  let disk=self.resource(&vm,"Msvm_StorageAllocationSettingData","Microsoft:Hyper-V:Virtual Hard Disk")?.list("HostResource")?;
  if disk.len()!=1{return Err("LAB disk allocation invalid".into())}let path=PathBuf::from(&disk[0]);
  if !path.parent().map(|x|same(x,&p.folder)).unwrap_or(false)||path.extension().and_then(|s|s.to_str())!=Some("avhdx"){return Err("LAB disk outside owned checkpoint".into())}
  self.lab_devices(&vm,&path,&[iso])?;for cls in Self::NET_CLASSES{if !self.resources(&vm,cls)?.is_empty(){return Err("Network adapter still present".into())}}for cls in Self::INTEGRATION{if one(self.resources(&vm,cls)?,cls)?.num("EnabledState")?!=3{return Err("Integration not disabled".into())}}if !p.lab||p.snapshot.is_empty()||one(self.snapshots(p)?,"lab checkpoint")?.text("InstanceID")?!=p.snapshot{return Err("Lab checkpoint not verified".into())}if vm.num("EnabledState")?==3{let active=self.active_disk(p)?;let xml=self.disk_info(&active)?;if same(&active,&p.disk())||field(&xml,"Type")?!="4"||!same(Path::new(&field(&xml,"ParentPath")?),&p.disk()){return Err("Isolated writable layer not verified".into())}}Ok(())}
 pub fn start(&self,p:&mut Profile,ram:u64,cpu:u64,net:bool,switch:&str,reset:bool,lab:bool,budget_:u64,cam:bool,mic:bool,files:bool,report:&dyn Fn(String),cancel:&AtomicBool)->R<()>{
  if crate::install::auto_pending(p){return Err("Interrupted image builder. Use emergency power off to disable KVP; do not start or mark this image ready.".into())}
  if p.maintenance{return Err("Incomplete maintenance/creation; inspect Hyper-V and files".into())}
  if crate::install::pending(p)&&!p.ready{
   if lab{return Err("Finish Windows installation first".into())}
   return self.boot_setup(p,&crate::install::read(p)?,report,cancel)
  }
  self.basic()?; // no host DVD/VHDX mounting and no Enhanced Session redirection
  if !lab&&(cam||mic||files){return Err("No-host-mount mode uses Basic Session; disable camera, microphone and clipboard/file redirection. No global policy is changed.".into())}
  let vm=self.own(p)?;if vm.num("EnabledState")?!=3{if lab||p.lab{return Err("Power off and reset protected session first".into())}return self.connect(p)}
  if !p.snapshot.is_empty()||p.lab{self.reset(p)?;}
  p.budget=budget_;budget(p.used()?,p.budget)?;p.save()?;
  if lab{self.basic()?;} // protected sessions always require Basic mode
  if !self.snapshots(p)?.is_empty()||!same(&self.active_disk(p)?,&p.disk()){return Err("Unexpected external checkpoint or disk".into())}
  if p.fixed{let xml=self.disk_info(&p.disk())?;if field(&xml,"Type")?!="2"||!field(&xml,"ParentPath")?.is_empty(){return Err("Fixed disk verification failed".into())}}
  free(&p.folder,4*GB)?;
  self.enable_guest_tpm(p)?;self.secure_guest(p,&self.identity(p)?)?;
  self.verify_storage(&vm,&p.disk(),&[])?;
  self.set_resources(p,ram,cpu)?;
  if lab{
   if !p.ready||p.fixed||p.parent.is_some(){return Err("LAB requires a ready own dynamic base (not imported or fixed)".into())}
   self.lab_devices(&vm,&p.disk(),&[])?;if !same(&self.active_disk(p)?,&p.disk()){return Err("Base disk mismatch".into())}
   for cls in Self::NET_CLASSES{self.remove(self.resources(&vm,cls)?)?;}
   for cls in Self::INTEGRATION{let r=one(self.resources(&vm,cls)?,cls)?;r.set("EnabledState",Val::int(3))?;self.modify(&[&r])?;}
   p.lab=true;p.save()?;self.checkpoint(p)?;
   p.maintenance=true;p.save()?;let iso=crate::install::observer_iso(p)?;
   self.dvd(&self.require_off(p)?,"1",&iso)?;p.maintenance=false;p.save()?;self.verify_lab(p)?;
  }else{
   if !p.ready{self.isolate_unready(p)?;}else{self.network(p,net,switch)?;}if p.ready&&reset&&!p.fixed{self.checkpoint(p)?;}
   // Basic Session provides no camera, microphone, clipboard or drive
   // redirection; do not modify a guest registry hive on the host.
  }
  budget(p.used()?,p.budget)?;self.scope.method(&self.identity(p)?,"RequestStateChange",vec![("RequestedState",Val::int(2))])?;self.connect(p)
 }
 pub fn connect(&self,p:&Profile)->R<()>{self.basic()?;self.identity(p)?;Command::new(sys("vmconnect.exe")?).arg("localhost").arg(p.name()).spawn().map_err(err)?;Ok(())}
 pub fn stop(&self,p:&Profile,emergency:bool)->R<()>{
  let vm=self.identity(p)?;if vm.num("EnabledState")?==3{return Ok(())}
  if emergency{
   let start=Instant::now();let mut requested=false;
   loop{
    let vm=self.identity(p)?;let state=vm.num("EnabledState")?;
    if state==3{return Ok(())}
    if start.elapsed()>=Duration::from_secs(60){return Err(format!("Emergency off not confirmed (state {state}); VM/files preserved"))}
    if !requested&&!transition_state(state){
     match self.scope.method(&vm,"RequestStateChange",vec![("RequestedState",Val::int(3))]){
      Ok(_)=>requested=true,
      Err(e) if invalid_state(&e)=>{},
      Err(e)=>return Err(e),
     }
    }
    thread::sleep(Duration::from_millis(250));
   }
  }
  let c=one(vm.related("Msvm_ShutdownComponent")?,"guest shutdown service")?;self.scope.method(&c,"InitiateShutdown",vec![("Force",Val::bool(false)),("Reason",Val::string("Windows Sandbox Manager Rust")?)])?;Ok(())
 }
 pub fn compact(&self,p:&mut Profile,cleanup:bool)->R<()>{
  if !p.ready||p.parent.is_some()||p.fixed||p.lab||!p.snapshot.is_empty()||!self.snapshots(p)?.is_empty(){return Err("Compaction requires ready standalone dynamic base, no checkpoints".into())}
  let path=self.active_disk(p)?;if !same(&path,&p.disk()){return Err("Base path mismatch".into())}
  let xml=self.disk_info(&path)?;if field(&xml,"Type")?!="3"||!field(&xml,"ParentPath")?.is_empty(){return Err("Not standalone dynamic VHDX".into())}
  let mut n=0;for r in self.scope.query("SELECT * FROM Msvm_StorageAllocationSettingData")?{if r.list("HostResource")?.iter().any(|f|same(Path::new(f),&path)){n+=1}}if n!=1{return Err("Disk allocation not unique".into())}
  if cleanup{return Err("Run component cleanup inside the trusted guest, then shut it down and use Compact VHDX. Host mounting is disabled.".into())}
  free(&p.folder,4*GB)?;p.maintenance=true;p.save()?;
  self.scope.method(&self.scope.one("Msvm_ImageManagementService")?,"CompactVirtualHardDisk",vec![("Path",Val::string(path.to_str().ok_or("disk path")?)?),("Mode",Val::int(3))])?;p.maintenance=false;p.save()
 }
}
pub fn same(a:&Path,b:&Path)->bool{a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())}
pub fn field(xml:&str,k:&str)->R<String>{
 let needle=format!("NAME=\"{}\"",k.to_ascii_uppercase());let upper=xml.to_ascii_uppercase();let i=upper.find(&needle).ok_or(format!("VHDX metadata absent: {k}"))?;
 let tail=&xml[i..];let end=tail.to_ascii_uppercase().find("</PROPERTY>").or_else(||tail.find("/>")).ok_or("Invalid XML property")?;let part=&tail[..end];let upp=part.to_ascii_uppercase();
 if let Some(j)=upp.find("<VALUE>"){let end=upp[j+7..].find("</VALUE>").ok_or("Invalid XML value")?+j+7;Ok(part[j+7..end].replace("&quot;","\"").replace("&apos;","'").replace("&lt;","<").replace("&gt;",">").replace("&amp;","&"))}else{Ok(String::new())}
}
pub fn run(name:&str,args:&[String],log:&Path)->R<String>{let o=Command::new(sys(name)?).args(args).creation_flags(0x08000000).output().map_err(err)?;let mut f=fs::OpenOptions::new().create(true).append(true).open(log).map_err(err)?;f.write_all(&o.stdout).map_err(err)?;f.write_all(&o.stderr).map_err(err)?;let txt=String::from_utf8_lossy(&o.stdout).into_owned();if !o.status.success(){return Err(format!("{name}: {:?}; log {}",o.status.code(),log.display()))}Ok(txt)}

fn builder_status(items:&[String],token:&str)->R<Option<&'static str>>{
 if items.len()>64||items.iter().any(|x|x.len()>8192){return Err("Unexpected KVP payload size".into())}
 let mut found=None;
 for item in items{if field(item,"Name").as_deref()!=Ok("WSMImageBuilder"){continue}
  if found.is_some(){return Err("Duplicate image builder status".into())}
  let value=field(item,"Data")?;
  let Some(status)=value.strip_prefix(token).and_then(|x|x.strip_prefix(':'))else{continue};
  found=Some(match status{"audit"=>"audit","sysprep"=>"sysprep","ready"=>"ready","failed"=>"failed","encrypted"=>"encrypted",_=>return Err("Unexpected image builder status".into())});
 }Ok(found)
}
pub fn builder_self_test()->bool{
 let t="0123456789abcdef0123456789abcdef";
 let item=|value:&str|format!(r#"<INSTANCE><PROPERTY NAME="Name"><VALUE>WSMImageBuilder</VALUE></PROPERTY><PROPERTY NAME="Data"><VALUE>{value}</VALUE></PROPERTY></INSTANCE>"#);
 let good=item(&format!("{t}:ready"));builder_status(&[good.clone()],t)==Ok(Some("ready"))&&builder_status(&[good.clone()], "other")==Ok(None)&&builder_status(&[good.clone(),good],t).is_err()&&builder_status(&[item(&format!("{t}:unknown"))],t).is_err()&&builder_status(&[],t)==Ok(None)
}
