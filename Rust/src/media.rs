// Virtual disk attachment is scoped to an RAII handle. Only an exact newly
// created, verified file-backed RAW disk may be initialized/formatted.
use crate::{hyper::{self,Hv,Profile,GB,err},wmi::{Scope,Obj,Val,R,one}};
use std::{path::{Path,PathBuf},ptr,fs,thread,time::Duration,os::windows::{ffi::OsStrExt,fs::MetadataExt}};
#[repr(C)] struct Guid{a:u32,b:u16,c:u16,d:[u8;8]}
#[repr(C)] struct Storage{device:u32,vendor:Guid}
#[repr(C)] struct AttachParams{version:u32,reserved:u32}
type H=isize;
#[link(name="virtdisk")]extern "system"{
 fn OpenVirtualDisk(kind:*const Storage,path:*const u16,access:u32,flags:u32,params:*const core::ffi::c_void,handle:*mut H)->u32;
 fn AttachVirtualDisk(handle:H,security:*const core::ffi::c_void,flags:u32,provider:u32,params:*const AttachParams,overlap:*const core::ffi::c_void)->u32;
 fn GetVirtualDiskPhysicalPath(handle:H,bytes:*mut u32,path:*mut u16)->u32;
 fn DetachVirtualDisk(handle:H,flags:u32,provider:u32)->u32;
}
#[link(name="kernel32")]extern "system"{
 fn CloseHandle(h:H)->i32;fn QueryDosDeviceW(name:*const u16,p:*mut u16,max:u32)->u32;
 fn GetDriveTypeW(p:*const u16)->u32;
 fn CreateFileW(name:*const u16,access:u32,share:u32,security:*const core::ffi::c_void,creation:u32,flags:u32,template:H)->H;
 fn DeviceIoControl(h:H,code:u32,input:*const core::ffi::c_void,input_len:u32,output:*mut core::ffi::c_void,output_len:u32,returned:*mut u32,overlap:*mut core::ffi::c_void)->i32;
}
fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
fn check(code:u32,action:&str)->R<()>{if code==0{Ok(())}else{Err(format!("{action}: Win32 {code}"))}}
pub struct Attached{h:H}
impl Attached{
 pub fn open(p:&Path,iso:bool,readonly:bool)->R<Self>{hyper::safe_file(p)?;let kind=Storage{device:if iso{1}else{3},vendor:Guid{a:0xec984aec,b:0xa0f9,c:0x47e9,d:[0x90,0x1f,0x71,0x41,0x5a,0x66,0x34,0x5b]}};let mut h=0;unsafe{
  check(OpenVirtualDisk(&kind,wide(p).as_ptr(),if iso||readonly{0x000d0000}else{0x000e0000},0,ptr::null(),&mut h),"OpenVirtualDisk")?;
  let r=AttachVirtualDisk(h,ptr::null(),if iso{1}else if readonly{3}else{2},0,&AttachParams{version:1,reserved:0},ptr::null());if r!=0{CloseHandle(h);check(r,"AttachVirtualDisk")?;}
 }Ok(Self{h})}
 fn device(&self)->R<String>{let mut p=[0u16;1024];let mut bytes=2048;unsafe{check(GetVirtualDiskPhysicalPath(self.h,&mut bytes,p.as_mut_ptr()),"Physical path")?;}Ok(String::from_utf16_lossy(&p[..p.iter().position(|x|*x==0).unwrap_or(1024)]))}
 pub fn detach(mut self)->R<()>{unsafe{check(DetachVirtualDisk(self.h,0,0),"DetachVirtualDisk")?;CloseHandle(self.h);self.h=0;}Ok(())}
 pub fn number(&self)->R<u64>{let p=self.device()?.to_ascii_lowercase();p.strip_prefix(r"\\.\physicaldrive").ok_or("Physical disk path not confirmed")?.parse().map_err(err)}
 pub fn iso_root(&self)->R<PathBuf>{let p=self.device()?.to_ascii_lowercase();let n=p.strip_prefix(r"\\.\cdrom").ok_or("CDROM path not confirmed")?.parse::<u32>().map_err(err)?;let target=format!(r"\Device\CdRom{n}");for _ in 0..30{for l in b'A'..=b'Z'{let letter=format!("{}:",l as char);let root=PathBuf::from(format!("{letter}\\"));let mut b=[0u16;4096];unsafe{if GetDriveTypeW(wide(&root).as_ptr())==5&&QueryDosDeviceW(wide(Path::new(&letter)).as_ptr(),b.as_mut_ptr(),4096)>0{let s=String::from_utf16_lossy(&b[..b.iter().position(|x|*x==0).unwrap_or(4096)]);if s.eq_ignore_ascii_case(&target){return Ok(root)}}}}thread::sleep(Duration::from_millis(300));}Err("Attached ISO drive letter not found".into())}
}
impl Drop for Attached{fn drop(&mut self){unsafe{if self.h!=0{DetachVirtualDisk(self.h,0,0);CloseHandle(self.h);}}}}
const EFI:&str="c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const MSR:&str="e3c9e316-0b5c-4db8-817d-f92df00215ae";
const BASIC:&str="ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
struct Guest<'a>{attachment:&'a Attached,s:Scope,num:u64,cap:u64}
impl<'a> Guest<'a>{
 fn new(a:&'a Attached,capacity:u64)->R<Self>{Ok(Self{attachment:a,s:Scope::connect(r"root\Microsoft\Windows\Storage")?,num:a.number()?,cap:capacity})}
 fn disk(&self)->R<Obj>{for _ in 0..30{if self.attachment.number()?!=self.num{return Err("Disk identity changed".into())}let rows=self.s.query(&format!("SELECT * FROM MSFT_Disk WHERE Number={}",self.num))?;if rows.is_empty(){thread::sleep(Duration::from_millis(300));continue;}let d=one(rows,"exact virtual disk")?;if d.num("BusType")?!=15||d.boolean("IsBoot")?||d.boolean("IsSystem")?||d.boolean("IsReadOnly")?||d.num("Size")?!=self.cap{return Err("Safety check: disk isn't the exact file-backed non-system VHDX".into())}return Ok(d)}Err("Virtual disk not visible in Storage WMI".into())}
 fn parts(&self)->R<Vec<Obj>>{self.disk()?;self.s.query(&format!("SELECT * FROM MSFT_Partition WHERE DiskNumber={}",self.num))}
 fn kind(p:&Obj,k:&str)->R<bool>{Ok(p.text("GptType")?.trim_matches(['{','}']).eq_ignore_ascii_case(k))}
 fn part(&self,k:&str)->R<Obj>{for _ in 0..20{let mut a=Vec::new();for p in self.parts()?{if Self::kind(&p,k)?{a.push(p)}}if !a.is_empty(){let p=one(a,"unique GPT partition")?;if p.num("DiskNumber")?!=self.num||p.boolean("IsBoot")?||p.boolean("IsSystem")?{return Err("Unsafe partition".into())}return Ok(p)}thread::sleep(Duration::from_millis(250));}Err("Partition not found".into())}
 fn create(&self,k:&str,size:Option<u64>)->R<()>{let d=self.disk()?;let mut args=vec![("GptType",Val::string(&format!("{{{k}}}"))?),("IsHidden",Val::bool(false))];if let Some(n)=size{args.push(("Size",Val::u64(n)?));}else{args.push(("UseMaximumSize",Val::bool(true)));}self.s.method(&d,"CreatePartition",args)?;Ok(())}
 fn letter(&self,k:&str)->R<PathBuf>{let part=self.part(k)?;self.letter_for(part,k)}
 fn letter_for(&self,part:Obj,k:&str)->R<PathBuf>{
  let idx=part.num("PartitionNumber")?;let verified=||->R<Obj>{let mut matches=Vec::new();for p in self.parts()?{if p.num("PartitionNumber")?==idx&&Self::kind(&p,k)?{matches.push(p)}}let p=one(matches,"exact GPT partition")?;if p.num("DiskNumber")?!=self.num||p.boolean("IsBoot")?||p.boolean("IsSystem")?{return Err("Unsafe partition".into())}Ok(p)};
  let part=verified()?;
  if drive_letter(&part.text("DriveLetter")?)?.is_none(){
   self.s.method(&part,"AddAccessPath",vec![("AssignDriveLetter",Val::bool(true))])?;
  }
  // The storage provider may publish the new letter asynchronously. Wait only
  // in this worker, always re-verifying exact partition and VHDX ownership.
  for attempt in 0..24{
   let part=verified()?;
   if let Some(l)=drive_letter(&part.text("DriveLetter")?)?{
    let mut matches=Vec::new();
    for p in self.s.query("SELECT * FROM MSFT_Partition")?{
     if drive_letter(&p.text("DriveLetter")?)?==Some(l){matches.push(p)}
    }
    if !matches.is_empty(){
     let p=one(matches,"drive letter ownership")?;let root=PathBuf::from(format!(r"{l}:\"));let sys=std::env::var("SystemRoot").map_err(err)?;let system_drive=sys.get(..3).ok_or("SystemRoot unavailable")?;
     if p.num("DiskNumber")?!=self.num||p.num("PartitionNumber")?!=idx||p.boolean("IsBoot")?||p.boolean("IsSystem")?||!Self::kind(&p,k)?||hyper::same(&root,Path::new(system_drive)){return Err("Host drive safeguard: drive letter belongs to a different or system partition".into())}
     // Independently ask the opened Windows volume for its device and partition
     // numbers. A mismatched result must never be retried or ignored.
     self.disk()?;
     match volume_identity(l){Ok((disk,partition))=>{
      if !same_volume(self.num,idx,disk,partition){return Err("Host drive safeguard: OS volume identity mismatch".into())}
      self.disk()?;return Ok(root)
     },Err(e)=>{if attempt==23{return Err(format!("Virtual volume not available for identity verification: {e}"))}}}
    }
   }
   if attempt<23{thread::sleep(Duration::from_millis(250));}
  }
  Err("Drive letter unverified after waiting for the verified VHDX partition; no further writes performed".into())
 }
 fn installed_windows(&self)->R<PathBuf>{let mut matches=Vec::new();for p in self.parts()?{if Self::kind(&p,BASIC)?{let root=self.letter_for(p,BASIC)?;let hive=root.join("Windows").join("System32").join("config").join("SOFTWARE");if hive.is_file(){hyper::safe_file(&hive)?;matches.push(hive)}}}if matches.len()!=1{return Err("Cannot identify a unique guest Windows SOFTWARE hive".into())}Ok(matches.remove(0))}
 fn format(&self,k:&str,fs:&str,label:&str)->R<()>{
  let letter=self.letter(k)?;let p=self.part(k)?;let idx=p.num("PartitionNumber")?;
  let v=one(p.related("MSFT_Volume")?,"associated volume")?;
  let l=drive_letter(&v.text("DriveLetter")?)?.ok_or("Volume has no verified drive letter")?;
  if !hyper::same(&PathBuf::from(format!(r"{l}:\")),&letter){return Err("Volume mismatch".into())}
  self.disk()?;let (disk,partition)=volume_identity(l)?;
  if !same_volume(self.num,idx,disk,partition){return Err("Host drive safeguard: pre-format device mismatch".into())}
  self.s.method(&v,"Format",vec![("FileSystem",Val::string(fs)?),("FileSystemLabel",Val::string(label)?),("Full",Val::bool(false)),("Force",Val::bool(false))])?;Ok(())
 }
 fn prepare(&self)->R<()>{let mut d=self.disk()?;if d.boolean("IsOffline")?{self.s.method(&d,"Online",vec![])?;d=self.disk()?;}if d.num("PartitionStyle")?!=0||!self.parts()?.is_empty(){return Err("Not an empty RAW VHDX; refusal to format".into())}self.s.method(&d,"Initialize",vec![("PartitionStyle",Val::int(2))])?;self.create(EFI,Some(300*1024*1024))?;let mut msr=false;for p in self.parts()?{msr|=Self::kind(&p,MSR)?;}if !msr{self.create(MSR,Some(16*1024*1024))?;}self.create(BASIC,None)?;self.format(EFI,"FAT32","WSM-EFI")?;self.format(BASIC,"NTFS","WSM-Windows")?;Ok(())}
}
// CIM Char16 is commonly exposed through Automation as VT_UI2, i.e. a
// decimal code (69), not a BSTR ("E"). Normalize both strictly, never guess.
fn drive_letter(raw:&str)->R<Option<char>>{
 let x=raw.trim();if x.is_empty()||x=="0"||x=="\0"{return Ok(None)}
 let ch=if x.len()==1&&x.as_bytes()[0].is_ascii_alphabetic(){x.as_bytes()[0] as char}
 else if x.bytes().all(|b|b.is_ascii_digit()){
  let n=x.parse::<u32>().map_err(|_|"Invalid drive letter code")?;
  char::from_u32(n).filter(|c|c.is_ascii_alphabetic()).ok_or("Invalid drive letter code")?
 }else{return Err("Invalid storage drive letter value".into())};
 Ok(Some(ch.to_ascii_uppercase()))
}
fn same_volume(disk:u64,part:u64,actual_disk:u32,actual_part:u32)->bool{
 part>0&&part!=u32::MAX as u64&&disk==actual_disk as u64&&part==actual_part as u64
}
fn volume_identity(letter:char)->R<(u32,u32)>{
 if !letter.is_ascii_uppercase(){return Err("Invalid volume letter".into())}
 // Open the volume with zero desired access; this is a read-only identity
 // query, including for unformatted partitions. No raw writes are performed.
 let path=format!(r"\\.\{letter}:");let mut data=[0u32;3];let mut returned=0;
 unsafe{
  let h=CreateFileW(wide(Path::new(&path)).as_ptr(),0,7,ptr::null(),3,0,0);
  if h==-1{return Err(err(std::io::Error::last_os_error()))}
  let ok=DeviceIoControl(h,0x002d1080,ptr::null(),0,data.as_mut_ptr().cast(),12,&mut returned,ptr::null_mut());
  let e=std::io::Error::last_os_error();CloseHandle(h);
  if ok==0{return Err(err(e))}
 }
 if returned<12||data[0]!=7||data[2]==0||data[2]==u32::MAX{return Err("Volume device identity not confirmed".into())}
 Ok((data[1],data[2]))
}
fn letter_self_test()->bool{
 [("E",Some('E')),("e",Some('E')),("69",Some('E')),("101",Some('E')),("90",Some('Z')),("122",Some('Z')),("",None),("0",None),("\0",None)].iter().all(|(s,v)|drive_letter(s).ok()==Some(*v))
 &&["1","64","91","123","E:","C:\\","65x","-1","65536","é"].iter().all(|s|drive_letter(s).is_err())
 &&same_volume(7,3,7,3)&&!same_volume(7,3,0,3)&&!same_volume(7,3,7,2)&&!same_volume(7,0,7,0)&&!same_volume(7,u32::MAX as u64,7,u32::MAX)
}
fn values(text:&str)->Vec<(&str,&str)>{text.lines().filter_map(|l|{let (k,v)=l.split_once(':')?;Some((k.trim(),v.trim()))}).collect()}
pub fn eligible(mode:&str,arch:&str,version:&str,edition:&str,install:&str)->bool{let build=version.split('.').nth(2).and_then(|s|s.parse::<u32>().ok()).unwrap_or(0);let e=edition.to_ascii_lowercase();arch.eq_ignore_ascii_case("x64")&&install.eq_ignore_ascii_case("Client")&&if mode=="win10"{build==17763&&matches!(e.as_str(),"enterprises"|"enterprisesn"|"enterpriseseval"|"enterprisesneval")}else{(if mode=="win11-21h2"{build==22000}else{build>=22621})&&["professional","enterprise","education","iotenterprise"].iter().any(|p|e.starts_with(p))}}
fn image_info(mode:&str,index:u32,t:&str)->Option<(u64,String)>{let vals=values(t);let start=vals.iter().position(|(k,v)|*k=="Index"&&v.parse::<u32>().ok()==Some(index))?;let f=|key:&str|vals[start+1..].iter().take_while(|(k,_)|*k!="Index").find(|(k,_)|*k==key).map(|(_,v)|*v).unwrap_or("");if !eligible(mode,f("Architecture"),f("Version"),f("Edition"),f("Installation")){return None;}let bytes=f("Size").chars().filter(|c|c.is_ascii_digit()).collect::<String>().parse().ok()?;Some((bytes,format!("{} / {}",f("Name"),f("Version"))))}
#[derive(Clone,Debug)]
pub struct Choice{pub index:u32,pub bytes:u64,pub name:String}
pub fn choices(mode:&str,image:&Path,scratch:&Path,log:&Path)->R<Vec<Choice>>{
 let img=format!("/ImageFile:{}",image.display());let sc=format!("/ScratchDir:{}",scratch.display());let lg=format!("/LogPath:{}",log.parent().ok_or("Log directory")?.join("dism.log").display());
 let overview=hyper::run("dism.exe",&["/English".into(),"/Get-ImageInfo".into(),img.clone(),sc.clone(),lg.clone()],log)?;
 let mut out=Vec::new();for (k,v) in values(&overview){if k!="Index"{continue}let i=v.parse::<u32>().map_err(err)?;if out.len()>=128{return Err("Too many eligible images".into())}let txt=hyper::run("dism.exe",&["/English".into(),"/Get-ImageInfo".into(),img.clone(),format!("/Index:{i}"),sc.clone(),lg.clone()],log)?;if let Some((bytes,name))=image_info(mode,i,&txt){out.push(Choice{index:i,bytes,name});}}
 if out.is_empty(){return Err(format!("No matching x64 build/edition. See {}",log.display()))}Ok(out)
}
pub fn choose(mut candidates:Vec<Choice>,select:&dyn Fn(Vec<Choice>)->R<u32>)->R<Choice>{if candidates.len()==1{return Ok(candidates.remove(0))}let i=select(candidates.clone())?;candidates.into_iter().find(|c|c.index==i).ok_or("Selected image is not eligible".into())}
pub fn deploy(hv:&Hv,mode:&str,folder:PathBuf,source:&Path,capacity:u64,budget:u64,fixed:bool,ram:u64,cpu:u64,report:&dyn Fn(String),select:&dyn Fn(Vec<Choice>)->R<u32>)->R<Profile>{
 hyper::safe_file(source)?;let ext=source.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();if !matches!(ext.as_str(),"iso"|"wim"|"esd"){return Err("Select ISO/WIM/ESD".into())}
 let attachment=if ext=="iso"{Some(Attached::open(source,true,true)?)}else{None};
 let image=if let Some(a)=&attachment{let root=a.iso_root()?;let w=root.join("sources").join("install.wim");if w.is_file(){w}else{let e=root.join("sources").join("install.esd");if !e.is_file(){return Err("No install.wim/esd in ISO".into())}e}}else{source.to_path_buf()};
 let scratch=folder.join("scratch");fs::create_dir(&scratch).map_err(err)?;let log=folder.join("deployment.txt");let img=format!("/ImageFile:{}",image.display());let sc=format!("/ScratchDir:{}",scratch.display());let lg=format!("/LogPath:{}",folder.join("dism.log").display());
 report("Reading image metadata (DISM)…".into());
 let Choice{index,bytes,name}=choose(choices(mode,&image,&scratch,&log)?,select)?;
if bytes==0||bytes.saturating_add(GB)>capacity{return Err("Guest disk capacity too small".into())}let required=bytes.saturating_add(4*GB).max(if mode=="win10"{20*GB}else{30*GB}).max(if fixed{capacity+4*GB}else{0});hyper::free(&folder,required)?;hyper::budget(if fixed{capacity+ram*1048576+2*GB}else{bytes},budget)?;
 report(format!("Preparing {name} — verified new VHDX…"));let disk=folder.join("system.vhdx");hv.new_disk(&disk,capacity,None,fixed)?;if hv.capacity(&disk)?!=capacity{return Err("Created disk capacity mismatch".into())}
 {let a=Attached::open(&disk,false,false)?;let g=Guest::new(&a,capacity)?;g.prepare()?;let win=g.letter(BASIC)?;report("DISM applying Compact OS — please wait…".into());hyper::run("dism.exe",&["/English".into(),"/Apply-Image".into(),img,format!("/Index:{index}"),format!("/ApplyDir:{}",win.display()),"/Compact".into(),"/CheckIntegrity".into(),sc,lg],&log)?;
 let win2=g.letter(BASIC)?;let efi=g.letter(EFI)?;if !hyper::same(&win,&win2)||hyper::same(&win,&efi){return Err("Drive ownership changed".into())}let hive=win.join("Windows").join("System32").join("config").join("SYSTEM");hyper::safe_file(&hive)?;
 hyper::run("bcdboot.exe",&[win.join("Windows").to_string_lossy().into_owned(),"/s".into(),efi.to_string_lossy().trim_end_matches('\\').into(),"/f".into(),"UEFI".into(),"/c".into()],&log)?;
 if !efi.join("EFI/Microsoft/Boot/BCD").is_file()||!efi.join("EFI/Boot/bootx64.efi").is_file(){return Err("UEFI boot files not confirmed".into())}}
 drop(attachment);report("Registering Hyper-V VM…".into());let p=hv.create(mode,folder,None,capacity,budget,fixed,ram,cpu)?;hyper::budget(p.used()?,budget)?;Ok(p)
}
pub fn import(hv:&Hv,mode:&str,folder:PathBuf,source:PathBuf,budget:u64,ram:u64,cpu:u64)->R<Profile>{let m=hyper::safe_file(&source)?;if !source.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("vhdx")).unwrap_or(false){return Err("Use standalone VHDX".into())}for slot in hv.scope.query("SELECT * FROM Msvm_StorageAllocationSettingData")?{if slot.list("HostResource")?.iter().any(|p|hyper::same(Path::new(p),&source)){return Err("VHDX is already attached to another VM. Import an independent copy instead.".into())}}let cap=hv.capacity(&source)?;if cap==0{return Err("Invalid capacity".into())}hyper::free(&folder,4*GB)?;hyper::budget(hyper::size(&source)?,budget)?;let disk=folder.join("system.vhdx");hv.new_disk(&disk,0,Some(&source),false)?;if hv.capacity(&disk)?!=cap||hyper::safe_file(&source)?.last_write_time()!=m.last_write_time(){return Err("Imported base changed".into())}hv.create(mode,folder,Some(source),cap,budget,false,ram,cpu)}
pub fn self_test()->bool{if !letter_self_test(){return false}let sample="Version: 10.0.26100.1\nIndex : 1\nName : Windows LTSC\nArchitecture : x64\nVersion : 10.0.17763\nEdition : EnterpriseSEval\nInstallation : Client\nSize : 12,345 bytes\n";image_info("win10",1,sample).map(|v|v.0)==Some(12345)&&image_info("win11",1,sample).is_none()&&image_info("win10",2,sample).is_none()&&!eligible("win10","arm64","10.0.17763","EnterpriseS","Client")}

pub fn guest_policies(hv:&Hv,p:&Profile,cam:bool,mic:bool,files:bool)->R<()>{
 let disk=hv.active_disk(p)?;let capacity=hv.capacity(&disk)?;if capacity!=p.capacity{return Err("Guest disk capacity mismatch".into())}
 let a=Attached::open(&disk,false,false)?;let g=Guest::new(&a,capacity)?;let hive=g.installed_windows()?;g.disk()?;
 // Same temporary-hive approach as C#; no normal host policy key is touched.
 // Use a unique HKLM child and always attempt unload, even on a failed write.
 let key=format!("HKLM\\WSM_Guest_Rust_{}",hyper::unique());let log=p.folder.join("guest-policy.txt");
 hyper::run("reg.exe",&["load".into(),key.clone(),hive.to_string_lossy().into_owned()],&log)?;
 let sub=format!("{key}\\Policies\\Microsoft\\Windows NT\\Terminal Services");
 let result=(||->R<()>{for (name,value) in [("fDisableCameraRedir",!cam),("fDisableAudioCapture",!mic),("fDisableClip",!files),("fDisableCdm",!files),("fDisablePNPRedir",true),("fDisableCpm",true)]{
  hyper::run("reg.exe",&["add".into(),sub.clone(),"/v".into(),name.into(),"/t".into(),"REG_DWORD".into(),"/d".into(),if value{"1".into()}else{"0".into()},"/f".into()],&log)?;
 }Ok(())})();
 let unloaded=hyper::run("reg.exe",&["unload".into(),key.clone()],&log);
 if let Err(e)=unloaded{return Err(format!("Guest hive not unloaded: {key}; {e}. Do not start VM."))}result?;
 drop(g);drop(a);Ok(())
}
// Install the observer ONLY in the verified disposable checkpoint layer.
pub fn guest_lab_observer(hv:&Hv,p:&Profile)->R<()>{
 hv.verify_lab(p)?;let disk=hv.active_disk(p)?;if hyper::same(&disk,&p.disk())||disk.extension().and_then(|s|s.to_str())!=Some("avhdx"){return Err("LAB observer requires a writable checkpoint disk".into())}
 let capacity=hv.capacity(&disk)?;if capacity!=p.capacity{return Err("Guest disk capacity mismatch".into())}
 let a=Attached::open(&disk,false,false)?;let g=Guest::new(&a,capacity)?;let hive=g.installed_windows()?;
 let drive=hive.ancestors().nth(4).ok_or("Guest root unavailable")?;if drive.to_string_lossy().len()!=3{return Err("Guest root not verified".into())}
 g.disk()?;hyper::safe_dir(drive)?;
 let folder=drive.join("WSM-LAB");fs::create_dir(&folder).map_err(err)?;hyper::safe_dir(&folder)?;
 let exe=folder.join("Observer.exe");let src=std::env::current_exe().map_err(err)?;hyper::safe_file(&src)?;
 {let mut input=fs::File::open(&src).map_err(err)?;let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&exe).map_err(err)?;std::io::copy(&mut input,&mut out).map_err(err)?;}
 g.disk()?;hyper::safe_file(&hive)?;
 let key=format!("HKLM\\WSM_LAB_Rust_{}",hyper::unique());let log=p.folder.join("guest-lab-observer.txt");
 hyper::run("reg.exe",&["load".into(),key.clone(),hive.to_string_lossy().into_owned()],&log)?;
 let sub=format!("{key}\\Microsoft\\Windows\\CurrentVersion\\Run");
 let command=r#""%SystemDrive%\WSM-LAB\Observer.exe" --guest-lab-auto"#;
 let result=hyper::run("reg.exe",&["add".into(),sub,"/v".into(),format!("WSM_LAB_{}",p.tag),"/t".into(),"REG_EXPAND_SZ".into(),"/d".into(),command.into(),"/f".into()],&log);
 let unloaded=hyper::run("reg.exe",&["unload".into(),key.clone()],&log);
 if let Err(e)=unloaded{return Err(format!("Guest SOFTWARE hive not unloaded: {key}; {e}. Do not start VM."))}
 result?;drop(g);a.detach()?;hv.verify_lab(p)?;Ok(())
}
pub fn clean_components(hv:&Hv,p:&Profile,path:&Path)->R<()>{
 if !hyper::same(path,&hv.active_disk(p)?){return Err("Guest disk changed before servicing".into())}
 let a=Attached::open(path,false,false)?;let g=Guest::new(&a,p.capacity)?;let hive=g.installed_windows()?;let drive=hive.ancestors().nth(4).ok_or("Guest root unavailable")?;
 if drive.to_string_lossy().len()!=3{return Err("Guest root not verified".into())}g.disk()?;
 let scratch=p.folder.join("optimize-scratch");fs::create_dir_all(&scratch).map_err(err)?;hyper::safe_dir(&scratch)?;
 hyper::run("dism.exe",&["/English".into(),format!("/Image:{}",drive.display()),"/Cleanup-Image".into(),"/StartComponentCleanup".into(),format!("/ScratchDir:{}",scratch.display()),format!("/LogPath:{}",p.folder.join("optimize-dism.log").display())],&p.folder.join("compact.log"))?;
 drop(g);drop(a);Ok(())
}
