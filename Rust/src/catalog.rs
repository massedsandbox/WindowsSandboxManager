// User-owned image catalog: only small local metadata, no embedded Windows.
// Persist stable URLs and publisher hashes per edition, never credentials.
use crate::{crypto,download,hyper::{self,err,GB},wmi::R};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},os::windows::fs::{MetadataExt,OpenOptionsExt},sync::atomic::{AtomicBool,Ordering},time::Instant};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Entry{pub url:String,pub hash:String}
const MAX: u64=8192;
fn allowed(mode:&str)->bool{matches!(mode,"win10"|"win11"|"win11-21h2")}
fn folder()->R<PathBuf>{Ok(hyper::root()?.parent().ok_or("Missing catalog parent")?.join("ImageCatalog"))}
fn validate(url:&str,hash:&str)->R<Entry>{
 if url.len()>4096||url.contains('?')||url.chars().any(|c|c.is_control()){return Err("Saved catalog URLs must be stable HTTPS URLs without query credentials. Use Tools for a temporary signed URL.".into())}
 download::validate_custom(url,hash)?;
 Ok(Entry{url:url.to_owned(),hash:hash.to_ascii_lowercase()})
}
fn filename(mode:&str)->R<PathBuf>{if !allowed(mode){return Err("Invalid catalog edition".into())}Ok(folder()?.join(format!("{mode}.txt")))}
fn decode(mode:&str,data:&str)->R<Entry>{
 let lines:Vec<_>=data.lines().collect();
 if !allowed(mode)||lines.len()!=4||lines[0]!="WSM-IMAGE-CATALOG-1"||lines[1]!=mode{return Err("Invalid catalog entry or wrong edition".into())}
 validate(lines[2],lines[3])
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
pub fn save(mode:&str,url:&str,hash:&str)->R<Entry>{
 let entry=validate(url,hash)?;let dst=filename(mode)?;let dir=folder()?;
 fs::create_dir_all(&dir).map_err(err)?;hyper::safe_dir(&dir)?;
 match fs::symlink_metadata(&dst){Ok(_)=>{if hyper::safe_file(&dst)?.len()>MAX{return Err("Existing catalog entry is invalid".into())}},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(err(e))}
 let tmp=dir.join(format!("entry-{}.tmp",hyper::unique()));let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(err)?;
 let result=(||{writeln!(f,"WSM-IMAGE-CATALOG-1\n{mode}\n{}\n{}",entry.url,entry.hash).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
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
 decode("win10",&data).map(|x|x.hash)==Ok(hash.to_ascii_lowercase())&&decode("win11",&data).is_err()&&validate("http://example.com/x",&hash).is_err()&&validate("https://example.com/file?token=x",&hash).is_err()&&validate(url,"bad").is_err()&&filename("../win10").is_err()
}
