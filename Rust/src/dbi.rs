// Experimental file-content store, not a boot image or a VHD provider.
// Native Windows XPRESS-Huffman compression, SHA-256 exact file/block equality.
// Format WSMDBI02 is deliberately distinct from C# WSMDBI01 (Deflate).
use crate::{crypto::Sha,hyper::{self,GB,err},media,wmi::R};
use std::{collections::HashMap,ffi::c_void,fs::{self,File,OpenOptions},io::{self,Read,Write,Seek,SeekFrom,BufWriter},mem,os::windows::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf},ptr,sync::atomic::{AtomicBool,Ordering},time::Instant};
const BLOCK:usize=1024*1024;const LIMIT:u64=3*GB;const MAX_CHUNKS:usize=262144;
type H=isize;
#[link(name="kernel32")]extern "system"{fn LoadLibraryExW(path:*const u16,file:H,flags:u32)->H;fn GetProcAddress(h:H,name:*const u8)->usize;fn FreeLibrary(h:H)->i32;}
type Create=unsafe extern "system" fn(u32,*const c_void,*mut H)->i32;
type Close=unsafe extern "system" fn(H)->i32;
type Transform=unsafe extern "system" fn(H,*const c_void,usize,*mut c_void,usize,*mut usize)->i32;
struct Codec{lib:H,comp:H,decomp:H,compress:Transform,decompress:Transform,closec:Close,closed:Close}
impl Codec{
 fn new()->R<Self>{unsafe{
  let path:Vec<_>="cabinet.dll".encode_utf16().chain(Some(0)).collect();let lib=LoadLibraryExW(path.as_ptr(),0,0x800);if lib==0{return Err("Windows compression library unavailable".into())}
  let take=|name:&[u8]|GetProcAddress(lib,name.as_ptr());let syms=[take(b"CreateCompressor\0"),take(b"CreateDecompressor\0"),take(b"Compress\0"),take(b"Decompress\0"),take(b"CloseCompressor\0"),take(b"CloseDecompressor\0")];
  if syms.contains(&0){FreeLibrary(lib);return Err("Compression API unavailable".into())}
  let create:Create=mem::transmute(syms[0]);let created:Create=mem::transmute(syms[1]);let closec:Close=mem::transmute(syms[4]);let closed:Close=mem::transmute(syms[5]);let(mut comp,mut decomp)=(0,0);
  if create(4,ptr::null(),&mut comp)==0{FreeLibrary(lib);return Err("CreateCompressor failed".into())}
  if created(4,ptr::null(),&mut decomp)==0{closec(comp);FreeLibrary(lib);return Err("CreateDecompressor failed".into())}
  Ok(Self{lib,comp,decomp,compress:mem::transmute(syms[2]),decompress:mem::transmute(syms[3]),closec,closed})
 }}
 fn pack(&self,src:&[u8],dst:&mut [u8])->R<usize>{let mut n=0;let ok=unsafe{(self.compress)(self.comp,src.as_ptr().cast(),src.len(),dst.as_mut_ptr().cast(),dst.len(),&mut n)};if ok!=0&&n>0&&n<=dst.len(){Ok(n)}else if io::Error::last_os_error().raw_os_error()==Some(122){Ok(src.len())}else{Err("Compression failed".into())}}
 fn unpack(&self,src:&[u8],dst:&mut [u8])->R<()>{let mut n=0;if unsafe{(self.decompress)(self.decomp,src.as_ptr().cast(),src.len(),dst.as_mut_ptr().cast(),dst.len(),&mut n)}==0||n!=dst.len(){Err("Invalid compressed block".into())}else{Ok(())}}
}
impl Drop for Codec{fn drop(&mut self){unsafe{(self.closec)(self.comp);(self.closed)(self.decomp);FreeLibrary(self.lib);}}}
fn open(p:&Path)->R<File>{if fs::symlink_metadata(p).map_err(err)?.file_attributes()&0x400!=0{return Err("Reparse point".into())}OpenOptions::new().read(true).share_mode(1).open(p).map_err(err)}
fn eligible_host(relative:&str)->bool{let s=relative.replace('\\',"/").to_ascii_lowercase();["windows/system32/","windows/syswow64/","windows/winsxs/"].iter().any(|p|s.starts_with(p))&&Path::new(&s).extension().and_then(|e|e.to_str()).map(|e|matches!(e,"dll"|"exe"|"sys"|"mui"|"cat"|"manifest"|"ocx"|"cpl"|"drv"|"ttf"|"otf")).unwrap_or(false)}
fn host_path(host:&Path,relative:&str)->Option<PathBuf>{
 if !eligible_host(relative){return None}let mut p=host.to_path_buf();for n in relative.split(['\\','/']){if n.is_empty()||matches!(n,"."|"..")||n.contains([':', '*','?','"','<','>','|']){return None}p.push(n);let m=fs::symlink_metadata(&p).ok()?;if m.file_attributes()&0x400!=0{return None}}Some(p)
}
fn shared(file:&mut File,len:u64,host:&Path,rel:&str,sha:&Sha,buf:&mut[u8])->R<Option<[u8;32]>>{
 let result=(||->R<Option<[u8;32]>>{let p=match host_path(host,rel){Some(p)=>p,None=>return Ok(None)};let mut h=match open(&p){Ok(h)=>h,Err(_)=>return Ok(None)};if h.metadata().map_err(err)?.len()!=len{return Ok(None)}
 let a=sha.reader(file,buf)?;let b=sha.reader(&mut h,buf)?;Ok(if a==b{Some(a)}else{None})})();file.seek(SeekFrom::Start(0)).map_err(err)?;result
}
#[derive(Default)]struct Stats{files:u64,skipped:u64,logical:u64,shared:u64,matches:u64,duplicate:u64,packed:u64,saved:bool}
#[derive(Clone,Copy)]struct Chunk{offset:u64,stored:u32,size:u32,compressed:bool}
struct Sink{idx:Option<BufWriter<File>>,data:Option<BufWriter<File>>,total:u64,offset:u64,cap:u64,writing:bool}
impl Sink{
 fn put(&mut self,which:bool,b:&[u8])->R<()> {self.total=self.total.checked_add(b.len() as u64).ok_or("DBI size overflow")?;if self.total>self.cap{self.writing=false}if which{self.offset+=b.len() as u64;}if self.writing{let f=if which{&mut self.data}else{&mut self.idx};if let Some(f)=f{f.write_all(b).map_err(err)?;}}Ok(())}
 fn i(&mut self,b:&[u8])->R<()>{self.put(false,b)}
 fn d(&mut self,b:&[u8])->R<()>{self.put(true,b)}
 fn flush(&mut self)->R<()>{for f in [&mut self.idx,&mut self.data].into_iter().flatten(){f.flush().map_err(err)?;}Ok(())}
}
fn cancelled(c:&AtomicBool)->R<()>{if c.load(Ordering::Relaxed){Err("Cancelled".into())}else{Ok(())}}
fn scan(root:&Path,host:&Path,out:&Path,write:bool,cap:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<Stats>{
 let index=out.join("base.dbi");let payload=out.join("chunks.dat");if index.exists()||payload.exists(){return Err("DBI output already exists".into())}
 let codec=Codec::new()?;let sha=Sha::new()?;let mut own_index=false;let mut own_payload=false;
 let result=(||->R<Stats>{
 let idx=if write{let f=OpenOptions::new().write(true).create_new(true).open(&index).map_err(err)?;own_index=true;Some(BufWriter::with_capacity(65536,f))}else{None};
 let data=if write{let f=OpenOptions::new().write(true).create_new(true).open(&payload).map_err(err)?;own_payload=true;Some(BufWriter::with_capacity(65536,f))}else{None};
 let mut sink=Sink{idx,data,total:0,offset:0,cap,writing:write};sink.i(b"WSMDBI02")?;sink.i(&(BLOCK as u32).to_le_bytes())?;
 let mut r=Stats::default();let mut chunks=HashMap::<[u8;32],Chunk>::new();let mut buf=vec![0;BLOCK];let mut packed=vec![0;BLOCK+65536];let mut todo=vec![root.to_path_buf()];let mut last=Instant::now();
 while let Some(dir)=todo.pop(){cancelled(cancel)?;let iter=match fs::read_dir(&dir){Ok(x)=>x,Err(_)=>{r.skipped+=1;continue}};
 for e in iter{cancelled(cancel)?;let p=match e{Ok(e)=>e.path(),Err(_)=>{r.skipped+=1;continue}};let m=match fs::symlink_metadata(&p){Ok(m)=>m,Err(_)=>{r.skipped+=1;continue}};if m.file_attributes()&0x400!=0{r.skipped+=1;continue}if m.is_dir(){todo.push(p);continue}if !m.is_file(){r.skipped+=1;continue}
 let rel=match p.strip_prefix(root).ok().and_then(|p|p.to_str()){Some(x) if x.len()<=32768=>x, _=>{r.skipped+=1;continue}};
 let mut f=match open(&p){Ok(f)=>f,Err(_)=>{r.skipped+=1;continue}};let len=f.metadata().map_err(err)?.len();
 let same=shared(&mut f,len,host,rel,&sha,&mut buf)?;
 sink.i(&[1])?;sink.i(&(rel.len() as u32).to_le_bytes())?;sink.i(rel.as_bytes())?;sink.i(&len.to_le_bytes())?;sink.i(&[same.is_some() as u8])?;
 if let Some(digest)=same{sink.i(&digest)?;r.shared+=len;r.matches+=1;}else{let mut left=len;while left>0{cancelled(cancel)?;let n=(left as usize).min(BLOCK);f.read_exact(&mut buf[..n]).map_err(err)?;left-=n as u64;let digest=sha.bytes(&buf[..n])?;
 let c=if let Some(c)=chunks.get(&digest){if c.size!=n as u32{return Err("Unexpected hash collision".into())}r.duplicate+=n as u64;*c}else{if chunks.len()>=MAX_CHUNKS{return Err("DBI chunk metadata limit reached".into())}let n2=codec.pack(&buf[..n],&mut packed)?;let compressed=n2<n;let c=Chunk{offset:sink.offset,stored:if compressed{n2 as u32}else{n as u32},size:n as u32,compressed};sink.d(if compressed{&packed[..n2]}else{&buf[..n]})?;chunks.insert(digest,c);c};
 sink.i(&c.offset.to_le_bytes())?;sink.i(&c.stored.to_le_bytes())?;sink.i(&c.size.to_le_bytes())?;sink.i(&[c.compressed as u8])?;sink.i(&digest)?;
 }if f.read(&mut buf[..1]).map_err(err)?!=0{return Err("Source changed during scan".into())}}
 r.files+=1;r.logical=r.logical.checked_add(len).ok_or("Logical size overflow")?;
 if last.elapsed().as_millis()>=800{report(format!("Dynamic Base: {} files • {:.2} GiB packed • {} skips",r.files,sink.total as f64/GB as f64,r.skipped));last=Instant::now();}
 }}
 if r.files==0{return Err("No accessible regular files".into())}sink.i(&[0])?;sink.flush()?;r.packed=sink.total;r.saved=write&&sink.writing;Ok(r)
 })();
 if !result.as_ref().map(|r|r.saved).unwrap_or(false){if own_index{let _=fs::remove_file(&index);}if own_payload{let _=fs::remove_file(&payload);}}
 result
}
// Only used for self-tests of newly generated packages, not an untrusted DBI mount.
fn read_exact<const N:usize>(f:&mut File)->R<[u8;N]>{let mut b=[0;N];f.read_exact(&mut b).map_err(err)?;Ok(b)}
fn resolve(dir:&Path,host:&Path,want:&str)->R<Vec<u8>>{
 let mut i=File::open(dir.join("base.dbi")).map_err(err)?;let mut d=File::open(dir.join("chunks.dat")).map_err(err)?;let dl=d.metadata().map_err(err)?.len();
 if &read_exact::<8>(&mut i)?!=b"WSMDBI02"||u32::from_le_bytes(read_exact(&mut i)?)!=BLOCK as u32{return Err("Unknown DBI format".into())}
 let sha=Sha::new()?;let codec=Codec::new()?;let mut out=Vec::new();
 loop{let tag=read_exact::<1>(&mut i)?[0];if tag==0{break}if tag!=1{return Err("Bad record".into())}
 let n=u32::from_le_bytes(read_exact(&mut i)?) as usize;if n==0||n>32768{return Err("Bad path".into())}let mut p=vec![0;n];i.read_exact(&mut p).map_err(err)?;let p=String::from_utf8(p).map_err(err)?;let len=u64::from_le_bytes(read_exact(&mut i)?);let found=p.eq_ignore_ascii_case(want);if found&&len>16*1024*1024{return Err("Self-test resolution limit".into())}
 let shared=read_exact::<1>(&mut i)?[0];if shared==1{let digest=read_exact::<32>(&mut i)?;if found{let path=host_path(host,&p).ok_or("Host reference unavailable")?;let mut f=open(&path)?;if f.metadata().map_err(err)?.len()!=len{return Err("Stale host reference".into())}f.read_to_end(&mut out).map_err(err)?;if sha.bytes(&out)?!=digest{return Err("Stale host reference".into())}return Ok(out)}}else if shared==0{let mut left=len;while left>0{let offset=u64::from_le_bytes(read_exact(&mut i)?);let stored=u32::from_le_bytes(read_exact(&mut i)?) as usize;let size=u32::from_le_bytes(read_exact(&mut i)?)as usize;let compressed=read_exact::<1>(&mut i)?[0];let digest=read_exact::<32>(&mut i)?;
 if size==0||size>BLOCK||size as u64>left||stored==0||stored>BLOCK||offset.checked_add(stored as u64).filter(|x|*x<=dl).is_none()||compressed>1||(compressed==0&&stored!=size){return Err("Bad block".into())}left-=size as u64;if found{let mut b=vec![0;stored];d.seek(SeekFrom::Start(offset)).map_err(err)?;d.read_exact(&mut b).map_err(err)?;let bytes=if compressed==1{let mut raw=vec![0;size];codec.unpack(&b,&mut raw)?;raw}else{b};if sha.bytes(&bytes)?!=digest{return Err("Bad block hash".into())}out.extend(bytes);}}if found{return Ok(out)}}else{return Err("Bad record flag".into())}}
 Err("File not present".into())
}
pub fn from_media(mode:&str,source:&Path,build:bool,report:&dyn Fn(String),select:&dyn Fn(Vec<media::Choice>)->R<u32>,cancel:&AtomicBool)->R<String>{
 hyper::safe_file(source)?;let base=hyper::root()?.parent().ok_or("Data directory")?.join("DynamicBase");fs::create_dir_all(&base).map_err(err)?;hyper::safe_dir(&base)?;hyper::free(&base,if build{5*GB}else{2*GB})?;
 let folder=base.join(format!("WSM-DBI-{}",hyper::unique()));fs::create_dir(&folder).map_err(err)?;let mount=folder.join("mount");let scratch=folder.join("scratch");fs::create_dir(&mount).map_err(err)?;fs::create_dir(&scratch).map_err(err)?;let log=folder.join("dism-command.txt");
 let result=(||->R<String>{let iso=if source.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("iso")).unwrap_or(false){Some(media::Attached::open(source,true,true)?)}else{None};
 let wim=if let Some(a)=&iso{a.iso_root()?.join("sources").join("install.wim")}else{source.to_path_buf()};if !wim.extension().and_then(|s|s.to_str()).map(|x|x.eq_ignore_ascii_case("wim")).unwrap_or(false)||!wim.is_file(){return Err("Dynamic Base requires install.wim, not ESD".into())}
 let choice=media::choose(media::choices(mode,&wim,&scratch,&log)?,select)?;cancelled(cancel)?;report("Mounting WIM read-only…".into());
 let common=vec!["/English".into(),format!("/ScratchDir:{}",scratch.display()),format!("/LogPath:{}",folder.join("dism.log").display())];
 let mut args=common.clone();args.extend(["/Mount-Image".into(),format!("/ImageFile:{}",wim.display()),format!("/Index:{}",choice.index),format!("/MountDir:{}",mount.display()),"/ReadOnly".into(),"/CheckIntegrity".into()]);hyper::run("dism.exe",&args,&log)?;
 let scanned=(||->R<Stats>{let win=PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot missing")?);let host=win.parent().ok_or("Host root missing")?;scan(&mount,host,&folder,build,LIMIT,report,cancel)})();
 report("Unmounting WIM (discard)…".into());let mut args=common;args.extend(["/Unmount-Image".into(),format!("/MountDir:{}",mount.display()),"/Discard".into()]);let unmounted=hyper::run("dism.exe",&args,&log);drop(iso);unmounted?;let r=scanned?;
 let msg=format!("{}\nFiles: {} • skipped: {}\nLogical: {:.2} GiB\nHost matches: {:.2} GiB ({} files)\nDuplicate chunks: {:.2} GiB\nPacked metadata + data: {:.2} GiB\n3 GiB target: {}\nSaved: {}\nNOT a bootable VM. Skipped objects, WIM, logs and future writes are not included.\n{}",choice.name,r.files,r.skipped,r.logical as f64/GB as f64,r.shared as f64/GB as f64,r.matches,r.duplicate as f64/GB as f64,r.packed as f64/GB as f64,if r.packed<=LIMIT{"within"}else{"exceeded"},r.saved,folder.display());fs::write(folder.join("report.txt"),&msg).map_err(err)?;Ok(msg)})();result.map_err(|e|format!("{e}\n{}",folder.display()))
}
pub fn self_test()->R<()>{
 let root=std::env::temp_dir().join(format!("WSM-DBI-test-{}",hyper::unique()));fs::create_dir(&root).map_err(err)?;
 let result=(||->R<()>{let guest=root.join("guest");let host=root.join("host");let out=root.join("out");let rel=Path::new("Windows/System32/test.dll");for p in [&guest,&host]{fs::create_dir_all(p.join("Windows/System32")).map_err(err)?;fs::write(p.join(rel),b"matching binary").map_err(err)?;}fs::create_dir(&out).map_err(err)?;
 let b=vec![42u8;BLOCK+77];fs::write(guest.join("one.bin"),&b).map_err(err)?;fs::write(guest.join("two.bin"),&b).map_err(err)?;
 let c=AtomicBool::new(false);let r=scan(&guest,&host,&out,true,LIMIT,&|_|{},&c)?;
 if !r.saved||r.matches!=1||r.duplicate!=b.len()as u64||r.packed!=fs::metadata(out.join("base.dbi")).map_err(err)?.len()+fs::metadata(out.join("chunks.dat")).map_err(err)?.len(){return Err("DBI statistics mismatch".into())}
 if resolve(&out,&host,"one.bin")?!=b||resolve(&out,&host,"Windows\\System32\\test.dll")?!=b"matching binary"{return Err("DBI resolution mismatch".into())}
 fs::write(host.join(rel),b"changed binary!").map_err(err)?;if resolve(&out,&host,"Windows\\System32\\test.dll").is_ok(){return Err("Stale host accepted".into())}
 fs::write(host.join(rel),b"matching binary").map_err(err)?;fs::remove_file(out.join("base.dbi")).map_err(err)?;fs::remove_file(out.join("chunks.dat")).map_err(err)?;
 let small=scan(&guest,&host,&out,true,64,&|_|{},&c)?;if small.saved||small.packed!=r.packed||out.join("base.dbi").exists()||out.join("chunks.dat").exists(){return Err("DBI cap test failed".into())}Ok(())
 })();let _=fs::remove_dir_all(root);result
}
