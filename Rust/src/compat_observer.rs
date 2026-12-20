// The exact public C# v2.18 release, explicitly selected for guest compatibility.
// Never execute this payload on the host. Never alter application-control policy.
use std::{fs,io::{self,Write},path::Path};
const CSHARP:&[u8]=include_bytes!("../embedded/Observer_CSharp_v2.18.exe");
pub const SHA256:&str="e46b141c238165558143d21851e410ac254d3e9b0e7d792dd3bca062c7b08615";
fn verify()->io::Result<()>{
    let sha=crate::crypto::Sha::new().and_then(|s|s.bytes(CSHARP)).map_err(|e|io::Error::new(io::ErrorKind::Other,e))?;
    if CSHARP.len()!=458240||crate::crypto::hex(&sha)!=SHA256{return Err(io::Error::new(io::ErrorKind::InvalidData,"Embedded C# observer integrity check failed"))}
    Ok(())
}
// create_new prevents accidental overwrite; caller created a fresh private
// session directory, checked paths, and will map ONLY this directory read-only.
pub fn verified_bytes()->Result<&'static [u8],String>{verify().map_err(|e|e.to_string())?;Ok(CSHARP)}
pub fn stage(folder:&Path)->io::Result<()>{
    verify()?;
    crate::hyper::safe_dir(folder).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;
    let file=folder.join("Observer.exe");
    let mut out=fs::OpenOptions::new().create_new(true).write(true).open(&file)?;
    out.write_all(CSHARP)?;out.sync_all()?;drop(out);
    // Verify the staged bytes too. No execution or modification of the payload.
    let mut data=fs::File::open(file)?;let mut buf=[0u8;65536];
    let digest=crate::crypto::Sha::new().and_then(|s|s.reader(&mut data,&mut buf)).map_err(|e|io::Error::new(io::ErrorKind::Other,e))?;
    if crate::crypto::hex(&digest)!=SHA256{return Err(io::Error::new(io::ErrorKind::InvalidData,"Staged C# observer integrity check failed"))}
    Ok(())
}
pub fn self_test()->bool{
    if verify().is_err(){return false}
    let id=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let dir=std::env::temp_dir().join(format!("wsm-csharp-observer-{}-{id}",std::process::id()));
    if fs::create_dir(&dir).is_err(){return false}
    let ok=stage(&dir).is_ok()&&fs::read(dir.join("Observer.exe")).map(|b|b.as_slice()==CSHARP).unwrap_or(false)&&stage(&dir).is_err();
    let _=fs::remove_dir_all(dir);ok
}
