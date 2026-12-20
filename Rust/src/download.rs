// HTTPS-only Microsoft download, with explicit redirect validation and bounded size.
use crate::{hyper::{self,GB,err},wmi::R};
use std::{fs,io::{Read,Seek,SeekFrom,Write},path::{Path,PathBuf},ptr,time::Instant,sync::atomic::{AtomicBool,Ordering}};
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
fn parse_url(u:&str,microsoft:bool)->R<(&str,&str)>{
 let rest=u.strip_prefix("https://").ok_or("Only HTTPS URLs allowed")?;let (host,path)=rest.split_once('/').ok_or("URL needs absolute path")?;let low=host.to_ascii_lowercase();
 if host.len()>253||!host.contains('.')||host.starts_with('.')||host.ends_with('.')||host.split('.').any(|part|part.is_empty()||part.starts_with('-')||part.ends_with('-')||part.len()>63)||!host.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'.'||b==b'-')||!host.bytes().any(|b|b.is_ascii_alphabetic())||path.chars().any(|c|c.is_control()||c=='\\'||c=='#'||c==' '){return Err("Invalid HTTPS URL (DNS names only, no user info or custom port)".into())}
 if microsoft&&!(low=="microsoft.com"||low.ends_with(".microsoft.com")){return Err("Non-Microsoft redirect rejected".into())}Ok((host,&rest[host.len()..]))
}
pub fn valid_hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
pub fn validate_custom(u:&str,h:&str)->R<()>{if crate::mega::is_url(u){crate::mega::parse(u)?;}else{parse_url(u,false)?;}if !valid_hash(h){return Err("A 64-character SHA-256 from a trusted publisher is required".into())}Ok(())}
fn stopped(c:&AtomicBool)->R<()>{if c.load(Ordering::Relaxed){Err("Download cancelled".into())}else{Ok(())}}
fn source(mode:&str)->R<(&'static str,u64,&'static str)>{match mode{
 "win10"=>Ok(("https://software-download.microsoft.com/download/sg/17763.107.101029-1455.rs5_release_svc_refresh_CLIENT_LTSC_EVAL_x64FRE_en-us.iso",4056193024,"668fe1af70c2f7416328aee3a0bb066b12dc6bbd2576f40f812b95741e18bc3a")),
 "win11-21h2"=>Ok(("https://software-download.microsoft.com/download/sg/22000.194.210913-1444.co_release_svc_refresh_CLIENTENTERPRISEEVAL_OEMRET_x64FRE_en-us.iso",5004828672,"e8b1d2a1a85a09b4bf6154084a8be8e3c814894a15a7bcf3e8e63fcfa9a528cb")),
 "win11"=>Ok(("https://go.microsoft.com/fwlink/?LinkId=2382600&clcid=0x409&country=us&culture=en-us",0,"bc3f24086ebadc94489066b5ad78089e2cf5c3491e90e790bb81a2b199c10e38")),_=>Err("Invalid edition".into())}}
