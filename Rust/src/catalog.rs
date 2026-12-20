// User-owned image catalog: only small local metadata, no embedded Windows.
// Persist stable URLs and publisher hashes per edition, never credentials.
use crate::{crypto,download,hyper::{self,err,GB},wmi::R};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},os::windows::fs::{MetadataExt,OpenOptionsExt},sync::atomic::{AtomicBool,Ordering},time::Instant};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Entry{pub url:String,pub hash:String,pub bytes:u64}
const MAX: u64=8192;
fn allowed(mode:&str)->bool{matches!(mode,"win10"|"win11"|"win11-21h2")}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct PublicEntry{pub entry:Entry,pub bytes:u64}
pub const PAGES:&str="https://massedsandbox.github.io/WindowsSandboxManager/catalog";
const FALLBACK:&str="https://raw.githubusercontent.com/massedsandbox/WindowsSandboxManager/main/docs/catalog";
// Strict, versioned text manifest; no general-purpose JSON parser or dependencies.
// The selected edition, x64, Gen 2, byte count and publisher digest are mandatory.
pub fn public_decode(mode:&str,data:&str)->R<Option<PublicEntry>>{
 if data.len()>MAX as usize||!allowed(mode){return Err("Invalid public catalog size or edition".into())}
 let fields:Vec<_>=data.lines().collect();
 if fields.len()<5||fields[0]!="WSM-PUBLIC-CATALOG-1"||fields[1]!=mode||fields[2]!="x64"||fields[3]!="2"{return Err("Public catalog schema, edition or architecture mismatch".into())}
 match fields[4]{
  "unavailable" if fields.len()==5=>Ok(None),
  "ready" if fields.len()==8=>{
   let bytes=fields[5].parse::<u64>().map_err(err)?;
   if !(1024*1024..=128*GB).contains(&bytes){return Err("Public image outside allowed size".into())}
   let entry=validate(fields[6],fields[7])?;
   Ok(Some(PublicEntry{entry,bytes}))
  },_=>Err("Invalid public catalog status or fields".into())
 }
}
pub fn public_fetch(mode:&str,report:&dyn Fn(String),cancel:&AtomicBool)->R<(Option<PublicEntry>,String)>{
 if !allowed(mode){return Err("Invalid catalog edition".into())}
 report("Checking WSM GitHub Pages catalog…".into());
 match download::catalog_text(&format!("{PAGES}/{mode}.txt"),cancel){
  Ok(data)=>Ok((public_decode(mode,&data)?,"GitHub Pages".into())),
  Err(first)=>{
   if cancel.load(Ordering::Relaxed){return Err("Catalog check cancelled".into())}
   report(format!("Pages unavailable ({first}); checking the same manifest in GitHub…"));
   let data=download::catalog_text(&format!("{FALLBACK}/{mode}.txt"),cancel).map_err(|e|format!("GitHub Pages: {first}; repository fallback: {e}. Check your network or use a local trusted source."))?;
   Ok((public_decode(mode,&data)?,"GitHub repository fallback".into()))
  }
 }
}
fn folder()->R<PathBuf>{Ok(hyper::root()?.parent().ok_or("Missing catalog parent")?.join("ImageCatalog"))}
fn validate(url:&str,hash:&str)->R<Entry>{
 if url.len()>4096||url.contains('?')||url.chars().any(|c|c.is_control()){return Err("Saved catalog sources must be stable HTTPS or public MEGA file links, without query credentials.".into())}
 download::validate_custom(url,hash)?;
 Ok(Entry{url:url.to_owned(),hash:hash.to_ascii_lowercase(),bytes:0})
}
fn filename(mode:&str)->R<PathBuf>{if !allowed(mode){return Err("Invalid catalog edition".into())}Ok(folder()?.join(format!("{mode}.txt")))}
pub fn personal_bytes(s:&str)->R<u64>{if s.trim().is_empty(){return Ok(0)}let n=s.trim().parse::<u64>().map_err(|_|"Enter size in exact bytes (optional)")?;if n==0||(1024*1024..=128*GB).contains(&n){Ok(n)}else{Err("Image size outside supported range".into())}}
fn decode(mode:&str,data:&str)->R<Entry>{
 if data.len()>MAX as usize||!allowed(mode){return Err("Invalid personal catalog size or edition".into())}
 let lines:Vec<_>=data.lines().collect();
 if !matches!(lines.len(),4|5)||lines[1]!=mode{return Err("Invalid catalog entry or wrong edition".into())}
 let mut e=validate(lines[2],lines[3])?;
 match (lines[0],lines.len()){("WSM-IMAGE-CATALOG-1",4)=>{},("WSM-IMAGE-CATALOG-2",5)=>e.bytes=personal_bytes(lines[4])?,_=>return Err("Unsupported personal catalog schema".into())}Ok(e)
}
pub fn read_personal(mode:&str,path:&Path)->R<Entry>{
 if hyper::safe_file(path)?.len()>MAX{return Err("Personal source file too large".into())}
 decode(mode,&fs::read_to_string(path).map_err(err)?)
}
pub fn load(mode:&str)->R<Option<Entry>>{
 let p=filename(mode)?;
 match fs::symlink_metadata(&p){
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
  Err(e)=>Err(err(e)),
  Ok(_)=>{if hyper::safe_file(&p)?.len()>MAX{return Err("Catalog file too large".into())}let s=fs::read_to_string(&p).map_err(err)?;Ok(Some(decode(mode,&s)?))}
 }
}
#[link(name="kernel32")]extern "system"{fn MoveFileExW(old:*const u16,new:*const u16,flags:u32)->i32;}
fn wide(p:&Path)->Vec<u16>{use std::os::windows::ffi::OsStrExt;p.as_os_str().encode_wide().chain(Some(0)).collect()}
pub fn save(mode:&str,url:&str,hash:&str,bytes:u64)->R<Entry>{
 let mut entry=validate(url,hash)?;entry.bytes=personal_bytes(&bytes.to_string())?;let dst=filename(mode)?;let dir=folder()?;
 fs::create_dir_all(&dir).map_err(err)?;hyper::safe_dir(&dir)?;
 match fs::symlink_metadata(&dst){Ok(_)=>{if hyper::safe_file(&dst)?.len()>MAX{return Err("Existing catalog entry is invalid".into())}},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(err(e))}
 let tmp=dir.join(format!("entry-{}.tmp",hyper::unique()));let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;
 let result=(||{writeln!(f,"WSM-IMAGE-CATALOG-2\n{mode}\n{}\n{}\n{}",entry.url,entry.hash,entry.bytes).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
 if unsafe{MoveFileExW(wide(&tmp).as_ptr(),wide(&dst).as_ptr(),1|8)}==0{return Err(err(std::io::Error::last_os_error()))}Ok(())})();
 if result.is_err(){let _=fs::remove_file(&tmp);}result?;Ok(entry)
}
pub fn clear(mode:&str)->R<()>{let p=filename(mode)?;if load(mode)?.is_some(){hyper::safe_file(&p)?;fs::remove_file(p).map_err(err)?;}Ok(())}
// Copy one owned, powered-off base to a user-selected new file. Stream with
// at most 1 MiB, hash as bytes are written. No disk mount, no source mutation.
struct CopyReader<'a>{source:&'a mut fs::File,out:&'a mut fs::File}
impl Read for CopyReader<'_>{fn read(&mut self,b:&mut [u8])->std::io::Result<usize>{let n=self.source.read(b)?;self.out.write_all(&b[..n])?;Ok(n)}}
pub fn export(hv:&hyper::Hv,p:&hyper::Profile,dest:&Path,report:&dyn Fn(String),cancel:&AtomicBool)->R<String>{
 let source=hv.export_source(p)?;
 let dir=dest.parent().ok_or("Missing export folder")?;hyper::safe_dir(dir)?;
 if dest.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("vhdx"))!=Some(true){return Err("Choose a new .vhdx file".into())}
 if fs::symlink_metadata(dest).is_ok(){return Err("Export destination already exists; no overwrite".into())}
 let mut original=fs::OpenOptions::new().read(true).share_mode(1).open(&source).map_err(|e|format!("Cannot lock the offline base for read-only export: {e}"))?;
 let meta=original.metadata().map_err(err)?;if meta.len()==0{return Err("Empty VHDX".into())}
 hyper::free(dir,meta.len().checked_add(GB).ok_or("Size overflow")?)?;
 let tmp=dir.join(format!("wsm-export-{}.part",hyper::unique()));let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;
 let result=(||->R<String>{
  let mut buf=vec![0;1024*1024];let sha=crypto::Sha::new()?;let mut last=Instant::now();let mut seen=0;
  let hash=crypto::hex(&sha.reader_progress(&mut CopyReader{source:&mut original,out:&mut out},&mut buf,&mut |n|{
   if cancel.load(Ordering::Relaxed){return Err("Export cancelled".into())}
   seen=n;if last.elapsed().as_millis()>=500{report(format!("Export and SHA-256: {:.1}% • {:.2} GiB",100.0*n as f64/meta.len() as f64,n as f64/GB as f64));last=Instant::now();}Ok(())
  })?);
  if seen!=meta.len()||original.metadata().map_err(err)?.last_write_time()!=meta.last_write_time(){return Err("Base changed during export".into())}
  if cancel.load(Ordering::Relaxed){return Err("Export cancelled".into())}
  out.sync_all().map_err(err)?;drop(out);drop(original);
  if hv.export_source(p)?!=source{return Err("Base verification changed during export".into())}
  hyper::move_new(&tmp,dest)?;
  let side=dest.with_extension("vhdx.sha256");
  let note=match fs::OpenOptions::new().write(true).create_new(true).open(&side).and_then(|mut f|writeln!(f,"{hash}  {}",dest.file_name().unwrap_or_default().to_string_lossy())){Ok(())=>"SHA-256 sidecar saved.",Err(_)=>"SHA-256 sidecar was not created; copy the hash below."};
  Ok(format!("Private VHDX exported (no host mount):\n{}\nSHA-256: {hash}\n{note}\nOnly upload to storage where you have permission to distribute the image.",dest.display()))
 })();if result.is_err(){let _=fs::remove_file(&tmp);}result
}
pub fn self_test()->bool{
 let hash="A".repeat(64);let url="https://example.com/own.vhdx";let data=format!("WSM-IMAGE-CATALOG-1\nwin10\n{url}\n{hash}\n");
 let sample=format!("WSM-PUBLIC-CATALOG-1\nwin10\nx64\n2\nready\n2097152\n{url}\n{hash}\n");
 let missing="WSM-PUBLIC-CATALOG-1\nwin10\nx64\n2\nunavailable\n";
 let mega_url=format!("https://mega.nz/file/Abcdef_1#{}","A".repeat(43));
 let mega_sample=sample.replace(url,&mega_url);
 let mega_ok=public_decode("win10",&mega_sample).map(|x|x.map(|e|e.entry.url))==Ok(Some(mega_url.clone()))&&public_decode("win10",&mega_sample.replace("/file/","/folder/")).is_err()&&public_decode("win10",&mega_sample.replace("https://","http://")).is_err();
 let valid=mega_ok&&public_decode("win10",&sample).map(|e|e.map(|p|p.bytes))==Ok(Some(2097152))&&public_decode("win10",missing)==Ok(None)&&public_decode("win11",&sample).is_err()&&public_decode("win10",&sample.replace("2097152","0")).is_err()&&public_decode("win10",&sample.replace("x64","arm64")).is_err()&&public_decode("win10",&sample.replace("https://","http://")).is_err()&&public_decode("win10",&format!("{missing}unexpected")).is_err();
 let v2=format!("WSM-IMAGE-CATALOG-2\nwin10\n{mega_url}\n{hash}\n8388608000\n");
 if decode("win10",&v2).map(|e|e.bytes)!=Ok(8388608000)||decode("win11",&v2).is_ok()||decode("win10",&v2.replace("8388608000","9")).is_ok()||decode("win10",&v2.replace("8388608000","18446744073709551616")).is_ok()||decode("win10",&data).map(|e|e.bytes)!=Ok(0){return false}
 valid&&decode("win10",&data).map(|x|x.hash)==Ok(hash.to_ascii_lowercase())&&decode("win11",&data).is_err()&&validate("http://example.com/x",&hash).is_err()&&validate("https://example.com/file?token=x",&hash).is_err()&&validate(url,"bad").is_err()&&filename("../win10").is_err()
}
