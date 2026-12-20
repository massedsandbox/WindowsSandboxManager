// Minimal native COM Automation client. No scripting engine or managed runtime.
// SWbemLocator, SWbemServices, SWbemObject and IDispatch use the Windows WMI provider.
use std::{ffi::c_void,ptr,mem,thread,time::{Duration,Instant}};
pub type R<T>=Result<T,String>;
type P=*mut c_void;
#[repr(C)] #[derive(Clone,Copy)] struct Guid{a:u32,b:u16,c:u16,d:[u8;8]}
const ZERO:Guid=Guid{a:0,b:0,c:0,d:[0;8]};
const DISPATCH:Guid=Guid{a:0x00020400,b:0,c:0,d:[0xc0,0,0,0,0,0,0,0x46]};
#[repr(C)] #[derive(Clone,Copy)] struct RawVar{vt:u16,r1:u16,r2:u16,r3:u16,data:[u64;2]}
#[repr(C)] struct Params{args:*mut RawVar,named:*mut i32,count:u32,named_count:u32}
#[repr(C)] struct Exception{code:u16,reserved:u16,source:*mut u16,description:*mut u16,help:*mut u16,context:u32,reserved_ptr:P,deferred:P,scode:i32}
#[link(name="ole32")]extern "system"{
 fn CoInitializeEx(reserved:P,flags:u32)->i32;
 fn CoUninitialize();
 fn CLSIDFromProgID(s:*const u16,id:*mut Guid)->i32;
 fn CoCreateInstance(clsid:*const Guid,outer:P,ctx:u32,iid:*const Guid,out:*mut P)->i32;
}
#[link(name="oleaut32")]extern "system"{
 fn SysAllocStringLen(s:*const u16,n:u32)->*mut u16;
 fn SysStringLen(s:*const u16)->u32;
 fn SysFreeString(s:*mut u16);
 fn VariantClear(v:*mut RawVar)->i32;
 fn SafeArrayGetDim(a:P)->u32;
 fn SafeArrayCreateVector(vt:u16,lower:i32,count:u32)->P;
 fn SafeArrayPutElement(a:P,index:*const i32,value:P)->i32;
 fn SafeArrayGetElement(a:P,index:*const i32,value:P)->i32;
 fn SafeArrayGetLBound(a:P,dim:u32,low:*mut i32)->i32;
 fn SafeArrayGetUBound(a:P,dim:u32,high:*mut i32)->i32;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn check(hr:i32,where_:&str)->R<()>{if hr<0{Err(format!("{where_}: HRESULT 0x{:08X}",hr as u32))}else{Ok(())}}
