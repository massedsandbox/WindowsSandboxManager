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
pub fn iso(name:&str,data:&[u8])->R<Vec<u8>>{
 if data.is_empty()||data.len()>8*1024*1024||name.len()>28||!name.bytes().all(|x|x.is_ascii_uppercase()||x.is_ascii_digit()||x==b'.'||x==b'_'){return Err("Invalid helper ISO content".into())}
 let id=format!("{name};1");let blocks=21+(data.len()+S-1)/S;
 let mut iso=vec![0u8;blocks*S];let p=&mut iso[16*S..17*S];p[0]=1;p[1..6].copy_from_slice(b"CD001");p[6]=1;
 p[8..40].fill(b' ');p[40..72].fill(b' ');p[40..49].copy_from_slice(b"WSM_SETUP");
 both32(&mut p[80..88],blocks as u32);both16(&mut p[120..124],1);both16(&mut p[124..128],1);both16(&mut p[128..132],S as u16);both32(&mut p[132..140],10);
 p[140..144].copy_from_slice(&18u32.to_le_bytes());p[148..152].copy_from_slice(&19u32.to_be_bytes());
 p[156..190].copy_from_slice(&dir_record(&[0],20,S as u32,true));
 p[190..813].fill(b' ');for off in [813,830,847,864]{p[off..off+16].copy_from_slice(b"2026010100000000");p[off+16]=0;}p[881]=1;
 let term=&mut iso[17*S..18*S];term[0]=255;term[1..6].copy_from_slice(b"CD001");term[6]=1;
 for (block,big) in [(18,false),(19,true)]{let t=&mut iso[block*S..(block+1)*S];t[0]=1;let l=if big{20u32.to_be_bytes()}else{20u32.to_le_bytes()};t[2..6].copy_from_slice(&l);let par=if big{1u16.to_be_bytes()}else{1u16.to_le_bytes()};t[6..8].copy_from_slice(&par);}
 let mut root=Vec::new();root.extend(dir_record(&[0],20,S as u32,true));root.extend(dir_record(&[1],20,S as u32,true));root.extend(dir_record(id.as_bytes(),21,data.len() as u32,false));iso[20*S..20*S+root.len()].copy_from_slice(&root);iso[21*S..21*S+data.len()].copy_from_slice(data);Ok(iso)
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
pub struct Setup{pub source:PathBuf,pub helper:PathBuf}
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
 Ok(Setup{source,helper})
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
pub fn prepare(hv:&Hv,mode:&str,folder:PathBuf,source:&Path,capacity:u64,budget:u64,fixed:bool,ram:u64,cpu:u64,official:bool,report:&dyn Fn(String),cancel:&AtomicBool)->R<Profile>{
 let meta=hyper::safe_file(source)?;if source.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("iso"))!=Some(true){return Err("Use a bootable Windows x64 ISO; WIM/ESD alone cannot boot Hyper-V".into())}
 let src=source.to_str().ok_or("Invalid ISO path")?;if src.contains(['\n','\r'])||meta.len()<64*1024*1024{return Err("Invalid installation ISO".into())}
 cancelled(cancel)?;
 preflight(mode,&folder,capacity,budget,fixed,ram)?;
 // Known historical official English ISO downloads select the first image.
 // Custom/unpinned media leaves edition selection in the guest Setup UI.
 let auto=official&&matches!(mode,"win10"|"win11-21h2");
 let xml=answer(if auto{Some(1)}else{None},official);
 let helper=iso("AUTOUNATTEND.XML",xml.as_bytes())?;
 report("Creating blank VHDX (not mounting it on the host)…".into());
 hv.new_disk(&folder.join("system.vhdx"),capacity,None,fixed)?;
 if hv.capacity(&folder.join("system.vhdx"))?!=capacity{return Err("New VHDX capacity mismatch".into())}
 cancelled(cancel)?;
 let mut p=hv.create(mode,folder,None,capacity,budget,fixed,ram,cpu)?;
 p.maintenance=true;p.save()?; // fail closed until both DVDs verified
 write_new(&p.folder.join("answer.iso"),&helper)?;
 let data=format!("WSM-GUEST-SETUP-1\n{}\n{}\n{}\n{}\n{}\n",p.id,src,meta.len(),meta.last_write_time(),digest(&helper)?);
 write_new(&manifest(&p),data.as_bytes())?;
 let setup=read(&p)?;
 report("Attaching read-only installer DVDs in the owned Hyper-V VM…".into());
 hv.prepare_setup(&p,&setup)?;
 p.maintenance=false;p.save()?;
 cancelled(cancel)?;
 report("Booting Windows Setup inside Hyper-V…".into());
 hv.boot_setup(&p,&setup,report,cancel)?;
 if cancel.load(Ordering::Relaxed){hv.stop(&p,true)?;return Err("Setup VM stopped at cancellation request; incomplete disk preserved".into())}
 Ok(p)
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
 let h=p.folder.join("answer.iso");if h.exists(){hyper::safe_file(&h)?;fs::remove_file(h).map_err(err)?;}Ok(())
}
pub fn self_test()->bool{
 let a=answer(Some(1),true);let b=answer(None,false);
 if requirements("win10",40*GB,false,2048)!=Ok((22*GB,20*GB))||requirements("win11",64*GB,true,4096)!=Ok((72*GB,70*GB))||requirements("invalid",40*GB,false,2048).is_ok()||requirements("win10",40*GB,false,u64::MAX).is_ok(){return false}
 if !a.contains("<WillWipeDisk>false</WillWipeDisk>")||a.contains("WillWipeDisk>true")||!a.contains("<Compact>true</Compact>")||!a.contains("/IMAGE/INDEX")||b.contains("/IMAGE/INDEX")||a.contains("Password")||a.contains("Bypass"){return false}
 let Ok(i)=iso("AUTOUNATTEND.XML",a.as_bytes())else{return false};
 i.len()%S==0&&&i[16*S+1..16*S+6]==b"CD001"&&i[17*S]==255&&i[20*S..21*S].windows(18).any(|v|v==b"AUTOUNATTEND.XML;1")&&&i[21*S..21*S+a.len()]==a.as_bytes()
}
