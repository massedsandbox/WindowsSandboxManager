// Windows Sandbox CLI bridge. Resolve the installed Microsoft package instead
// of searching PATH or executing a user-controlled alias. No host write shares.
use std::{ffi::OsString,fs,io,os::windows::{ffi::OsStringExt,process::CommandExt},path::{Path,PathBuf},process::{Command,Stdio},ptr,time::{Instant,Duration},thread};
const FAMILY:&str="MicrosoftWindows.WindowsSandbox_cw5n1h2txyewy";
#[link(name="kernel32")] extern "system"{
 fn GetPackagesByPackageFamily(family:*const u16,count:*mut u32,names:*mut *mut u16,length:*mut u32,buffer:*mut u16)->i32;
 fn GetPackagePathByFullName(name:*const u16,length:*mut u32,path:*mut u16)->i32;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub fn cli()->Option<PathBuf>{
 let p=crate::hyper::sys("wsb.exe").ok()?;
 if p.is_file(){return Some(p)}
 unsafe{
  let (mut n,mut len)=(0u32,0u32);let family=wide(FAMILY);
  if GetPackagesByPackageFamily(family.as_ptr(),&mut n,ptr::null_mut(),&mut len,ptr::null_mut())!=122||n==0||n>32||len>32768{return None}
  let mut names=vec![ptr::null_mut();n as usize];let mut buf=vec![0u16;len as usize];
  if GetPackagesByPackageFamily(family.as_ptr(),&mut n,names.as_mut_ptr(),&mut len,buf.as_mut_ptr())!=0{return None}
  for name in names.into_iter().take(n as usize){
   if name.is_null(){continue}
   let mut size=0u32;if GetPackagePathByFullName(name,&mut size,ptr::null_mut())!=122||size==0||size>32768{continue}
   let mut path=vec![0u16;size as usize];if GetPackagePathByFullName(name,&mut size,path.as_mut_ptr())!=0{continue}
   let base=PathBuf::from(OsString::from_wide(&path[..path.iter().position(|x|*x==0).unwrap_or(path.len())]));
   let candidate=base.join("wsb.exe");
   if candidate.is_file(){return Some(candidate)}
  }
 }
 None
}
fn call(exe:&Path,args:&[&str],seconds:u64)->Result<String,String>{
 let mut cmd=Command::new(exe);
 if let Some(d)=exe.parent(){cmd.current_dir(d);}
 let mut child=cmd.args(args).creation_flags(0x08000000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e|e.to_string())?;
 let start=Instant::now();
 loop{match child.try_wait(){
  Ok(Some(_))=>break,Ok(None) if start.elapsed()<Duration::from_secs(seconds)=>thread::sleep(Duration::from_millis(100)),
  Ok(None)=>{let _=child.kill();let _=child.wait();return Err("Sandbox CLI timeout. Restore the guest window and try again.".into())},
  Err(e)=>{let _=child.kill();let _=child.wait();return Err(e.to_string())}
 }}
 let out=child.wait_with_output().map_err(|e|e.to_string())?;
 let s=String::from_utf8_lossy(&out.stdout).into_owned();
 if !out.status.success(){return Err(format!("Sandbox CLI: {:?}: {}",out.status.code(),String::from_utf8_lossy(&out.stderr).chars().take(400).collect::<String>()))}
 Ok(s)
}
fn guid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_hexdigit()})}
fn running_id(output:&str)->Result<String,String>{
 let mut ids=Vec::new();
 for line in output.lines(){
  let lower=line.to_lowercase();
  if !["running","запущен","выполняется","працює","запущено"].iter().any(|s|lower.contains(*s)){continue}
  for word in line.split(|c:char|!c.is_ascii_hexdigit()&&c!='-'){
   if guid(word)&&!ids.iter().any(|s:&String|s.eq_ignore_ascii_case(word)){ids.push(word.to_string());}
  }
 }
 match ids.len(){1=>Ok(ids.remove(0)),0=>Err("No supported running Sandbox session found by wsb list. Wait for the guest desktop or use Start Sandbox LAB.".into()),_=>Err("Multiple Sandbox sessions found. Close unrelated sessions yourself or use the intended session manually.".into())}
}
pub fn attach(share:&Path,guest_folder:&str)->Result<(),String>{
 let exe=cli().ok_or("Windows Sandbox CLI unavailable. Start a new Sandbox LAB; if already in LAB, open C:\\WSMObserver\\StartObserver.cmd inside the guest.")?;
 let id=running_id(&call(&exe,&["list"],12)?)?;
 let host=share.to_str().ok_or("Invalid observer path")?;
 // --allow-write is deliberately NEVER passed. Only the dedicated helper
 // directory is shared; no user folders, no outputs and no host telemetry.
 call(&exe,&["share","--id",&id,"--host-path",host,"--sandbox-path",guest_folder],12)?;
 let boot=format!("{guest_folder}\\Bootstrap.exe");
 call(&exe,&["exec","--id",&id,"--command",&boot,"--run-as","ExistingLogin"],20).map_err(|e|format!("{e}\nInside the guest open {guest_folder}\\StartObserver.cmd manually."))?;
 Ok(())
}
pub fn is_bootstrap(path:&Path)->bool{
 if !path.file_name().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("Bootstrap.exe")).unwrap_or(false){return false}
 let Some(parent)=path.parent() else{return false};
 let Some(name)=parent.file_name().and_then(|s|s.to_str()) else{return false};
 let Some(tail)=name.strip_prefix("WSMObserverAttach") else{return false};
 !tail.is_empty()&&tail.len()<=40&&tail.bytes().all(|b|b.is_ascii_digit())&&parent.parent().map(|p|p==Path::new(r"C:\")).unwrap_or(false)
}
pub fn bootstrap()->io::Result<()>{
 if !std::env::var("USERNAME").map(|s|s.eq_ignore_ascii_case("WDAGUtilityAccount")).unwrap_or(false){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"Sandbox account required"))}
 let exe=std::env::current_exe()?;
 if !is_bootstrap(&exe){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"Sandbox observer staging required"))}
 let local=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"LOCALAPPDATA"))?).join("WSM-LAB");
 fs::create_dir_all(&local)?;
 let target=local.join("Observer.exe");
 if !target.exists(){fs::copy(&exe,&target)?;}
 Command::new(&target).arg("--guest-lab").spawn()?;
 Ok(())
}
pub fn self_test()->bool{
 let a="12345678-1234-1234-1234-1234567890AB";let b="22345678-1234-1234-1234-1234567890AB";
 running_id(&format!("{a} Running\n{b} Stopped")).ok().as_deref()==Some(a)&&running_id(&format!("{a} Running\n{b} Running")).is_err()&&running_id(&format!("{a} Stopped")).is_err()&&is_bootstrap(Path::new(r"C:\WSMObserverAttach123\Bootstrap.exe"))&&!is_bootstrap(Path::new(r"C:\Users\Bootstrap.exe"))
}
