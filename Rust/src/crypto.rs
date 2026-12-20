// Windows CNG SHA-256, initialized only for a download or a DBI operation.
use crate::wmi::R;
use std::{ptr,io::Read};
type H=isize;
#[link(name="bcrypt")]extern "system"{
 fn BCryptGenRandom(alg:H,out:*mut u8,len:u32,flags:u32)->i32;
 fn BCryptOpenAlgorithmProvider(alg:*mut H,id:*const u16,implementation:*const u16,flags:u32)->i32;
 fn BCryptCloseAlgorithmProvider(alg:H,flags:u32)->i32;
 fn BCryptCreateHash(alg:H,hash:*mut H,obj:*mut u8,objlen:u32,secret:*const u8,secretlen:u32,flags:u32)->i32;
 fn BCryptHashData(hash:H,data:*const u8,len:u32,flags:u32)->i32;
 fn BCryptFinishHash(hash:H,out:*mut u8,len:u32,flags:u32)->i32;
 fn BCryptDestroyHash(hash:H)->i32;
}
fn check(n:i32)->R<()>{if n<0{Err(format!("CNG error 0x{:08x}",n as u32))}else{Ok(())}}
pub fn random_token()->R<String>{let mut b=[0u8;16];unsafe{check(BCryptGenRandom(0,b.as_mut_ptr(),16,2))?;}Ok(hex(&b))}
pub struct Sha(H);
struct Hash(H);
impl Drop for Sha{fn drop(&mut self){unsafe{BCryptCloseAlgorithmProvider(self.0,0);}}}
impl Drop for Hash{fn drop(&mut self){unsafe{BCryptDestroyHash(self.0);}}}
impl Sha{
 pub fn new()->R<Self>{let mut h=0;let id:Vec<_>="SHA256".encode_utf16().chain(Some(0)).collect();unsafe{check(BCryptOpenAlgorithmProvider(&mut h,id.as_ptr(),ptr::null(),0))?;}Ok(Self(h))}
 fn hash(&self)->R<Hash>{let mut h=0;unsafe{check(BCryptCreateHash(self.0,&mut h,ptr::null_mut(),0,ptr::null(),0,0))?;}Ok(Hash(h))}
 pub fn bytes(&self,b:&[u8])->R<[u8;32]>{let h=self.hash()?;h.update(b)?;h.finish()}
 pub fn reader(&self,r:&mut dyn Read,buf:&mut [u8])->R<[u8;32]>{self.reader_progress(r,buf,&mut |_|Ok(()))}
 pub fn reader_progress(&self,r:&mut dyn Read,buf:&mut [u8],progress:&mut dyn FnMut(u64)->R<()>)->R<[u8;32]>{
  let h=self.hash()?;let mut total=0u64;progress(0)?;loop{let n=r.read(buf).map_err(crate::hyper::err)?;if n==0{break}h.update(&buf[..n])?;total+=n as u64;progress(total)?;}h.finish()
 }
}
impl Hash{
 fn update(&self,b:&[u8])->R<()>{for block in b.chunks(u32::MAX as usize){unsafe{check(BCryptHashData(self.0,block.as_ptr(),block.len() as u32,0))?;}}Ok(())}
 fn finish(&self)->R<[u8;32]>{let mut h=[0;32];unsafe{check(BCryptFinishHash(self.0,h.as_mut_ptr(),32,0))?;}Ok(h)}
}
pub fn hex(h:&[u8])->String{h.iter().map(|x|format!("{x:02x}")).collect()}
pub fn self_test()->bool{
 let Ok(sha)=Sha::new()else{return false};let expected="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
 let mut r=&b"abc"[..];let mut buf=[0;2];let mut seen=0;
 let result=sha.reader_progress(&mut r,&mut buf,&mut |n|{seen=n;Ok(())}).map(|h|hex(&h));
 let mut r=&b"abc"[..];let cancelled=sha.reader_progress(&mut r,&mut buf,&mut |n|if n>=2{Err("cancel".into())}else{Ok(())}).is_err();
 result.as_deref()==Ok(expected)&&seen==3&&cancelled&&sha.bytes(b"abc").map(|h|hex(&h)).as_deref()==Ok(expected)
}