unsafe fn slot(p:P,n:usize)->usize{*(*(p as *const *const usize)).add(n)}
unsafe fn bstr(s:&str)->R<*mut u16>{let w:Vec<u16>=s.encode_utf16().collect();let p=SysAllocStringLen(w.as_ptr(),w.len() as u32);if p.is_null(){Err("BSTR allocation".into())}else{Ok(p)}}
unsafe fn btext(p:*mut u16)->String{if p.is_null(){String::new()}else{String::from_utf16_lossy(std::slice::from_raw_parts(p,SysStringLen(p) as usize))}}
pub struct Apartment;
impl Apartment{pub fn init()->R<Self>{unsafe{check(CoInitializeEx(ptr::null_mut(),0),"COM init")?;}Ok(Self)}}
impl Drop for Apartment{fn drop(&mut self){unsafe{CoUninitialize();}}}
pub struct Val(RawVar);
impl Drop for Val{fn drop(&mut self){unsafe{VariantClear(&mut self.0);}}}
impl Val{
 fn raw(vt:u16,data:u64)->Self{Self(RawVar{vt,r1:0,r2:0,r3:0,data:[data,0]})}
 pub fn string(s:&str)->R<Self>{Ok(Self::raw(8,unsafe{bstr(s)?} as u64))}
 pub fn int(n:i32)->Self{Self::raw(3,n as u32 as u64)}
 pub fn bool(b:bool)->Self{Self::raw(11,if b{65535}else{0})}
 pub fn u64(n:u64)->R<Self>{Self::string(&n.to_string())} // WMI uint64 is represented by a decimal BSTR
 pub fn strings(s:&[String])->R<Self>{unsafe{
  let a=SafeArrayCreateVector(8,0,s.len() as u32);if a.is_null(){return Err("SAFEARRAY allocation".into());}
  let v=Self::raw(0x2008,a as u64);
  for (i,s) in s.iter().enumerate(){let b=bstr(s)?;let hr=SafeArrayPutElement(a,&(i as i32),b.cast());SysFreeString(b);check(hr,"SAFEARRAY put")?;}Ok(v)
 }}
 pub fn text(&self)->R<String>{Ok(match self.0.vt{
  0|1=>String::new(),8=>unsafe{btext(self.0.data[0] as *mut u16)},3=>(self.0.data[0] as i32).to_string(),
  2=>(self.0.data[0] as i16).to_string(),16=>(self.0.data[0] as i8).to_string(),17=>(self.0.data[0] as u8).to_string(),
  18=>(self.0.data[0] as u16).to_string(),19|23=>(self.0.data[0] as u32).to_string(),20=>(self.0.data[0] as i64).to_string(),21=>self.0.data[0].to_string(),
  11=>if self.0.data[0] as u16!=0{"true".into()}else{"false".into()},
  t=>return Err(format!("Unexpected WMI value type {t}"))
 })}
 pub fn num(&self)->R<u64>{self.text()?.parse().map_err(|_|"Expected unsigned WMI number".into())}
 pub fn boolean(&self)->R<bool>{match self.0.vt{11=>Ok(self.0.data[0] as u16!=0),_=>Err("Expected WMI Boolean".into())}}
 // SWbemProperty.Value can return SAFEARRAY(BSTR) or SAFEARRAY(VARIANT)
 // (VT_ARRAY | VT_VARIANT = 8204). Never coerce numbers/objects to paths.
 pub fn list(&self)->R<Vec<String>>{unsafe{
  if matches!(self.0.vt,0|1){return Ok(Vec::new())}
  if !matches!(self.0.vt,0x2008|0x200c){return Err(format!("Expected string array, type {}",self.0.vt))}
  let a=self.0.data[0] as P;if a.is_null(){return Err("Null WMI array pointer".into())}
  if SafeArrayGetDim(a)!=1{return Err("Expected one-dimensional WMI array".into())}
  let(mut lo,mut hi)=(0,-1);check(SafeArrayGetLBound(a,1,&mut lo),"array lower")?;check(SafeArrayGetUBound(a,1,&mut hi),"array upper")?;
  let count=(hi as i64-lo as i64+1).max(0);if count>65536{return Err("Oversized WMI array".into())}
  let mut out=Vec::with_capacity(count as usize);
  for i in lo..=hi{
   if self.0.vt==0x2008{
    let mut b:*mut u16=ptr::null_mut();let hr=SafeArrayGetElement(a,&i,(&mut b as *mut *mut u16).cast());
    let value=Self::raw(8,b as u64);check(hr,"BSTR array get")?;out.push(value.text()?);
   }else{
    let mut value=Self::raw(0,0);check(SafeArrayGetElement(a,&i,(&mut value.0 as *mut RawVar).cast()),"VARIANT array get")?;
    if value.0.vt!=8{return Err(format!("Expected string array element, index {i}, type {}",value.0.vt))}
    out.push(value.text()?);
   }
  }Ok(out)
 }}
 pub fn obj(mut self)->R<Obj>{if self.0.vt!=9||self.0.data[0]==0{return Err(format!("Expected WMI object, type {}",self.0.vt));}let x=Obj(self.0.data[0] as P);self.0.vt=0;Ok(x)}
}
pub struct Obj(P);
impl Drop for Obj{fn drop(&mut self){unsafe{let f:extern "system" fn(P)->u32=mem::transmute(slot(self.0,2));f(self.0);}}}
impl Obj{
 fn create(progid:&str)->R<Self>{unsafe{let mut id=ZERO;check(CLSIDFromProgID(wide(progid).as_ptr(),&mut id),progid)?;let mut p=ptr::null_mut();check(CoCreateInstance(&id,ptr::null_mut(),1|4,&DISPATCH,&mut p),progid)?;if p.is_null(){return Err("Null COM object".into())}Ok(Self(p))}}
 fn invoke(&self,name:&str,flags:u16,args:Vec<Val>)->R<Val>{unsafe{
  let names=wide(name);let mut pname=names.as_ptr();let mut id=0;
  let get:extern "system" fn(P,*const Guid,*mut *const u16,u32,u32,*mut i32)->i32=mem::transmute(slot(self.0,5));
  check(get(self.0,&ZERO,&mut pname,1,0x409,&mut id),name)?;
  let mut raw:Vec<RawVar>=args.iter().rev().map(|x|x.0).collect();let mut named=-3;
  let mut dp=Params{args:if raw.is_empty(){ptr::null_mut()}else{raw.as_mut_ptr()},named:if flags==4{&mut named}else{ptr::null_mut()},count:raw.len() as u32,named_count:if flags==4{1}else{0}};
  let f:extern "system" fn(P,i32,*const Guid,u32,u16,*mut Params,*mut RawVar,*mut Exception,*mut u32)->i32=mem::transmute(slot(self.0,6));
  let mut result=Val::raw(0,0);let mut ex:Exception=mem::zeroed();let mut arg=0;
  let hr=f(self.0,id,&ZERO,0x409,flags,&mut dp,&mut result.0,&mut ex,&mut arg);
  let details=btext(ex.description);for b in [ex.source,ex.description,ex.help]{SysFreeString(b);}
  if hr<0{return Err(format!("{name}: 0x{:08X} {details}",hr as u32));}Ok(result)
 }}
 pub fn call(&self,n:&str,args:Vec<Val>)->R<Val>{self.invoke(n,3,args)}
 pub fn get(&self,n:&str)->R<Val>{self.invoke(n,2,vec![])}
 pub fn put(&self,n:&str,v:Val)->R<()>{self.invoke(n,4,vec![v])?;Ok(())}
 fn reference(&self)->Val{unsafe{let f:extern "system" fn(P)->u32=mem::transmute(slot(self.0,1));f(self.0);}Val::raw(9,self.0 as u64)}
 fn prop(&self,n:&str)->R<Obj>{self.get("Properties_")?.obj()?.call("Item",vec![Val::string(n)?])?.obj()}
 pub fn value(&self,n:&str)->R<Val>{self.prop(n)?.get("Value")}
 pub fn set(&self,n:&str,v:Val)->R<()>{self.prop(n)?.put("Value",v)}
 pub fn text(&self,n:&str)->R<String>{self.value(n)?.text()}
 pub fn num(&self,n:&str)->R<u64>{self.value(n)?.num()}
 pub fn boolean(&self,n:&str)->R<bool>{self.value(n)?.boolean()}
 pub fn list(&self,n:&str)->R<Vec<String>>{self.value(n).and_then(|v|v.list()).map_err(|e|format!("WMI property {n}: {e}"))}
 pub fn path(&self)->R<String>{self.get("Path_")?.obj()?.get("Path")?.text()}
 pub fn xml(&self)->R<String>{self.call("GetText_",vec![Val::int(2)])?.text()}
 pub fn related(&self,cls:&str)->R<Vec<Obj>>{collection(self.call("Associators_",vec![Val::string("")?,Val::string(cls)?])?.obj()?)}
}
fn collection(c:Obj)->R<Vec<Obj>>{let count=c.get("Count")?.num()?;if count>100000{return Err("WMI collection too large".into())}let mut out=Vec::new();for i in 0..count{out.push(c.call("ItemIndex",vec![Val::int(i as i32)])?.obj()?);}Ok(out)}
pub struct Scope{service:Obj}
impl Scope{
 pub fn connect(ns:&str)->R<Self>{let locator=Obj::create("WbemScripting.SWbemLocator")?;let service=locator.call("ConnectServer",vec![Val::string(".")?,Val::string(ns)?])?.obj()?;let sec=service.get("Security_")?.obj()?;sec.put("ImpersonationLevel",Val::int(3))?;Ok(Self{service})}
 pub fn query(&self,q:&str)->R<Vec<Obj>>{collection(self.service.call("ExecQuery",vec![Val::string(q)?,Val::string("WQL")?,Val::int(0)])?.obj()?)}
 pub fn instances(&self,cls:&str)->R<Vec<Obj>>{collection(self.service.call("InstancesOf",vec![Val::string(cls)?,Val::int(0)])?.obj()?)}
 pub fn get(&self,path:&str)->R<Obj>{self.service.call("Get",vec![Val::string(path)?])?.obj()}
 pub fn one(&self,cls:&str)->R<Obj>{one(self.query(&format!("SELECT * FROM {cls}"))?,cls)}
 pub fn new_obj(&self,cls:&str)->R<Obj>{self.get(cls)?.call("SpawnInstance_",vec![])?.obj()}
 pub fn method(&self,o:&Obj,m:&str,params:Vec<(&str,Val)>)->R<Obj>{
  let meth=o.get("Methods_")?.obj()?.call("Item",vec![Val::string(m)?])?.obj()?;
  let input=meth.get("InParameters")?;
  let result=if params.is_empty()&&matches!(input.0.vt,0|1){o.call("ExecMethod_",vec![Val::string(m)?])?}else{
   let i=input.obj()?.call("SpawnInstance_",vec![])?.obj()?;for (k,v) in params{i.set(k,v)?;}o.call("ExecMethod_",vec![Val::string(m)?,i.reference()])?
  }.obj()?;
  let rc=result.num("ReturnValue")?;
  if rc==4096{
   let job=result.text("Job")?;if job.is_empty(){return Err(format!("{m}: missing WMI job"))}
   let start=Instant::now();loop{let j=self.get(&job)?;let s=j.num("JobState")?;if s==7{if j.num("ErrorCode")?!=0{return Err(format!("{m}: {}",j.text("ErrorDescription")?));}break;}if s>=8{return Err(format!("{m}: job {s}: {}",j.text("ErrorDescription").unwrap_or_default()));}if start.elapsed()>Duration::from_secs(1800){return Err(format!("{m}: WMI timeout"))}thread::sleep(Duration::from_millis(300));}
  }else if rc!=0{return Err(format!("{m}: return {rc}"))}Ok(result)
 }
}
pub fn one(mut xs:Vec<Obj>,what:&str)->R<Obj>{if xs.len()!=1{Err(format!("{what}: expected exactly one, got {}",xs.len()))}else{Ok(xs.remove(0))}}
pub fn quote(s:&str)->String{format!("'{}'",s.replace('\\',"\\\\").replace('\'',"\\'"))}
pub fn self_test()->R<()>{
 let _com=Apartment::init()?;
 let s=Scope::connect(r"root\cimv2")?;let os=one(s.query("SELECT Caption,Version FROM Win32_OperatingSystem")?,"OS")?;
 if os.text("Version")?.is_empty(){return Err("WMI empty OS version".into());}
 let inst=one(s.instances("Win32_OperatingSystem")?,"OS instance enumeration")?;
 if inst.text("Version")?!=os.text("Version")?{return Err("WMI InstancesOf test".into())}
 if Val::raw(18,69).text()? != "69"||Val::raw(2,101).text()? != "101"{return Err("CIM Char16 numeric variant test".into())}
 let v=Val::strings(&["test".into(),"another".into()])?;if v.list()?!=vec!["test".to_owned(),"another".to_owned()]{return Err("SAFEARRAY(BSTR) test".into());}
 // Regression: exact type 8204, a nonzero lower bound, strings and
 // invalid mixed elements. All VARIANT/BSTR values are RAII-owned.
 unsafe{
  let a=SafeArrayCreateVector(12,4,2);if a.is_null(){return Err("VARIANT SAFEARRAY allocation".into())}
  let array=Val::raw(0x200c,a as u64);
  let mut one=Val::string("first")?;let mut two=Val::string("second")?;
  check(SafeArrayPutElement(a,&4,(&mut one.0 as *mut RawVar).cast()),"variant put")?;
  check(SafeArrayPutElement(a,&5,(&mut two.0 as *mut RawVar).cast()),"variant put")?;
  if array.list()?!=vec!["first".to_owned(),"second".to_owned()]{return Err("SAFEARRAY(VARIANT) regression".into())}
  let mut bad=Val::int(42);check(SafeArrayPutElement(a,&5,(&mut bad.0 as *mut RawVar).cast()),"mixed variant put")?;
  if array.list().is_ok()||Val::int(1).list().is_ok(){return Err("Non-string array accepted".into())}
 }
 // Exercise real WMI provider array representation as well.
 let os=one(s.query("SELECT MUILanguages FROM Win32_OperatingSystem")?,"OS languages")?;
 if os.list("MUILanguages")?.is_empty(){return Err("WMI OS language array empty".into())}
 Ok(())
}
