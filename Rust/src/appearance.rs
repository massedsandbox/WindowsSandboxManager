// Guest-only appearance hook: stage only the selected picture and the native EXE.
use crate::{hyper,lab,wmi::R};
use std::{fs,io::Read,path::{Path,PathBuf},os::windows::ffi::OsStrExt,ptr};
#[link(name="user32")]extern "system"{fn SystemParametersInfoW(action:u32,param:u32,value:*const u16,flags:u32)->i32;}
#[link(name="kernel32")]extern "system"{fn SetVolumeLabelW(root:*const u16,label:*const u16)->i32;}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub fn label_ok(s:&str)->bool{!s.trim().is_empty()&&s.encode_utf16().count()<=32&&!s.chars().any(|c|c.is_control()||"\\/:*?\"<>|".contains(c))}
fn ext_ok(p:&Path)->bool{p.extension().and_then(|x|x.to_str()).map(|x|matches!(x.to_ascii_lowercase().as_str(),"bmp"|"jpg"|"jpeg"|"png")).unwrap_or(false)}
pub fn prepare(root:&Path,config:String,wall:Option<&Path>,label:&str)->R<PathBuf>{
 if !label.is_empty()&&!label_ok(label){return Err("Volume label must be 1–32 characters and contain no forbidden symbols".into())}
 let stage=root.join("RustAppearance");fs::create_dir_all(&stage).map_err(hyper::err)?;hyper::safe_dir(&stage)?;
 let session=stage.join(hyper::unique());fs::create_dir(&session).map_err(hyper::err)?;let payload=session.join("payload");fs::create_dir(&payload).map_err(hyper::err)?;
 fs::copy(std::env::current_exe().map_err(hyper::err)?,payload.join("Apply.exe")).map_err(hyper::err)?;
 let image=if let Some(path)=wall{let m=hyper::safe_file(path)?;if !ext_ok(path)||m.len()>25*1024*1024||m.len()==0{return Err("Select JPG/PNG/BMP under 25 MiB".into())}let ext=path.extension().unwrap().to_string_lossy().to_ascii_lowercase();let name=format!("wallpaper.{ext}");fs::copy(path,payload.join(&name)).map_err(hyper::err)?;name}else{String::new()};
 fs::write(payload.join("appearance.txt"),format!("WSM-APPEARANCE-1\n{image}\n{label}\n")).map_err(hyper::err)?;
 let xml=config.strip_suffix("</Configuration>").ok_or("Invalid WSB")?;let xml=format!("{xml}<MappedFolders><MappedFolder><HostFolder>{}</HostFolder><SandboxFolder>C:\\WSMAppearance</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder></MappedFolders><LogonCommand><Command>C:\\WSMAppearance\\Apply.exe --guest-appearance</Command></LogonCommand></Configuration>",lab::escape(payload.to_str().ok_or("Invalid path")?));
 let file=session.join("OriginalSandbox.wsb");fs::write(&file,xml).map_err(hyper::err)?;Ok(file)
}
fn guest_context()->bool{
 let exe=std::env::current_exe().ok();let user=std::env::var("USERNAME").unwrap_or_default();let root=std::env::var("SystemRoot").unwrap_or_default();
 user.eq_ignore_ascii_case("WDAGUtilityAccount")&&root.eq_ignore_ascii_case(r"C:\Windows")&&exe.as_ref().map(|p|hyper::same(p,Path::new(r"C:\WSMAppearance\Apply.exe"))).unwrap_or(false)
}
pub fn apply()->R<()>{
 if !guest_context(){return Err("Appearance changes are only allowed in Windows Sandbox guest context".into())}
 let base=Path::new(r"C:\WSMAppearance");let mut cfg=String::new();fs::File::open(base.join("appearance.txt")).map_err(hyper::err)?.take(4097).read_to_string(&mut cfg).map_err(hyper::err)?;
 let lines:Vec<_>=cfg.lines().collect();if cfg.len()>4096||lines.len()!=3||lines[0]!="WSM-APPEARANCE-1"{return Err("Invalid appearance configuration".into())}
 let image=lines[1];let label=lines[2];if !label.is_empty()&&!label_ok(label){return Err("Invalid volume label".into())}
 if !image.is_empty(){
  if !matches!(image,"wallpaper.bmp"|"wallpaper.png"|"wallpaper.jpg"|"wallpaper.jpeg"){return Err("Invalid wallpaper path".into())}
  let local=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA missing")?).join("WSMAppearance");fs::create_dir_all(&local).map_err(hyper::err)?;
  let p=local.join(image);fs::copy(base.join(image),&p).map_err(hyper::err)?;let w:Vec<u16>=p.as_os_str().encode_wide().chain(Some(0)).collect();
  if unsafe{SystemParametersInfoW(20,0,w.as_ptr(),3)}==0{return Err(format!("Wallpaper: {}",std::io::Error::last_os_error()))}
 }
 if !label.is_empty()&&unsafe{SetVolumeLabelW(wide("C:\\").as_ptr(),wide(label).as_ptr())}==0{return Err(format!("Volume label: {}",std::io::Error::last_os_error()))}Ok(())
}
pub fn self_test()->bool{label_ok("My Sandbox")&&!label_ok("C:\\")&&!label_ok("a:b")&&!label_ok(&"x".repeat(33))&&ext_ok(Path::new("photo.JPG"))&&!ext_ok(Path::new("test.exe"))}
