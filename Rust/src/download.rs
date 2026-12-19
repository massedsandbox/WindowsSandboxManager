// HTTPS-only Microsoft download, with explicit redirect validation and bounded size.
use crate::{hyper::{self,GB,err},wmi::R};
use std::{fs,io::Write,path::{Path,PathBuf},ptr,time::Instant};
type H=isize;
#[link(name="winhttp")]extern "system"{
 fn WinHttpOpen(agent:*const u16,access:u32,proxy:*const u16,bypass:*const u16,flags:u32)->H;
 fn WinHttpConnect(session:H,server:*const u16,port:u16,reserved:u32)->H;
 fn WinHttpOpenRequest(connect:H,verb:*const u16,object:*const u16,version:*const u16,referer:*const u16,types:*const *const u16,flags:u32)->H;
 fn WinHttpSetTimeouts(session:H,resolve:i32,connect:i32,send:i32,receive:i32)->i32;
 fn WinHttpSetOption(h:H,opt:u32,buf:*const core::ffi::c_void,len:u32)->i32;
 fn WinHttpSendRequest(req:H,headers:*const u16,len:u32,optional:*const core::ffi::c_void,optlen:u32,total:u32,context:usize)->i32;
 fn WinHttpReceiveResponse(req:H,reserved:*const core::ffi::c_void)->i32;
 fn WinHttpQueryHeaders(req:H,info:u32,name:*const u16,buf:*mut core::ffi::c_void,len:*mut u32,index:*mut u32)->i32;
 fn WinHttpReadData(req:H,buf:*mut core::ffi::c_void,len:u32,read:*mut u32)->i32;
 fn WinHttpCloseHandle(h:H)->i32;
}
struct Handle(H);
impl Handle{fn new(h:H)->R<Self>{if h==0{Err(err(std::io::Error::last_os_error()))}else{Ok(Self(h))}}}
impl Drop for Handle{fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0);}}}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn ok(n:i32)->R<()> {if n==0{Err(err(std::io::Error::last_os_error()))}else{Ok(())}}
fn url(u:&str)->R<(&str,&str)>{let rest=u.strip_prefix("https://").ok_or("Only HTTPS Microsoft URLs allowed")?;let (host,path)=rest.split_once('/').ok_or("URL needs absolute path")?;let low=host.to_ascii_lowercase();if !(low=="microsoft.com"||low.ends_with(".microsoft.com"))||!host.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'.'||b==b'-')||path.chars().any(|c|c.is_control()||c=='\\'||c=='#'){return Err("Non-Microsoft or invalid redirect rejected".into())}Ok((host,&rest[host.len()..]))}
fn source(mode:&str)->R<(&'static str,u64,&'static str)>{match mode{
 "win10"=>Ok(("https://software-download.microsoft.com/download/sg/17763.107.101029-1455.rs5_release_svc_refresh_CLIENT_LTSC_EVAL_x64FRE_en-us.iso",4056193024,"668fe1af70c2f7416328aee3a0bb066b12dc6bbd2576f40f812b95741e18bc3a")),
 "win11-21h2"=>Ok(("https://software-download.microsoft.com/download/sg/22000.194.210913-1444.co_release_svc_refresh_CLIENTENTERPRISEEVAL_OEMRET_x64FRE_en-us.iso",5004828672,"e8b1d2a1a85a09b4bf6154084a8be8e3c814894a15a7bcf3e8e63fcfa9a528cb")),
 "win11"=>Ok(("https://go.microsoft.com/fwlink/?LinkId=2382600&clcid=0x409&country=us&culture=en-us",0,"")),_=>Err("Invalid edition".into())}}
