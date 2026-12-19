// Windows CNG SHA-256, initialized only for a download or a DBI operation.
use crate::wmi::R;
use std::{ptr,io::Read};
type H=isize;
#[link(name="bcrypt")]extern "system"{
 fn BCryptOpenAlgorithmProvider(alg:*mut H,id:*const u16,implementation:*const u16,flags:u32)->i32;
 fn BCryptCloseAlgorithmProvider(alg:H,flags:u32)->i32;
 fn BCryptCreateHash(alg:H,hash:*mut H,obj:*mut u8,objlen:u32,secret:*const u8,secretlen:u32,flags:u32)->i32;
 fn BCryptHashData(hash:H,data:*const u8,len:u32,flags:u32)->i32;
 fn BCryptFinishHash(hash:H,out:*mut u8,len:u32,flags:u32)->i32;
 fn BCryptDestroyHash(hash:H)->i32;
}
fn check(n:i32)->R<()>{if n<0{Err(format!("CNG error 0x{:08x}",n as u32))}else{Ok(())}}
pub struct Sha(H);
struct Hash(H);
impl Drop for Sha{fn drop(&mut self){unsafe{BCryptCloseAlgorithmProvider(self.0,0);}}}
impl Drop for Hash{fn drop(&mut self){unsafe{BCryptDestroyHash(self.0);}}}
impl Sha{
 pub fn new()->R<Self>{let mut h=0;let id:Vec<_>="SHA256".encode_utf16().chain(Some(0)).collect();unsafe{check(BCryptOpenAlgorithmProvider(&mut h,id.as_ptr(),ptr::null(),0))?;}Ok(Self(h))}
 fn hash(&self)->R<Hash>{let mut h=0;unsafe{check(BCryptCreateHash(self.0,&mut h,ptr::null_mut(),0,ptr::null(),0,0))?;}Ok(Hash(h))}
 pub fn bytes(&self,b:&[u8])->R<[u8;32]>{let h=self.hash()?;h.update(b)?;h.finish()}
 pub fn reader(&self,r:&mut dyn Read,buf:&mut [u8])->R<[u8;32]>{let h=self.hash()?;loop{let n=r.read(buf).map_err(crate::hyper::err)?;if n==0{break}h.update(&buf[..n])?;}h.finish()}
}
impl Hash{
 fn update(&self,b:&[u8])->R<()>{for block in b.chunks(u32::MAX as usize){unsafe{check(BCryptHashData(self.0,block.as_ptr(),block.len() as u32,0))?;}}Ok(())}
 fn finish(&self)->R<[u8;32]>{let mut h=[0;32];unsafe{check(BCryptFinishHash(self.0,h.as_mut_ptr(),32,0))?;}Ok(h)}
}
pub fn hex(h:&[u8])->String{h.iter().map(|x|format!("{x:02x}")).collect()}
pub fn self_test()->bool{Sha::new().and_then(|s|s.bytes(b"abc")).map(|h|hex(&h)=="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").unwrap_or(false)}
