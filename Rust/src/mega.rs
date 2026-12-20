// Public single-file MEGA links. No account sessions, passwords, SDK processes,
// folders, hidden redirects or transfer-quota bypass. The publisher's pinned
// SHA-256 authenticates the complete decrypted VHDX before it can be imported.
use crate::wmi::R;
use std::ptr;
pub fn is_url(url:&str)->bool{url.starts_with("https://mega.nz/")||url.starts_with("https://mega.co.nz/")}
fn b64(b:u8)->Option<u8>{Some(match b{b'A'..=b'Z'=>b-b'A',b'a'..=b'z'=>b-b'a'+26,b'0'..=b'9'=>b-b'0'+52,b'-'=>62,b'_'=>63,_=>return None})}
fn key_bytes(s:&str)->R<[u8;32]>{
 if s.len()!=43{return Err("MEGA public file key must have 43 characters".into())}
 let mut out=[0u8;32];let mut used=0;let mut acc=0u16;let mut bits=0;
 for b in s.bytes(){acc=(acc<<6)|u16::from(b64(b).ok_or("Invalid MEGA file key")?);bits+=6;if bits>=8{bits-=8;if used>=out.len(){return Err("Invalid MEGA file key length".into())}out[used]=(acc>>bits) as u8;used+=1;acc&=(1u16<<bits)-1;}}
 if used!=32||acc!=0{return Err("Invalid MEGA file key encoding".into())}Ok(out)
}
pub struct Link<'a>{pub id:&'a str,key:[u8;32]}
pub fn parse(url:&str)->R<Link<'_>>{
 let rest=url.strip_prefix("https://mega.nz/file/").or_else(||url.strip_prefix("https://mega.co.nz/file/")).ok_or("Use a public MEGA file link (https://mega.nz/file/…#…), not a folder or password-protected link")?;
 let (id,key)=rest.split_once('#').ok_or("MEGA public file link is missing its key")?;
 if id.len()!=8||!id.bytes().all(|b|b64(b).is_some()){return Err("Invalid MEGA file ID".into())}
 Ok(Link{id,key:key_bytes(key)?})
}
impl Link<'_>{
 pub fn cipher(&self)->R<Ctr>{
  let mut key=[0;16];for i in 0..16{key[i]=self.key[i]^self.key[i+16];}
  let mut nonce=[0;8];nonce.copy_from_slice(&self.key[16..24]);Ctr::new(&key,nonce,0)
 }
}
// Narrow bounded JSON reader for the public MEGA API result. It ignores only
// well-formed unknown fields; accepts exactly one response and single URL.
struct Json<'a>{b:&'a [u8],i:usize}
impl<'a> Json<'a>{
 fn ws(&mut self){while self.i<self.b.len()&&matches!(self.b[self.i],b' '|b'\t'|b'\r'|b'\n'){self.i+=1}}
 fn peek(&mut self)->Option<u8>{self.ws();self.b.get(self.i).copied()}
 fn take(&mut self,c:u8)->bool{if self.peek()==Some(c){self.i+=1;true}else{false}}
 fn need(&mut self,c:u8)->R<()>{if self.take(c){Ok(())}else{Err("Malformed MEGA API response".into())}}
 fn string(&mut self)->R<String>{
  self.need(b'"')?;let mut s=Vec::new();
  loop{let c=*self.b.get(self.i).ok_or("Incomplete MEGA API string")?;self.i+=1;
   match c{b'"'=>return String::from_utf8(s).map_err(|_|"Invalid MEGA API UTF-8".into()),0..=31=>return Err("Invalid MEGA API string".into()),b'\\'=>{
    let x=*self.b.get(self.i).ok_or("Invalid JSON escape")?;self.i+=1;
    match x{b'"'|b'\\'|b'/'=>s.push(x),b'b'=>s.push(8),b'f'=>s.push(12),b'n'=>s.push(10),b'r'=>s.push(13),b't'=>s.push(9),b'u'=>{
     let mut n=0u32;for _ in 0..4{let d=*self.b.get(self.i).ok_or("Invalid JSON Unicode escape")?;self.i+=1;n=n*16+(d as char).to_digit(16).ok_or("Invalid JSON Unicode escape")?;}
     // Unknown escaped surrogate code units are not needed for API fields.
     let ch=char::from_u32(n).ok_or("Unsupported JSON Unicode escape")?;let mut buf=[0;4];s.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
    },_=>return Err("Invalid JSON escape".into())}
   },_=>s.push(c)}
  }
 }
 fn number(&mut self)->R<&'a str>{
  self.ws();let start=self.i;
  if self.b.get(self.i)==Some(&b'-'){self.i+=1}
  let int=self.i;
  if self.b.get(self.i)==Some(&b'0'){self.i+=1}else{while self.b.get(self.i).map(|c|c.is_ascii_digit())==Some(true){self.i+=1}}
  if self.i==int{return Err("Invalid MEGA API numeric value".into())}
  if self.b.get(self.i)==Some(&b'.'){self.i+=1;let s=self.i;while self.b.get(self.i).map(|c|c.is_ascii_digit())==Some(true){self.i+=1}if self.i==s{return Err("Invalid JSON fraction".into())}}
  if matches!(self.b.get(self.i).copied(),Some(b'e'|b'E')){self.i+=1;if matches!(self.b.get(self.i).copied(),Some(b'+'|b'-')){self.i+=1}let s=self.i;while self.b.get(self.i).map(|c|c.is_ascii_digit())==Some(true){self.i+=1}if self.i==s{return Err("Invalid JSON exponent".into())}}
  std::str::from_utf8(&self.b[start..self.i]).map_err(|_|"Invalid MEGA number".into())
 }
 fn literal(&mut self,v:&[u8])->R<()>{self.ws();if self.b.get(self.i..self.i+v.len())!=Some(v){return Err("Invalid JSON literal".into())}self.i+=v.len();Ok(())}
 fn skip(&mut self,depth:u8)->R<()>{
  if depth>12{return Err("MEGA API nesting limit exceeded".into())}
  match self.peek(){Some(b'"')=>{self.string()?;},Some(b'{')=>{self.need(b'{')?;if !self.take(b'}'){loop{self.string()?;self.need(b':')?;self.skip(depth+1)?;if self.take(b'}'){break}self.need(b',')?;}}},Some(b'[')=>{self.need(b'[')?;if !self.take(b']'){loop{self.skip(depth+1)?;if self.take(b']'){break}self.need(b',')?;}}},Some(b't')=>self.literal(b"true")?,Some(b'f')=>self.literal(b"false")?,Some(b'n')=>self.literal(b"null")?,Some(b'-'|b'0'..=b'9')=>{self.number()?;},_=>return Err("Invalid JSON value".into())}
  Ok(())
 }
}
fn api_error(code:i64)->String{match code{-17=>"MEGA transfer quota exceeded; wait for the quota to reset or use a licensed alternate source.".into(),-9|-11|-14|-16=>"MEGA file unavailable or access revoked.".into(),-3|-4=>"MEGA temporarily busy or rate limited; retry later.".into(),_=>format!("MEGA API error {code}")}}
pub fn response(data:&[u8])->R<(String,u64)>{
 if data.len()>65536{return Err("MEGA API response exceeds limit".into())}
 let mut j=Json{b:data,i:0};
 if j.peek()==Some(b'-'){return Err(api_error(j.number()?.parse::<i64>().map_err(crate::hyper::err)?))}
 j.need(b'[')?;
 if j.peek()==Some(b'-'){return Err(api_error(j.number()?.parse::<i64>().map_err(crate::hyper::err)?))}
 j.need(b'{')?;let mut url=None;let mut bytes=None;let mut error=None;
 if !j.take(b'}'){loop{let name=j.string()?;j.need(b':')?;match name.as_str(){
  "g"=>{if url.is_some(){return Err("Duplicate MEGA download URL".into())}url=Some(j.string()?);},
  "s"=>{if bytes.is_some(){return Err("Duplicate MEGA image size".into())}bytes=Some(j.number()?.parse::<u64>().map_err(crate::hyper::err)?);},
  "e"=>{if error.is_some(){return Err("Duplicate MEGA error field".into())}error=Some(j.number()?.parse::<i64>().map_err(crate::hyper::err)?);},
  _=>j.skip(0)?
 };if j.take(b'}'){break}j.need(b',')?}}
 j.need(b']')?;if j.peek().is_some(){return Err("Unexpected extra MEGA API data".into())}
 if let Some(e)=error{if e!=0{return Err(api_error(e))}}
 Ok((url.ok_or("MEGA did not provide a single-file download URL")?,bytes.ok_or("MEGA did not provide a file size")?))
}
// Windows BCrypt AES ECB used only to generate AES-CTR keystream blocks.
// Reuse buffers and batch AES calls; WinHTTP may return nonaligned chunks.
type H=isize;
#[link(name="bcrypt")]extern "system"{
 fn BCryptOpenAlgorithmProvider(alg:*mut H,id:*const u16,implementation:*const u16,flags:u32)->i32;
 fn BCryptCloseAlgorithmProvider(alg:H,flags:u32)->i32;
 fn BCryptSetProperty(object:H,property:*const u16,input:*const u8,bytes:u32,flags:u32)->i32;
 fn BCryptGenerateSymmetricKey(alg:H,key:*mut H,obj:*mut u8,objlen:u32,secret:*const u8,len:u32,flags:u32)->i32;
 fn BCryptDestroyKey(key:H)->i32;
 fn BCryptEncrypt(key:H,input:*const u8,len:u32,padding:*mut core::ffi::c_void,iv:*mut u8,ivlen:u32,out:*mut u8,outlen:u32,result:*mut u32,flags:u32)->i32;
}
fn w(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn status(n:i32)->R<()>{if n<0{Err(format!("Windows AES error 0x{:08X}",n as u32))}else{Ok(())}}
pub struct Ctr{alg:H,key:H,nonce:[u8;8],base:u64,counters:Vec<u8>,stream:Vec<u8>}
impl Drop for Ctr{fn drop(&mut self){unsafe{if self.key!=0{BCryptDestroyKey(self.key);}if self.alg!=0{BCryptCloseAlgorithmProvider(self.alg,0);}}}}
impl Ctr{
 fn new(key:&[u8;16],nonce:[u8;8],base:u64)->R<Self>{
  let mut c=Self{alg:0,key:0,nonce,base,counters:Vec::new(),stream:Vec::new()};
  unsafe{status(BCryptOpenAlgorithmProvider(&mut c.alg,w("AES").as_ptr(),ptr::null(),0))?;
   let mode=w("ChainingModeECB");status(BCryptSetProperty(c.alg,w("ChainingMode").as_ptr(),mode.as_ptr().cast(),(mode.len()*2) as u32,0))?;
   status(BCryptGenerateSymmetricKey(c.alg,&mut c.key,ptr::null_mut(),0,key.as_ptr(),16,0))?;
  }Ok(c)
 }
 pub fn apply(&mut self,offset:u64,data:&mut[u8])->R<()>{
  if data.is_empty(){return Ok(())}if data.len()>1024*1024{return Err("MEGA chunk exceeds 1 MiB".into())}
  let skip=(offset%16)as usize;let length=(skip+data.len()+15)/16*16;
  self.counters.resize(length,0);self.stream.resize(length,0);
  let first=self.base.checked_add(offset/16).ok_or("MEGA CTR counter overflow")?;
  for (i,b) in self.counters.chunks_exact_mut(16).enumerate(){b[..8].copy_from_slice(&self.nonce);b[8..].copy_from_slice(&first.checked_add(i as u64).ok_or("MEGA CTR counter overflow")?.to_be_bytes());}
  let mut written=0;unsafe{status(BCryptEncrypt(self.key,self.counters.as_ptr(),length as u32,ptr::null_mut(),ptr::null_mut(),0,self.stream.as_mut_ptr(),length as u32,&mut written,0))?}
  if written as usize!=length{return Err("Unexpected AES stream size".into())}
  let end=skip+data.len();for (b,k) in data.iter_mut().zip(&self.stream[skip..end]){*b^=*k;}Ok(())
 }
}
pub fn self_test()->bool{
 let k="A".repeat(43);let link=format!("https://mega.nz/file/Abcdef_1#{k}");
 if parse(&link).is_err()||parse(&link.replace("mega.nz","mega.nz.evil.test")).is_ok()||parse(&link.replace("/file/","/folder/")).is_ok()||parse(&(link.clone()+"x")).is_ok(){return false}
 let data=br#"[{"g":"https://gfs1.userstorage.mega.co.nz/dl/test","s":1048576,"at":"opaque","extra":[true,null,{"x":-2}]}]"#;
 if response(data).map(|(u,n)|(u,n))!=Ok(("https://gfs1.userstorage.mega.co.nz/dl/test".to_string(),1048576))||response(b"[-17]").is_ok()||response(br#"[{"g":"x","s":1,"s":2}]"#).is_ok(){return false}
 // NIST SP 800-38A F.5.1 AES-128 CTR known-answer test, also across
 // a non-block-aligned receive boundary. No network or Windows-image data.
 let key=[0x2b,0x7e,0x15,0x16,0x28,0xae,0xd2,0xa6,0xab,0xf7,0x15,0x88,0x09,0xcf,0x4f,0x3c];
 let nonce=[0xf0,0xf1,0xf2,0xf3,0xf4,0xf5,0xf6,0xf7];
 let mut plain=[0x6b,0xc1,0xbe,0xe2,0x2e,0x40,0x9f,0x96,0xe9,0x3d,0x7e,0x11,0x73,0x93,0x17,0x2a,0xae,0x2d,0x8a,0x57,0x1e,0x03,0xac,0x9c,0x9e,0xb7,0x6f,0xac,0x45,0xaf,0x8e,0x51];
 let expected=[0x87,0x4d,0x61,0x91,0xb6,0x20,0xe3,0x26,0x1b,0xef,0x68,0x64,0x99,0x0d,0xb6,0xce,0x98,0x06,0xf6,0x6b,0x79,0x70,0xfd,0xff,0x86,0x17,0x18,0x7b,0xb9,0xff,0xfd,0xff];
 let Ok(mut ctr)=Ctr::new(&key,nonce,0xf8f9fafbfcfdfeff)else{return false};
 ctr.apply(0,&mut plain[..7]).is_ok()&&ctr.apply(7,&mut plain[7..]).is_ok()&&plain==expected
}