unsafe fn header(req:H,kind:u32)->R<String>{let mut p=[0u16;8192];let mut bytes=(p.len()*2)as u32;ok(WinHttpQueryHeaders(req,kind,ptr::null(),p.as_mut_ptr().cast(),&mut bytes,ptr::null_mut()))?;Ok(String::from_utf16_lossy(&p[..p.iter().position(|&x|x==0).unwrap_or(p.len())]))}
pub fn get(mode:&str,folder:&Path,report:&dyn Fn(String))->R<PathBuf>{let (start,expected,hash)=source(mode)?;let mut u=start.to_owned();let part=folder.join("image.iso.part");let dest=folder.join("image.iso");let result=(||unsafe{
 let s=Handle::new(WinHttpOpen(wide("WSM-Rust/3.0").as_ptr(),4,ptr::null(),ptr::null(),0))?;ok(WinHttpSetTimeouts(s.0,60000,60000,60000,60000))?;
 for _ in 0..8{let (host,path)=url(&u)?;let c=Handle::new(WinHttpConnect(s.0,wide(host).as_ptr(),443,0))?;let r=Handle::new(WinHttpOpenRequest(c.0,wide("GET").as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
 let no_redirect:u32=2;ok(WinHttpSetOption(r.0,63,(&no_redirect as *const u32).cast(),4))?;
 ok(WinHttpSendRequest(r.0,ptr::null(),0,ptr::null(),0,0,0))?;ok(WinHttpReceiveResponse(r.0,ptr::null()))?;
 let status=header(r.0,19)?.parse::<u32>().map_err(err)?;if (300..400).contains(&status){let location=header(r.0,33)?;let next=if location.starts_with('/')&&!location.starts_with("//"){format!("https://{host}{location}")}else{location};url(&next)?;u=next;continue;}
 if status!=200{return Err(format!("Microsoft HTTP {status}; historical link may have expired"))}
 let n=header(r.0,5)?.parse::<u64>().map_err(err)?;let content=header(r.0,1).unwrap_or_default().to_ascii_lowercase();if n<2*GB||n>15*GB||content.contains("text/")||content.contains("html")||content.contains("json")||(expected>0&&n!=expected){return Err("Server did not return expected ISO image".into())}
 hyper::free(folder,n+if mode=="win10"{20*GB}else{30*GB})?;
 let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&part).map_err(err)?;let mut buf=vec![0u8;1024*1024];let start=Instant::now();let mut last=Instant::now();let mut received=0u64;
 loop{let mut read=0;ok(WinHttpReadData(r.0,buf.as_mut_ptr().cast(),buf.len() as u32,&mut read))?;if read==0{break;}received+=read as u64;if received>n{return Err("ISO exceeded declared size".into())}out.write_all(&buf[..read as usize]).map_err(err)?;if last.elapsed().as_millis()>=500{report(format!("ISO {:.1}% • {:.1} MiB/s • {:.2}/{:.2} GiB",100.0*received as f64/n as f64,received as f64/1048576.0/start.elapsed().as_secs_f64().max(0.01),received as f64/GB as f64,n as f64/GB as f64));last=Instant::now();}}
 if received!=n{return Err("Download incomplete".into())}out.sync_all().map_err(err)?;drop(out);
 let sha=hyper::run("certutil.exe",&["-hashfile".into(),part.to_string_lossy().into_owned(),"SHA256".into()],&folder.join("download.log"))?;let digest=sha.lines().map(|l|l.chars().filter(|c|!c.is_whitespace()).collect::<String>()).find(|l|l.len()==64&&l.bytes().all(|x|x.is_ascii_hexdigit())).ok_or("Could not verify SHA-256")?.to_ascii_lowercase();
 if !hash.is_empty()&&digest!=hash{return Err("Historical reference SHA-256 mismatch".into())}fs::write(folder.join("source.txt"),format!("Source: {u}\nBytes: {n}\nSHA-256: {digest}\n")).map_err(err)?;if dest.exists(){return Err("ISO already exists".into())}fs::rename(&part,&dest).map_err(err)?;return Ok(dest)
 }Err("Too many redirects".into())
 })();if result.is_err()&&part.is_file(){let _=fs::remove_file(part);}result}
pub fn self_test()->bool{url("https://software-download.microsoft.com/download/file.iso").is_ok()&&url("https://microsoft.com.evil.example/a").is_err()&&url("https://microsoft.com@evil.example/a").is_err()&&url("http://microsoft.com/a").is_err()}