// Read-only pin check on an immutable, user-selected ISO. Keep this file
// handle alive throughout installation to deny writes/deletion by other processes.
pub fn lock_builder_iso(mode:&str,path:&Path,report:&dyn Fn(String),cancel:&AtomicBool)->R<fs::File>{
 use std::os::windows::fs::OpenOptionsExt;
 let (_,expected,hash)=source(mode)?;let size=hyper::safe_file(path)?.len();
 if !valid_hash(hash)||!(2*GB..=15*GB).contains(&size)||(expected!=0&&size!=expected){return Err("Automatic builder requires the pinned English x64 Microsoft Evaluation ISO for this profile. Other ISO files require normal installation.".into())}
 let mut file=fs::OpenOptions::new().read(true).share_mode(1).open(path).map_err(err)?;
 let mut buf=vec![0;1024*1024];let mut last=Instant::now();
 let actual=crate::crypto::hex(&crate::crypto::Sha::new()?.reader_progress(&mut file,&mut buf,&mut |n|{
  stopped(cancel)?;if last.elapsed().as_millis()>=500{report(format!("Verifying trusted Microsoft ISO: {:.1}%",100.0*n as f64/size as f64));last=Instant::now()}Ok(())
 })?);
 if actual!=hash||file.metadata().map_err(err)?.len()!=size{return Err("ISO SHA-256 mismatch; no VM created".into())}Ok(file)
}
pub fn official_iso_link(mode:&str)->R<&'static str>{source(mode).map(|(url,_,_)|url)}
unsafe fn header(req:H,kind:u32)->R<String>{let mut p=[0u16;8192];let mut bytes=(p.len()*2)as u32;ok(WinHttpQueryHeaders(req,kind,ptr::null(),p.as_mut_ptr().cast(),&mut bytes,ptr::null_mut()))?;Ok(String::from_utf16_lossy(&p[..p.iter().position(|&x|x==0).unwrap_or(p.len())]))}
// Fixed catalog endpoints only. Bounded in memory, no redirects, no files, no credentials.
pub fn catalog_text(url:&str,cancel:&AtomicBool)->R<String>{
 const LIMIT:usize=8192;
 let (host,path)=parse_url(url,false)?;
 if !matches!(host,"massedsandbox.github.io"|"raw.githubusercontent.com"){return Err("Invalid catalog host".into())}
 stopped(cancel)?;
 unsafe{
  let s=Handle::new(WinHttpOpen(wide("WSM-Catalog/1").as_ptr(),4,ptr::null(),ptr::null(),0))?;
  ok(WinHttpSetTimeouts(s.0,5000,5000,5000,5000))?;
  let c=Handle::new(WinHttpConnect(s.0,wide(host).as_ptr(),443,0))?;
  let r=Handle::new(WinHttpOpenRequest(c.0,wide("GET").as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
  let never:u32=0;ok(WinHttpSetOption(r.0,63,(&never as *const u32).cast(),4))?;
  ok(WinHttpSendRequest(r.0,ptr::null(),0,ptr::null(),0,0,0))?;
  ok(WinHttpReceiveResponse(r.0,ptr::null()))?;
  let status=header(r.0,19)?.parse::<u32>().map_err(err)?;
  if status!=200{return Err(format!("Catalog HTTP {status}"))}
  if let Ok(n)=header(r.0,5){if n.parse::<usize>().map_err(err)?>LIMIT{return Err("Catalog response too large".into())}}
  let content=header(r.0,1).unwrap_or_default().to_ascii_lowercase();
  if !content.starts_with("text/plain"){return Err("Catalog must be text/plain".into())}
  let mut result=Vec::with_capacity(512);let mut buf=[0u8;1024];let deadline=std::time::Duration::from_secs(15);let began=Instant::now();
  loop{stopped(cancel)?;if began.elapsed()>deadline{return Err("Catalog response deadline exceeded".into())}let mut n=0;ok(WinHttpReadData(r.0,buf.as_mut_ptr().cast(),buf.len()as u32,&mut n))?;
   if n==0{break}if result.len()+n as usize>LIMIT{return Err("Catalog response too large".into())}
   result.extend_from_slice(&buf[..n as usize]);
  }
  String::from_utf8(result).map_err(err)
 }
}
pub fn get(mode:&str,folder:&Path,reserve:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{let (start,expected,hash)=source(mode)?;get_inner(start,expected,hash,"iso",true,mode,folder,reserve,0,report,cancel)}
// Reuse an ISO only when its pinned SHA-256 matches (and exact byte count
// for historical media). A source log is a candidate filter, not authority.
pub fn reuse_pinned(mode:&str,base:&Path,reserve:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<Option<PathBuf>>{
 let (_,expected,hash)=source(mode)?;
 if !valid_hash(hash){return Ok(None)}
 hyper::safe_dir(base)?;
 let mut checked=0;let mut buf=Vec::new();
 for e in fs::read_dir(base).map_err(err)?.take(256){
  stopped(cancel)?;
  let Ok(e)=e else{continue};let path=e.path().join("image.iso");
  let Ok(meta)=hyper::safe_file(&path)else{continue};let size=meta.len();
  if !(2*GB..=15*GB).contains(&size)||(expected!=0&&size!=expected){continue}
  if expected==0{
   let log=e.path().join("source.txt");if hyper::safe_file(&log).map(|m|m.len()>4096)!=Ok(false){continue}
   if !fs::read_to_string(&log).map(|s|s.lines().any(|l|l==format!("SHA-256: {hash}"))).unwrap_or(false){continue}
  }
  if checked>=4{break}checked+=1;
  hyper::free(base,reserve)?;
  report("Checking previously downloaded Microsoft ISO; no duplicate download…".into());
  if buf.is_empty(){buf.resize(1024*1024,0);}
  let sha=crate::crypto::Sha::new()?;let mut f=fs::File::open(&path).map_err(err)?;
  let mut last=Instant::now();
  let digest=crate::crypto::hex(&sha.reader_progress(&mut f,&mut buf,&mut |bytes|{
   stopped(cancel)?;if last.elapsed().as_millis()>=500{report(format!("Cached ISO SHA-256 {:.1}%",100.0*bytes as f64/size as f64));last=Instant::now();}Ok(())
  })?);
  if digest!=hash{continue}
  f.seek(SeekFrom::Start(0)).map_err(err)?;let mut head=vec![0;32*2048];f.read_exact(&mut head).map_err(err)?;
  if iso_magic(&head){stopped(cancel)?;return Ok(Some(path))}
 }
 Ok(None)
}
// Previously downloaded catalog files are reused only after a complete
// SHA-256 recheck; the source log is a cheap candidate filter, not authority.
pub fn reuse_vhdx(base:&Path,hash:&str,expected:u64,ram:u64,budget:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<Option<PathBuf>>{
 if !valid_hash(hash){return Err("Invalid VHDX digest".into())}
 let hash=hash.to_ascii_lowercase();hyper::safe_dir(base)?;
 let mut candidates=0;let mut buf=Vec::new();
 for entry in fs::read_dir(base).map_err(err)?.take(256).flatten(){
  stopped(cancel)?;let dir=entry.path();let log=dir.join("source.txt");let path=dir.join("image.vhdx");
  if hyper::safe_file(&log).map(|m|m.len()<=8192)!=Ok(true){continue}
  let Ok(s)=fs::read_to_string(&log)else{continue};
  if !s.lines().any(|l|l==format!("SHA-256: {hash}")){continue}
  let Ok(m)=hyper::safe_file(&path)else{continue};
  if m.len()<1024*1024||m.len()>128*GB||(expected>0&&m.len()!=expected){continue}
  if candidates>=4{break}candidates+=1;
  let keep=ram.checked_mul(1048576).and_then(|x|x.checked_add(2*GB)).ok_or("Size overflow")?;
  hyper::free(base,keep)?;hyper::budget(hyper::size(&path)?.checked_add(keep).ok_or("Size overflow")?,budget)?;
  let mut f=fs::File::open(&path).map_err(err)?;let mut magic=[0;8];f.read_exact(&mut magic).map_err(err)?;if !vhdx_magic(&magic){continue}f.seek(SeekFrom::Start(0)).map_err(err)?;
  if buf.is_empty(){buf.resize(1024*1024,0);}
  report("Rechecking previously downloaded VHDX; no duplicate download…".into());let mut seen=0;let mut last=Instant::now();
  let digest=crate::crypto::hex(&crate::crypto::Sha::new()?.reader_progress(&mut f,&mut buf,&mut |n|{stopped(cancel)?;seen=n;if last.elapsed().as_millis()>=500{report(format!("Cached VHDX SHA-256 {:.1}%",100.0*n as f64/m.len() as f64));last=Instant::now();}Ok(())})?);
  if seen==m.len()&&digest==hash{stopped(cancel)?;return Ok(Some(path))}
 }
 Ok(None)
}
pub fn custom(url:&str,hash:&str,ext:&str,mode:&str,folder:&Path,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{
 validate_custom(url,hash)?;if !matches!(ext,"vhdx"|"wim"|"esd"){return Err("Unknown file format".into())}
 if crate::mega::is_url(url){if ext!="vhdx"{return Err("MEGA public file links are supported only for VHDX".into())}return mega_get(url,0,hash,folder,GB,0,report,cancel)}
 get_inner(url,0,&hash.to_ascii_lowercase(),ext,false,mode,folder,0,0,report,cancel)
}
// Personal image download uses the same bounded streaming/hash path. The
// optional publisher byte count is applied before accepting or allocating data.
pub fn personal_vhdx(url:&str,hash:&str,expected:u64,mode:&str,folder:&Path,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{
 validate_custom(url,hash)?;
 if crate::mega::is_url(url){return mega_get(url,expected,hash,folder,GB,0,report,cancel)}
 get_inner(url,expected,&hash.to_ascii_lowercase(),"vhdx",false,mode,folder,GB,0,report,cancel)
}
// Direct-download path with a guest RAM/metadata reserve and a monitored host budget.
pub fn for_vm(url:&str,hash:&str,expected:u64,mode:&str,folder:&Path,ram:u64,budget:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{
 validate_custom(url,hash)?;let reserve=ram.checked_mul(1048576).and_then(|v|v.checked_add(2*GB)).ok_or("Size overflow")?;
 if crate::mega::is_url(url){return mega_get(url,expected,hash,folder,reserve,budget,report,cancel)}
 get_inner(url,expected,&hash.to_ascii_lowercase(),"vhdx",false,mode,folder,reserve,budget,report,cancel)
}
// HTTPS-only, public single-file MEGA API. No external process and no secrets
// in logs. Temporary storage URLs come only from MEGA and are never persisted.
fn mega_host(host:&str)->bool{
 let h=host.to_ascii_lowercase();
 h.ends_with(".userstorage.mega.co.nz")||h.ends_with(".userstorage.mega.nz")
}
fn mega_target(url:&str)->R<(&str,&str)>{
 let (host,path)=parse_url(url,false)?;
 if !mega_host(host)||!path.starts_with("/dl/")||path.contains('?')||!path.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'/'|b'-'|b'_')){return Err("MEGA returned a storage URL outside the supported HTTPS allowlist".into())}
 Ok((host,path))
}
unsafe fn mega_open(session:H,host:&str,path:&str,verb:&str)->R<(Handle,Handle)>{
 let c=Handle::new(WinHttpConnect(session,wide(host).as_ptr(),443,0))?;
 let r=Handle::new(WinHttpOpenRequest(c.0,wide(verb).as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
 let never:u32=0;ok(WinHttpSetOption(r.0,63,(&never as *const u32).cast(),4))?;
 Ok((c,r))
}
fn mega_http_error(status:u32)->String{
 if matches!(status,429|509){"MEGA transfer limit reached. Wait for quota reset; no bypass attempted.".into()}
 else{format!("MEGA HTTP {status}; transfer stopped")}
}
unsafe fn mega_info(session:H,id:&str,cancel:&AtomicBool)->R<(String,u64)>{
 stopped(cancel)?;
 // A public handle is sent to the official API; the link key stays local.
 let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(err)?.as_millis();
 let path=format!("/cs?id={nonce}");
 let (_c,r)=mega_open(session,"g.api.mega.co.nz",&path,"POST")?;
 let body=format!(r#"[{{"a":"g","g":1,"p":"{id}","ssl":2}}]"#);
 let headers=wide("Content-Type: application/json\r\n");
 ok(WinHttpSendRequest(r.0,headers.as_ptr(),(headers.len()-1)as u32,body.as_ptr().cast(),body.len() as u32,body.len() as u32,0))?;
 ok(WinHttpReceiveResponse(r.0,ptr::null()))?;
 let status=header(r.0,19)?.parse::<u32>().map_err(err)?;if status!=200{return Err(mega_http_error(status))}
 if let Ok(len)=header(r.0,5){if len.parse::<u64>().map_err(err)?>65536{return Err("MEGA API response too large".into())}}
 let mut data=Vec::with_capacity(1024);let mut buf=[0u8;4096];let started=Instant::now();
 loop{stopped(cancel)?;if started.elapsed().as_secs()>30{return Err("MEGA metadata timeout".into())}
  let mut read=0;ok(WinHttpReadData(r.0,buf.as_mut_ptr().cast(),buf.len()as u32,&mut read))?;
  if read==0{break}if data.len()+read as usize>65536{return Err("MEGA API response too large".into())}data.extend_from_slice(&buf[..read as usize]);
 }
 let (url,n)=crate::mega::response(&data)?;mega_target(&url)?;Ok((url,n))
}
fn mega_get(url:&str,expected:u64,hash:&str,folder:&Path,keep:u64,budget:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{
 use std::os::windows::fs::OpenOptionsExt;
 let link=crate::mega::parse(url)?;
 if !valid_hash(hash){return Err("MEGA requires a trusted publisher SHA-256".into())}
 let mut ctr=link.cipher()?;let part=folder.join("image.vhdx.part");let dest=folder.join("image.vhdx");let mut own=false;
 let result=(||unsafe{
  hyper::safe_dir(folder)?;stopped(cancel)?;
  let session=Handle::new(WinHttpOpen(wide("WSM-MEGA/1").as_ptr(),4,ptr::null(),ptr::null(),0))?;
  ok(WinHttpSetTimeouts(session.0,15000,15000,15000,15000))?;
  report("MEGA • Checking public file, size and available space…".into());
  let (mut temporary,n)=mega_info(session.0,link.id,cancel)?;
  if !(1024*1024..=128*GB).contains(&n)||(expected>0&&n!=expected){return Err("MEGA file size does not match the permitted image size".into())}
  let required=n.checked_add(keep).ok_or("MEGA file size overflow")?;
  hyper::budget(required,budget)?;hyper::free(folder,required)?;
  let mut out=fs::OpenOptions::new().write(true).create_new(true).share_mode(0).open(&part).map_err(err)?;own=true;
  let mut received=0u64;let mut buf=vec![0u8;1024*1024];let started=Instant::now();let mut last=Instant::now();
  // Two reconnects only for an interrupted data stream. Never retry a quota
  // error or invalid response. Resume at the exact byte offset inside this job;
  // complete SHA-256 checks the entire decrypted file before promotion.
  for attempt in 0..=2{
   stopped(cancel)?;
   if attempt>0{
    report(format!("MEGA • Reconnecting at {:.2} GiB…",received as f64/GB as f64));
    let (t,size)=mega_info(session.0,link.id,cancel)?;if size!=n{return Err("MEGA file changed during retry".into())}temporary=t;
   }
   let (host,path)=mega_target(&temporary)?;
   let object=if received==0{path.to_owned()}else{format!("{}/{}-{}",path.trim_end_matches('/'),received,n-1)};
   let (_c,r)=mega_open(session.0,host,&object,"GET")?;
   ok(WinHttpSendRequest(r.0,ptr::null(),0,ptr::null(),0,0,0))?;
   ok(WinHttpReceiveResponse(r.0,ptr::null()))?;
   let code=header(r.0,19)?.parse::<u32>().map_err(err)?;
   if code!=200{return Err(mega_http_error(code))}
   let len=header(r.0,5)?.parse::<u64>().map_err(err)?;
   let content=header(r.0,1).unwrap_or_default().to_ascii_lowercase();
   if len!=n-received||content.contains("text/")||content.contains("html")||content.contains("json"){return Err("MEGA transfer size or content type mismatch".into())}
   loop{stopped(cancel)?;let mut read=0;
    let ret=WinHttpReadData(r.0,buf.as_mut_ptr().cast(),buf.len()as u32,&mut read);
    if ret==0||read==0{break}if read as usize>buf.len()||read as u64>n-received{return Err("MEGA transfer exceeded declared size".into())}
    ctr.apply(received,&mut buf[..read as usize])?;out.write_all(&buf[..read as usize]).map_err(err)?;received+=read as u64;
    if last.elapsed().as_millis()>=500{
     hyper::free(folder,n.checked_sub(received).and_then(|v|v.checked_add(keep)).ok_or("MEGA reserve overflow")?)?;
     report(format!("MEGA {:.1}% • {:.1} MiB/s • {:.2}/{:.2} GiB",100.0*received as f64/n as f64,received as f64/1048576.0/started.elapsed().as_secs_f64().max(0.01),received as f64/GB as f64,n as f64/GB as f64));last=Instant::now();
    }
   }
   if received==n{break}
  }
  if received!=n{return Err("MEGA transfer interrupted; incomplete image rejected".into())}
  out.sync_all().map_err(err)?;drop(out);stopped(cancel)?;
  let mut f=fs::OpenOptions::new().read(true).share_mode(1).open(&part).map_err(err)?;
  let mut magic=[0;8];f.read_exact(&mut magic).map_err(err)?;if !vhdx_magic(&magic){return Err("Decrypted MEGA object is not a VHDX".into())}f.seek(SeekFrom::Start(0)).map_err(err)?;
  report("MEGA • Verifying decrypted VHDX SHA-256…".into());let mut seen=0;let mut last=Instant::now();
  let digest=crate::crypto::hex(&crate::crypto::Sha::new()?.reader_progress(&mut f,&mut buf,&mut |v|{stopped(cancel)?;seen=v;if last.elapsed().as_millis()>=500{report(format!("MEGA SHA-256 {:.1}%",100.0*v as f64/n as f64));last=Instant::now();}Ok(())})?);
  if seen!=n||!digest.eq_ignore_ascii_case(hash){return Err("MEGA decrypted VHDX SHA-256 or size mismatch; image rejected".into())}drop(f);stopped(cancel)?;hyper::free(folder,keep)?;
  // Reuse by verified digest; never record the public link key or URL token.
  let mut log=fs::OpenOptions::new().write(true).create_new(true).open(folder.join("source.txt")).map_err(err)?;
  log.write_all(format!("Source host: mega.nz\nBytes: {n}\nSHA-256: {digest}\nPinned digest checked: true\n").as_bytes()).map_err(err)?;drop(log);
  hyper::move_new(&part,&dest)?;Ok(dest)
 })();
 if result.is_err()&&own{let _=fs::remove_file(&part);}result
}
fn vhdx_magic(bytes:&[u8])->bool{bytes.starts_with(b"vhdxfile")}
// Recognize optical image descriptors without mounting or invoking a parser.
fn iso_magic(bytes:&[u8])->bool{
 bytes.chunks_exact(2048).skip(16).take(16).any(|s|
 matches!(&s[1..6],b"CD001"|b"BEA01"|b"NSR02"|b"NSR03"))
}
fn get_inner(start:&str,expected:u64,hash:&str,ext:&str,microsoft:bool,mode:&str,folder:&Path,reserve:u64,budget:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<PathBuf>{
 let mut u=start.to_owned();let original=parse_url(start,microsoft)?.0.to_ascii_lowercase();let part=folder.join(format!("image.{ext}.part"));let dest=folder.join(format!("image.{ext}"));let mut own_part=false;
 let result=(||unsafe{
 let s=Handle::new(WinHttpOpen(wide("WSM-Rust/3.3.0-rc.13").as_ptr(),4,ptr::null(),ptr::null(),0))?;ok(WinHttpSetTimeouts(s.0,15000,15000,15000,15000))?;
 for _ in 0..8{stopped(cancel)?;let (host,path)=parse_url(&u,microsoft)?;if !microsoft&&!host.eq_ignore_ascii_case(&original){return Err("Cross-host redirect rejected. Use the final HTTPS address from the trusted publisher.".into())}
 let c=Handle::new(WinHttpConnect(s.0,wide(host).as_ptr(),443,0))?;let r=Handle::new(WinHttpOpenRequest(c.0,wide("GET").as_ptr(),wide(path).as_ptr(),ptr::null(),ptr::null(),ptr::null(),0x00800000))?;
 // WINHTTP_OPTION_REDIRECT_POLICY_NEVER: manually validate every hop.
 let no_redirect:u32=0;ok(WinHttpSetOption(r.0,63,(&no_redirect as *const u32).cast(),4))?;
 ok(WinHttpSendRequest(r.0,ptr::null(),0,ptr::null(),0,0,0))?;ok(WinHttpReceiveResponse(r.0,ptr::null()))?;
 let status=header(r.0,19)?.parse::<u32>().map_err(err)?;if (300..400).contains(&status){let location=header(r.0,33)?;let next=if location.starts_with('/')&&!location.starts_with("//"){format!("https://{host}{location}")}else{location};parse_url(&next,microsoft)?;u=next;continue;}
 if status!=200{return Err(format!("HTTP {status}; link may have expired"))}
 let n=header(r.0,5)?.parse::<u64>().map_err(err)?;let content=header(r.0,1).unwrap_or_default().to_ascii_lowercase();let max=if ext=="vhdx"{128*GB}else{15*GB};let min=if microsoft{2*GB}else{1024*1024};if n<min||n>max||content.contains("text/")||content.contains("html")||content.contains("json")||(expected>0&&n!=expected){return Err("Server did not return an expected image with known bounded size".into())}
 if ext=="vhdx"&&reserve>0{hyper::budget(n.checked_add(reserve).ok_or("Image size overflow")?,budget)?;}
 let keep=if reserve>0{reserve}else if ext=="vhdx"{GB}else if mode=="win10"{20*GB}else{30*GB};
 hyper::free(folder,n.checked_add(keep).ok_or("Image size overflow")?)?;
 report(format!("Downloading {} • {:.2} GiB • host reserve {:.1} GiB",ext.to_ascii_uppercase(),n as f64/GB as f64,keep as f64/GB as f64));
 let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&part).map_err(err)?;own_part=true;let mut buf=vec![0u8;1024*1024];let start=Instant::now();let mut last=Instant::now();let mut received=0u64;
 loop{stopped(cancel)?;let mut read=0;ok(WinHttpReadData(r.0,buf.as_mut_ptr().cast(),buf.len() as u32,&mut read))?;if read==0{break;}received+=read as u64;if received>n{return Err("Download exceeded declared size".into())}out.write_all(&buf[..read as usize]).map_err(err)?;if last.elapsed().as_millis()>=500{hyper::free(folder,(n-received).checked_add(keep).ok_or("Image size overflow")?)?;report(format!("{} {:.1}% • {:.1} MiB/s • {:.2}/{:.2} GiB",ext.to_ascii_uppercase(),100.0*received as f64/n as f64,received as f64/1048576.0/start.elapsed().as_secs_f64().max(0.01),received as f64/GB as f64,n as f64/GB as f64));last=Instant::now();}}
 if received!=n{return Err("Download incomplete".into())}out.sync_all().map_err(err)?;drop(out);stopped(cancel)?;
 report("Verifying SHA-256…".into());let sha=crate::crypto::Sha::new()?;let mut f=fs::File::open(&part).map_err(err)?;
 if ext=="vhdx"{let mut magic=[0;8];f.read_exact(&mut magic).map_err(err)?;if !vhdx_magic(&magic){return Err("Downloaded file is not a VHDX (ZIP, VHD and HTML are not accepted)".into())}f.seek(SeekFrom::Start(0)).map_err(err)?;}
 let mut last=Instant::now();let digest=crate::crypto::hex(&sha.reader_progress(&mut f,&mut buf,&mut |bytes|{stopped(cancel)?;if last.elapsed().as_millis()>=500{report(format!("SHA-256 {:.1}% • {:.2}/{:.2} GiB",100.0*bytes as f64/n as f64,bytes as f64/GB as f64,n as f64/GB as f64));last=Instant::now();}Ok(())})?);drop(f);stopped(cancel)?;
 if !hash.is_empty()&&digest!=hash{return Err("SHA-256 mismatch; file rejected".into())}
 if ext=="iso"{let mut file=fs::File::open(&part).map_err(err)?;let mut head=vec![0;32*2048];file.read_exact(&mut head).map_err(err)?;if !iso_magic(&head){return Err("Downloaded file is not an ISO/UDF image".into())}}
 stopped(cancel)?;hyper::free(folder,keep)?;
 // Store only the host and digest, not a signed URL or query credentials.
 let mut log=fs::OpenOptions::new().write(true).create_new(true).open(folder.join("source.txt")).map_err(err)?;
 log.write_all(format!("Source host: {original}\nBytes: {n}\nSHA-256: {digest}\nPinned digest checked: {}\n",!hash.is_empty()).as_bytes()).map_err(err)?;drop(log);if dest.exists(){return Err("Output already exists".into())}fs::rename(&part,&dest).map_err(err)?;return Ok(dest)
 }Err("Too many redirects".into())
 })();if result.is_err()&&own_part{let _=fs::remove_file(part);}result
}
pub fn self_test()->bool{let mut optical=vec![0;32*2048];if iso_magic(&optical){return false}optical[16*2048+1..16*2048+6].copy_from_slice(b"CD001");if !iso_magic(&optical)||iso_magic(b"<!DOCTYPE html>"){return false}vhdx_magic(b"vhdxfile")&&!vhdx_magic(b"PK\x03\x04")&&!vhdx_magic(b"vhdx")&&parse_url("https://software-download.microsoft.com/download/file.iso",true).is_ok()&&parse_url("https://microsoft.com.evil.example/a",true).is_err()&&parse_url("https://microsoft.com@evil.example/a",false).is_err()&&parse_url("http://microsoft.com/a",false).is_err()&&validate_custom("https://example.com/image.vhdx",&"a".repeat(64)).is_ok()&&validate_custom("https://example.com/image.vhdx","bad").is_err()&&mega_target("https://test.userstorage.mega.co.nz/dl/test").is_ok()&&mega_target("https://test.userstorage.mega.co.nz.evil.example/dl/test").is_err()&&mega_target("http://test.userstorage.mega.co.nz/dl/test").is_err()}
