// Guest-only Windows Setup. The host never mounts the guest VHDX or setup ISO.
use crate::{hyper::{self,Hv,Profile,GB,err},wmi::R,crypto,compat_observer};
use std::{fs,io::{Read,Write},os::windows::fs::MetadataExt,path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering}};
const S:usize=2048;
fn both16(dst:&mut [u8],x:u16){dst[..2].copy_from_slice(&x.to_le_bytes());dst[2..4].copy_from_slice(&x.to_be_bytes());}
fn both32(dst:&mut [u8],x:u32){dst[..4].copy_from_slice(&x.to_le_bytes());dst[4..8].copy_from_slice(&x.to_be_bytes());}
fn dir_record(id:&[u8],block:u32,len:u32,dir:bool)->Vec<u8>{
 let n=33+id.len()+usize::from(id.len()%2==0);let mut b=vec![0;n];b[0]=n as u8;
 both32(&mut b[2..10],block);both32(&mut b[10..18],len);b[18..25].copy_from_slice(&[126,1,1,0,0,0,0]);b[25]=if dir{2}else{0};both16(&mut b[28..32],1);b[32]=id.len() as u8;b[33..33+id.len()].copy_from_slice(id);b
}
// Minimal non-bootable ISO-9660 level 2, one file at root. No OS mount or
// external ISO builder required. Windows CDFS is case-insensitive.
pub fn iso(name:&str,data:&[u8])->R<Vec<u8>>{iso_files(&[(name,data)])}
fn iso_files(files:&[(&str,&[u8])])->R<Vec<u8>>{
 if files.is_empty()||files.len()>8{return Err("Invalid helper ISO file count".into())}
 let mut blocks=21usize;let mut ids=std::collections::HashSet::new();
 for (name,data) in files{
  if data.is_empty()||data.len()>8*1024*1024||name.len()>28||!name.bytes().all(|x|x.is_ascii_uppercase()||x.is_ascii_digit()||x==b'.'||x==b'_')||!ids.insert(*name){return Err("Invalid helper ISO content".into())}
  blocks+=(data.len()+S-1)/S;
 }
 let mut iso=vec![0u8;blocks*S];let p=&mut iso[16*S..17*S];p[0]=1;p[1..6].copy_from_slice(b"CD001");p[6]=1;
 p[8..40].fill(b' ');p[40..72].fill(b' ');p[40..49].copy_from_slice(b"WSM_SETUP");
 both32(&mut p[80..88],blocks as u32);both16(&mut p[120..124],1);both16(&mut p[124..128],1);both16(&mut p[128..132],S as u16);both32(&mut p[132..140],10);
 p[140..144].copy_from_slice(&18u32.to_le_bytes());p[148..152].copy_from_slice(&19u32.to_be_bytes());
 p[156..190].copy_from_slice(&dir_record(&[0],20,S as u32,true));
 p[190..813].fill(b' ');for off in [813,830,847,864]{p[off..off+16].copy_from_slice(b"2026010100000000");p[off+16]=0;}p[881]=1;
 let term=&mut iso[17*S..18*S];term[0]=255;term[1..6].copy_from_slice(b"CD001");term[6]=1;
 for (block,big) in [(18,false),(19,true)]{let t=&mut iso[block*S..(block+1)*S];t[0]=1;let l=if big{20u32.to_be_bytes()}else{20u32.to_le_bytes()};t[2..6].copy_from_slice(&l);let par=if big{1u16.to_be_bytes()}else{1u16.to_le_bytes()};t[6..8].copy_from_slice(&par);}
 let mut root=Vec::new();root.extend(dir_record(&[0],20,S as u32,true));root.extend(dir_record(&[1],20,S as u32,true));
 let mut block=21;let mut sorted=files.to_vec();sorted.sort_by_key(|(name,_)|*name);
 for (name,data) in sorted{let id=format!("{name};1");root.extend(dir_record(id.as_bytes(),block as u32,data.len() as u32,false));iso[block*S..block*S+data.len()].copy_from_slice(data);block+=(data.len()+S-1)/S;}
 if root.len()>S{return Err("Helper ISO directory overflow".into())}iso[20*S..20*S+root.len()].copy_from_slice(&root);Ok(iso)
}
fn write_new(path:&Path,bytes:&[u8])->R<()>{
 hyper::safe_dir(path.parent().ok_or("Missing parent")?)?;let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(err)?;f.write_all(bytes).map_err(err)?;f.sync_all().map_err(err)?;Ok(())
}
fn digest(b:&[u8])->R<String>{Ok(crypto::hex(&crypto::Sha::new()?.bytes(b)?))}
pub fn answer(index:Option<u32>,english:bool)->String{
 let loc=if english{r#"<component name="Microsoft-Windows-International-Core-WinPE" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"><SetupUILanguage><UILanguage>en-US</UILanguage></SetupUILanguage><InputLocale>en-US</InputLocale><SystemLocale>en-US</SystemLocale><UILanguage>en-US</UILanguage><UserLocale>en-US</UserLocale></component>"#}else{""};
 let image=index.map(|i|format!(r#"<InstallFrom><MetaData wcm:action="add"><Key>/IMAGE/INDEX</Key><Value>{i}</Value></MetaData></InstallFrom>"#)).unwrap_or_default();
 // WillWipeDisk is deliberately FALSE. Only a new single blank VHDX is
 // presented to Setup. OOBE, activation, TPM and Secure Boot are untouched.
 format!(r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State">
<settings pass="windowsPE">{loc}
<component name="Microsoft-Windows-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">
<DiskConfiguration><Disk wcm:action="add"><DiskID>0</DiskID><WillWipeDisk>false</WillWipeDisk>
<CreatePartitions><CreatePartition wcm:action="add"><Order>1</Order><Type>EFI</Type><Size>300</Size></CreatePartition><CreatePartition wcm:action="add"><Order>2</Order><Type>MSR</Type><Size>16</Size></CreatePartition><CreatePartition wcm:action="add"><Order>3</Order><Type>Primary</Type><Extend>true</Extend></CreatePartition></CreatePartitions>
<ModifyPartitions><ModifyPartition wcm:action="add"><Order>1</Order><PartitionID>1</PartitionID><Format>FAT32</Format><Label>System</Label></ModifyPartition><ModifyPartition wcm:action="add"><Order>2</Order><PartitionID>3</PartitionID><Format>NTFS</Format><Label>Windows</Label><Letter>C</Letter></ModifyPartition></ModifyPartitions>
</Disk><WillShowUI>OnError</WillShowUI></DiskConfiguration>
<ImageInstall><OSImage>{image}<InstallTo><DiskID>0</DiskID><PartitionID>3</PartitionID></InstallTo><Compact>true</Compact><WillShowUI>OnError</WillShowUI></OSImage></ImageInstall>
<UserData><AcceptEula>true</AcceptEula></UserData>
</component></settings></unattend>"#)
}
// Only the pinned, clean LTSC Evaluation install is eligible. This helper
// executes exclusively inside that newly-created VM, from a read-only DVD.
const FINAL_ANSWER:&str=r#"<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend">
<settings pass="oobeSystem"><component name="Microsoft-Windows-International-Core" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"><InputLocale>en-US</InputLocale><SystemLocale>en-US</SystemLocale><UILanguage>en-US</UILanguage><UserLocale>en-US</UserLocale></component></settings></unattend>"#;
fn auto_answer()->String{
 answer(Some(1),true).replace("</unattend>",r#"
<settings pass="oobeSystem"><component name="Microsoft-Windows-Deployment" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"><Reseal><Mode>Audit</Mode></Reseal></component></settings>
<settings pass="auditUser"><component name="Microsoft-Windows-Deployment" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"><RunAsynchronous><RunAsynchronousCommand wcm:action="add"><Order>1</Order><Path>cmd.exe /d /c for %d in (D E F G H I J K L M N O P Q R S T U V W X Y Z) do @if exist %d:\WSMFINAL.CMD start "" %d:\WSMFINAL.CMD</Path></RunAsynchronousCommand></RunAsynchronous></component></settings></unattend>"#)
}
fn builder_spec(mode:&str)->R<(&'static str,&'static str,&'static str)>{
 match mode{
  "win10"=>Ok(("Windows 10 LTSC 2019","17763","EnterpriseSEval")),
  "win11-21h2"=>Ok(("Windows 11 21H2","22000","EnterpriseEval")),
  "win11"=>Ok(("Windows 11 26H2","26300","EnterpriseEval")),
  _=>Err("Unsupported builder profile".into())
 }
}
fn final_script(mode:&str,token:&str)->R<String>{
 let (_,build,edition)=builder_spec(mode)?;
 Ok(format!(r#"@echo off
setlocal
set "KVP=HKLM\SOFTWARE\Microsoft\Virtual Machine\Guest"
set "CV=HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
set "STATE=HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Setup\State"
reg add "%KVP%" /v WSMImageBuilder /t REG_SZ /d {token}:audit /f >nul || exit /b 1
rem Audit settings must finish before Sysprep runs.
ping -n 61 127.0.0.1 >nul
if /i not "%PROCESSOR_ARCHITECTURE%"=="AMD64" goto failed
reg query "%CV%" /v CurrentBuildNumber | findstr /r /c:"{build}$" >nul || goto failed
reg query "%CV%" /v EditionID | findstr /i /r /c:"{edition}$" >nul || goto failed
rem Do not export a disk bound to the temporary VM TPM; never alter BitLocker policy.
manage-bde.exe -status %SystemDrive% | findstr /i /c:"Fully Decrypted" >nul || goto encrypted
reg add "%KVP%" /v WSMImageBuilder /t REG_SZ /d {token}:sysprep /f >nul || goto failed
rem Re-trim only the guest system volume before offline pretrimmed compaction.
defrag.exe %SystemDrive% /L >nul 2>&1
start "" /wait "%WINDIR%\System32\Sysprep\Sysprep.exe" /generalize /oobe /quit /quiet /mode:vm /unattend:"%~dp0FINAL.XML"
if errorlevel 1 goto failed
reg query "%STATE%" /v ImageState | findstr /c:"IMAGE_STATE_GENERALIZE_RESEAL_TO_OOBE" >nul || goto failed
manage-bde.exe -status %SystemDrive% | findstr /i /c:"Fully Decrypted" >nul || goto encrypted
reg add "%KVP%" /v WSMImageBuilder /t REG_SZ /d {token}:ready /f >nul || goto failed
rem Leave time for the host to observe successful generalization, then cleanly shut down.
ping -n 61 127.0.0.1 >nul
reg delete "%KVP%" /v WSMImageBuilder /f >nul
shutdown.exe /s /t 0
exit /b 0
:encrypted
reg add "%KVP%" /v WSMImageBuilder /t REG_SZ /d {token}:encrypted /f >nul
exit /b 1
:failed
reg add "%KVP%" /v WSMImageBuilder /t REG_SZ /d {token}:failed /f >nul
exit /b 1
"#).replace("\n","\r\n"))
}
pub fn auto_pending(p:&Profile)->bool{match fs::symlink_metadata(p.folder.join("image-builder.txt")){Err(e) if e.kind()==std::io::ErrorKind::NotFound=>false,_=>true}}
fn token(p:&Profile)->R<Option<String>>{
 if !auto_pending(p){return Ok(None)}
 let path=p.folder.join("image-builder.txt");if hyper::safe_file(&path)?.len()>128{return Err("Invalid image builder marker".into())}
 let t=fs::read_to_string(path).map_err(err)?;
 if t.len()!=32||!t.bytes().all(|x|x.is_ascii_hexdigit()){return Err("Invalid image builder token".into())}Ok(Some(t))
}
fn auto_helper(mode:&str,token:&str)->R<Vec<u8>>{
 let xml=auto_answer();let cmd=final_script(mode,token)?;
 iso_files(&[("AUTOUNATTEND.XML",xml.as_bytes()),("WSMFINAL.CMD",cmd.as_bytes()),("FINAL.XML",FINAL_ANSWER.as_bytes())])
}
pub struct Setup{pub source:PathBuf,pub helper:PathBuf,pub auto:Option<String>}
fn manifest(p:&Profile)->PathBuf{p.folder.join("guest-setup.txt")}
pub fn pending(p:&Profile)->bool{manifest(p).exists()}
pub fn read(p:&Profile)->R<Setup>{
 let file=manifest(p);if hyper::safe_file(&file)?.len()>16384{return Err("Setup manifest too large".into())}
 let s=fs::read_to_string(file).map_err(err)?;let a=s.lines().collect::<Vec<_>>();
 if a.len()!=6||a[0]!="WSM-GUEST-SETUP-1"||a[1]!=p.id{return Err("Invalid setup manifest".into())}
 let source=PathBuf::from(a[2]);let m=hyper::safe_file(&source)?;
 if source.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("iso"))!=Some(true)||m.len().to_string()!=a[3]||m.last_write_time().to_string()!=a[4]{return Err("Installer ISO changed or missing".into())}
 let helper=p.folder.join("answer.iso");if hyper::safe_file(&helper)?.len()>128*1024{return Err("Unexpected helper ISO size".into())}
 if digest(&fs::read(&helper).map_err(err)?)?!=a[5]{return Err("Helper ISO changed".into())}
 let auto=token(p)?;if let Some(t)=&auto{if fs::read(&helper).map_err(err)?!=auto_helper(&p.mode,t)?{return Err("Automatic helper not verified".into())}}
 Ok(Setup{source,helper,auto})
}
fn cancelled(c:&AtomicBool)->R<()>{if c.load(Ordering::Relaxed){Err("Preparation cancelled. Existing files and any incomplete VM were preserved.".into())}else{Ok(())}}
// Conservative host-side deployment reserve. The installer itself is counted
// separately; all estimates are preflight thresholds, not a storage guarantee.
fn requirements(mode:&str,capacity:u64,fixed:bool,ram:u64)->R<(u64,u64)>{
 let guest=if fixed{capacity}else{match mode{"win10"=>16*GB,"win11"|"win11-21h2"=>24*GB,_=>return Err("Invalid Windows profile".into())}};
 let ram=ram.checked_mul(1048576).ok_or("RAM overflow")?;
 let budget=guest.checked_add(ram).and_then(|x|x.checked_add(2*GB)).ok_or("Storage reserve overflow")?;
 let free=budget.checked_add(2*GB).ok_or("Storage reserve overflow")?;
 Ok((free,budget))
}
pub fn preflight(mode:&str,folder:&Path,capacity:u64,budget:u64,fixed:bool,ram:u64)->R<u64>{
 let (free,estimated)=requirements(mode,capacity,fixed,ram)?;
 hyper::budget(estimated,budget)?;
 hyper::free(folder,free)?;
 Ok(free)
}
pub fn prepare(hv:&Hv,mode:&str,folder:PathBuf,source:&Path,capacity:u64,budget:u64,fixed:bool,ram:u64,cpu:u64,official:bool,automatic:Option<&str>,report:&dyn Fn(String),cancel:&AtomicBool)->R<Profile>{
 let meta=hyper::safe_file(source)?;if source.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("iso"))!=Some(true){return Err("Use a bootable Windows x64 ISO; WIM/ESD alone cannot boot Hyper-V".into())}
 let src=source.to_str().ok_or("Invalid ISO path")?;if src.contains(['\n','\r'])||meta.len()<64*1024*1024{return Err("Invalid installation ISO".into())}
 cancelled(cancel)?;
 preflight(mode,&folder,capacity,budget,fixed,ram)?;
 // Known historical official English ISO downloads select the first image.
 // Custom/unpinned media leaves edition selection in the guest Setup UI.
 let auto=official&&matches!(mode,"win10"|"win11-21h2"|"win11");
 let xml=answer(if auto{Some(1)}else{None},official);
 let helper=if let Some(t)=automatic{if fixed{return Err("Automatic image builder requires a dynamic VHDX".into())}auto_helper(mode,t)?}else{iso("AUTOUNATTEND.XML",xml.as_bytes())?};
 report("Creating blank VHDX (not mounting it on the host)…".into());
 hv.new_disk(&folder.join("system.vhdx"),capacity,None,fixed)?;
 if hv.capacity(&folder.join("system.vhdx"))?!=capacity{return Err("New VHDX capacity mismatch".into())}
 cancelled(cancel)?;
 let mut p=hv.create(mode,folder,None,capacity,budget,fixed,ram,cpu)?;
 p.maintenance=true;p.save()?; // fail closed until both DVDs verified
 if let Some(t)=automatic{write_new(&p.folder.join("image-builder.txt"),t.as_bytes())?;}
 write_new(&p.folder.join("answer.iso"),&helper)?;
 let data=format!("WSM-GUEST-SETUP-1\n{}\n{}\n{}\n{}\n{}\n",p.id,src,meta.len(),meta.last_write_time(),digest(&helper)?);
 write_new(&manifest(&p),data.as_bytes())?;
 let setup=read(&p)?;
 report("Attaching read-only installer DVDs in the owned Hyper-V VM…".into());
 hv.prepare_setup(&p,&setup)?;
 p.maintenance=false;p.save()?;
 cancelled(cancel)?;
 report("Booting Windows Setup inside Hyper-V…".into());
 if let Err(e)=hv.boot_setup(&p,&setup,report,cancel){if automatic.is_some(){let clean=hv.abort_image_builder(&p);return Err(format!("{e} | Cleanup: {clean:?}"))}return Err(e)}
 if cancel.load(Ordering::Relaxed){if automatic.is_some(){hv.abort_image_builder(&p)?;}else{hv.stop(&p,true)?;}return Err("Setup VM stopped at cancellation request; incomplete disk preserved".into())}
 Ok(p)
}
// Standalone one-shot builder: work on the destination volume and relocate
// only the detached, verified disk. No duplicate multi-GiB VHDX or host mount.
pub fn build_image(hv:&Hv,mode:&str,local_iso:Option<&Path>,dest:&Path,capacity:u64,budget:u64,ram:u64,cpu:u64,report:&dyn Fn(String),cancel:&AtomicBool)->R<String>{
 let dir=dest.parent().ok_or("Missing export folder")?;hyper::safe_dir(dir)?;
 if dest.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("vhdx"))!=Some(true){return Err("Choose a new VHDX filename".into())}
 let filename=dest.file_name().and_then(|s|s.to_str()).ok_or("Invalid output name")?;
 if filename.contains(['\r','\n',':']){return Err("Invalid output name".into())}
 let side=dest.with_extension("vhdx.sha256");
 for path in [dest,side.as_path()]{match fs::symlink_metadata(path){Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},_=>return Err("Output or SHA-256 file already exists or cannot be verified; no overwrite".into())}}
 let (os,_,_)=builder_spec(mode)?;
 if mode!="win10"&&(ram<4096||cpu<2||capacity<64*GB){return Err("Windows 11 requires 4096 MiB RAM, 2 vCPU, 64 GiB virtual disk, Secure Boot and vTPM".into())}
 hv.basic()?;let reserve=preflight(mode,dir,capacity,budget,false,ram)?;
 // Cache is on the destination volume, so no multi-GiB downloads to the
 // system drive unless the user selected it. Only newly created cache files
 // may be removed after a successful build.
 let mut created_cache=None;
 let source=if let Some(path)=local_iso{path.to_path_buf()}else{
  let cache=dir.join("WSM-ISO-Cache");
  match fs::create_dir(&cache){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(err(e))}
  hyper::safe_dir(&cache)?;
  if let Some(path)=crate::download::reuse_pinned(mode,&cache,reserve,report,cancel)?{path}
  else{
   let download_dir=cache.join(hyper::unique());fs::create_dir(&download_dir).map_err(err)?;
   report(format!("Downloading {os} from Microsoft (SHA-256 pinned)…"));
   match crate::download::get(mode,&download_dir,reserve,report,cancel){
    Ok(path)=>{created_cache=Some(download_dir);path},
    Err(e)=>{let _=fs::remove_dir(&download_dir);return Err(format!("{e} | No VM created. Download folder: {}",download_dir.display()))}
   }
  }
 };
 let iso_lock=crate::download::lock_builder_iso(mode,&source,report,cancel)?;
 preflight(mode,dir,capacity,budget,false,ram)?;
 let token=crypto::random_token()?;cancelled(cancel)?;
 let folder=dir.join(format!("WSM-ImageBuilder-{}",hyper::unique()));
 hyper::safe_dir(dir)?;fs::create_dir(&folder).map_err(err)?;
 let result=(||->R<String>{
  let mut p=prepare(hv,mode,folder.clone(),&source,capacity,budget,false,ram,cpu,true,Some(&token),report,cancel)?;
  hv.wait_image_builder(&mut p,report,cancel)?;
  cancelled(cancel)?;
  report("Windows generalized and powered off; KVP disabled. Compacting VHDX without host mount…".into());
  hv.compact(&mut p,false)?;
  cancelled(cancel)?;
  let disk=hv.detach_builder_disk(&mut p)?;
  export_builder(hv,&p,disk,dest,true,report,cancel)
 })();
 let cached_meta=iso_lock.metadata().ok();drop(iso_lock);
 match result{
  Ok(mut message)=>{
   if let Some(cache)=created_cache{
    // The temporary VM is off and both DVDs were removed before export.
    // Delete ONLY the file created by this operation, not a user-selected ISO
    // or a previously cached image. Keep source.txt as provenance if cleanup fails.
    if source==cache.join("image.iso")&&cached_meta.as_ref().map(|before|hyper::safe_file(&source).map(|after|after.len()==before.len()&&after.last_write_time()==before.last_write_time())==Ok(true)).unwrap_or(false){
     match fs::remove_file(&source){Ok(())=>{let log=cache.join("source.txt");if hyper::safe_file(&log).is_ok(){let _=fs::remove_file(log);}let _=fs::remove_dir(&cache);message.push_str("\nNew temporary ISO removed; disk space reclaimed.");},
      Err(e)=>message.push_str(&format!("\nISO retained: {e}"))}
    }
   }
   Ok(message)
  }
  Err(e)=>Err(format!("{e} | Builder files: {} | ISO preserved: {}",folder.display(),source.display()))
 }
}
// Move (not copy) the detached standalone VHDX on the same local volume.
// The recovered/manual mode is explicitly NOT an attestation of guest state.
fn export_builder(hv:&Hv,p:&Profile,disk:PathBuf,dest:&Path,verified:bool,report:&dyn Fn(String),cancel:&AtomicBool)->R<String>{
 use std::os::windows::fs::OpenOptionsExt;
 let filename=dest.file_name().and_then(|n|n.to_str()).ok_or("Invalid VHDX filename")?;
 let side=dest.with_extension("vhdx.sha256");
  report("Standalone disk detached. Calculating SHA-256…".into());
  let mut input=fs::OpenOptions::new().read(true).share_mode(1).open(&disk).map_err(err)?;
  let meta=input.metadata().map_err(err)?;let len=meta.len();if len==0{return Err("Empty VHDX".into())}let mut seen=0;let mut buffer=vec![0;1024*1024];let mut last=std::time::Instant::now();
  let hash=crypto::hex(&crypto::Sha::new()?.reader_progress(&mut input,&mut buffer,&mut |n|{
   cancelled(cancel)?;seen=n;if last.elapsed().as_millis()>=500{report(format!("Hashing: {:.1}%",100.0*n as f64/len as f64));last=std::time::Instant::now()}Ok(())
  })?);
  if seen!=len||input.metadata().map_err(err)?.last_write_time()!=meta.last_write_time(){return Err("Disk changed while hashing".into())}
  drop(input);cancelled(cancel)?;hv.standalone(&disk)?;
  hyper::move_new(&disk,dest)?;let moved=hyper::safe_file(dest)?;if moved.len()!=len||moved.last_write_time()!=meta.last_write_time(){return Err("Output metadata changed; reverify before use".into())}
  let cleanup=if verified{match hv.remove_empty_builder(p){Ok(())=>"Temporary empty VM removed.".to_owned(),Err(e)=>format!("Temporary VM left off for manual cleanup: {e}")}}else{"Recovered VM and builder files retained; disk detached. Do not start the empty VM.".to_owned()};
  let note=match write_new(&side,format!("{hash}  {filename}\n").as_bytes()){Ok(())=>"SHA-256 file saved.",Err(_)=>"SHA-256 file not saved; copy the hash below."};
  let status=if verified{"Generalized Windows Evaluation VHDX ready (first boot OOBE)."}else{"PRIVATE RECOVERY ONLY: guest edition, Sysprep/OOBE, decryption and bootability were not verified. Do not publish as a verified catalog image."};
  Ok(format!("{status}\n{}\nSize: {:.2} GiB\nSHA-256: {hash}\n{note}\n{cleanup}\nUpload only where licensed to distribute. No upload performed.",dest.display(),len as f64/GB as f64))
}
pub fn recover_image(hv:&Hv,mode:&str,profile:&Path,dest:&Path,report:&dyn Fn(String),cancel:&AtomicBool)->R<String>{
 let mut p=Profile::load_builder(mode,profile)?;
 let dir=dest.parent().ok_or("Missing output folder")?;hyper::safe_dir(dir)?;
 // Reject cross-volume output before detaching anything. No multi-GiB copy.
 if !p.folder.to_string_lossy()[..2].eq_ignore_ascii_case(&dir.to_string_lossy()[..2])||dir.ancestors().any(|a|hyper::same(a,&p.folder)){return Err("Choose a new VHDX outside the builder folder on the same drive".into())}
 let filename=dest.file_name().and_then(|n|n.to_str()).ok_or("Invalid output name")?;
 if filename.contains(['\r','\n',':'])||dest.extension().and_then(|n|n.to_str()).map(|n|n.eq_ignore_ascii_case("vhdx"))!=Some(true){return Err("Choose a new .vhdx file".into())}
 let side=dest.with_extension("vhdx.sha256");
 for path in [dest,side.as_path()]{match fs::symlink_metadata(path){Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},_=>return Err("Output or SHA-256 file already exists; no overwrite".into())}}
 cancelled(cancel)?;
 let verified=if hv.off(&p)?{false}else{
  hv.basic()?;
  report("Resuming existing running image builder; no new VM or ISO…".into());
  hv.resume_image_builder(&mut p,report,cancel)?;
  true
 };
 cancelled(cancel)?;
 let disk=if verified{
  report("Verified Sysprep and clean shutdown; compacting without host mount…".into());
  hv.compact(&mut p,false)?;
  cancelled(cancel)?;hv.detach_builder_disk(&mut p)?
 }else{
  report("Recovering stopped builder; guest preparation not attested. No boot or host mount…".into());
  hv.recover_builder_disk(&mut p)?
 };
 export_builder(hv,&p,disk,dest,verified,report,cancel)
}
pub fn observer_iso(p:&Profile)->R<PathBuf>{
 let path=p.folder.join("lab-observer.iso");let bytes=iso("OBSERVER.EXE",compat_observer::verified_bytes()?)?;
 if path.exists(){if hyper::safe_file(&path)?.len()!=bytes.len() as u64||fs::read(&path).map_err(err)?!=bytes{return Err("Existing LAB observer ISO changed".into())}}
 else{write_new(&path,&bytes)?;}Ok(path)
}
pub fn check_observer(p:&Profile)->R<PathBuf>{
 let path=p.folder.join("lab-observer.iso");let bytes=iso("OBSERVER.EXE",compat_observer::verified_bytes()?)?;
 if hyper::safe_file(&path)?.len()!=bytes.len() as u64||fs::read(&path).map_err(err)?!=bytes{return Err("LAB observer ISO integrity mismatch".into())}Ok(path)
}
pub fn finish(p:&Profile)->R<()>{
 // Called only after all setup DVDs have been removed and the VM is off.
 let m=manifest(p);hyper::safe_file(&m)?;fs::remove_file(m).map_err(err)?;
 let h=p.folder.join("answer.iso");if h.exists(){hyper::safe_file(&h)?;fs::remove_file(h).map_err(err)?;}if auto_pending(p){let a=p.folder.join("image-builder.txt");hyper::safe_file(&a)?;fs::remove_file(a).map_err(err)?;}Ok(())
}
pub fn self_test()->bool{
 let a=answer(Some(1),true);let b=answer(None,false);
 let t="0123456789abcdef0123456789abcdef";let Ok(helper)=auto_helper("win10",t)else{return false};let Ok(script)=final_script("win10",t)else{return false};
 for (mode,build) in [("win11","26300"),("win11-21h2","22000")]{let Ok(cmd)=final_script(mode,t)else{return false};if !cmd.contains(&format!("{build}$"))||!cmd.contains("EnterpriseEval$")||!cmd.contains("Fully Decrypted")||auto_helper(mode,t).is_err(){return false}}
 if !helper.windows(12).any(|v|v==b"WSMFINAL.CMD")||!script.contains("IMAGE_STATE_GENERALIZE_RESEAL_TO_OOBE")||!script.contains(&format!("{t}:ready"))||script.contains("PowerShell")||!auto_answer().contains("<Mode>Audit</Mode>"){return false}
 if requirements("win10",40*GB,false,2048)!=Ok((22*GB,20*GB))||requirements("win11",64*GB,true,4096)!=Ok((72*GB,70*GB))||requirements("invalid",40*GB,false,2048).is_ok()||requirements("win10",40*GB,false,u64::MAX).is_ok(){return false}
 if !a.contains("<WillWipeDisk>false</WillWipeDisk>")||a.contains("WillWipeDisk>true")||!a.contains("<Compact>true</Compact>")||!a.contains("/IMAGE/INDEX")||b.contains("/IMAGE/INDEX")||a.contains("Password")||a.contains("Bypass"){return false}
 let Ok(i)=iso("AUTOUNATTEND.XML",a.as_bytes())else{return false};
 i.len()%S==0&&&i[16*S+1..16*S+6]==b"CD001"&&i[17*S]==255&&i[20*S..21*S].windows(18).any(|v|v==b"AUTOUNATTEND.XML;1")&&&i[21*S..21*S+a.len()]==a.as_bytes()
}
