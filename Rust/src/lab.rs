// Native, read-only filesystem notifications. No file contents are read by watchers.
use std::{fs, io::{self,Read,Write}, mem, os::windows::ffi::{OsStrExt,OsStringExt}, ffi::OsString, path::{Path,PathBuf}, ptr, sync::{Arc,atomic::{AtomicBool,AtomicUsize,Ordering},mpsc::{self,Receiver,SyncSender,TrySendError}}, thread::{self,JoinHandle}};

pub const MAX_ROWS:usize=5000;
const MAX_LOG:usize=16*1024*1024;
const HEADER:&str="WSM-LAB-1\tUTC\tEvent\tPath\tOldPath";
type H=isize;
#[repr(C)] struct Overlapped{internal:usize,internal_high:usize,offset:u32,offset_high:u32,event:H}
#[repr(C)] struct SysTime{year:u16,month:u16,weekday:u16,day:u16,hour:u16,minute:u16,second:u16,ms:u16}
#[link(name="kernel32")] extern "system"{
    fn CreateFileW(path:*const u16,access:u32,share:u32,sa:*mut core::ffi::c_void,creation:u32,flags:u32,template:H)->H;
    fn CreateEventW(sa:*mut core::ffi::c_void,manual:i32,initial:i32,name:*const u16)->H;
    fn ResetEvent(event:H)->i32;
    fn ReadDirectoryChangesW(dir:H,buf:*mut core::ffi::c_void,len:u32,subtree:i32,filter:u32,bytes:*mut u32,overlapped:*mut Overlapped,completion:usize)->i32;
    fn WaitForSingleObject(h:H,ms:u32)->u32;
    fn GetOverlappedResult(h:H,overlapped:*mut Overlapped,bytes:*mut u32,wait:i32)->i32;
    fn CancelIoEx(h:H,overlapped:*mut Overlapped)->i32;
    fn CloseHandle(h:H)->i32;
    fn GetSystemTime(time:*mut SysTime);
    fn GetLastError()->u32;
}
#[derive(Clone)] pub struct Entry{pub time:String,pub kind:String,pub path:String,pub old:String}
fn stamp()->String{unsafe{let mut t:SysTime=mem::zeroed();GetSystemTime(&mut t);format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}0000Z",t.year,t.month,t.day,t.hour,t.minute,t.second,t.ms)}}
fn clean(s:&str)->String{s.chars().take(4096).map(|c|if c=='\t'||c=='\r'||c=='\n'||c=='\0'{' '}else{c}).collect()}
impl Entry{
    pub fn new(kind:&str,path:&str,old:&str)->Self{Self{time:stamp(),kind:kind.into(),path:clean(path),old:clean(old)}}
    pub fn display(&self)->String{if self.old.is_empty(){format!("{}   {}   {}",self.time,self.kind,self.path)}else{format!("{}   {}   {}  →  {}",self.time,self.kind,self.old,self.path)}}
}
pub fn load(path:&Path)->io::Result<Vec<Entry>>{
    let mut text=String::new();
    fs::File::open(path)?.take((MAX_LOG+1) as u64).read_to_string(&mut text)?;
    if text.len()>MAX_LOG{return Err(io::Error::new(io::ErrorKind::InvalidData,"Log exceeds 16 MiB"));}
    let mut lines=text.trim_start_matches('\u{feff}').lines();
    if lines.next()!=Some(HEADER){return Err(io::Error::new(io::ErrorKind::InvalidData,"Not a WSM LAB TSV file"));}
    let mut entries=Vec::new();
    for line in lines{
        if entries.len()>=MAX_ROWS{return Err(io::Error::new(io::ErrorKind::InvalidData,"Too many entries"));}
        let p:Vec<_>=line.split('\t').collect();
        if p.len()!=4||p[0].len()>64||!matches!(p[1],"CREATE"|"MODIFY"|"DELETE"|"RENAME"|"ACL"|"WARNING"|"SESSION_STARTED"|"APP_STARTED"){return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid log entry"));}
        entries.push(Entry{time:clean(p[0]),kind:p[1].into(),path:clean(p[2]),old:clean(p[3])});
    }Ok(entries)
}
pub fn save(path:&Path,entries:&[Entry])->io::Result<()>{
    let mut output=String::from(HEADER);output.push('\n');
    for row in entries.iter().take(MAX_ROWS){
        let line=format!("{}\t{}\t{}\t{}\n",clean(&row.time),clean(&row.kind),clean(&row.path),clean(&row.old));
        if output.len()+line.len()>MAX_LOG{return Err(io::Error::new(io::ErrorKind::InvalidData,"Log exceeds 16 MiB"));}
        output.push_str(&line);
    }
    // Avoid overwriting an existing guest file accidentally.
    fs::OpenOptions::new().create_new(true).write(true).open(path)?.write_all(output.as_bytes())
}
pub fn escape(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")}
// Only immutable, dedicated staging is mapped. The script copies the observer
// into the guest's local profile before starting it in the interactive session.
pub fn bootstrap_script(launch_app:bool)->String{
    format!("@echo off\r\nsetlocal\r\nif not exist \"%LOCALAPPDATA%\\WSM-LAB\" mkdir \"%LOCALAPPDATA%\\WSM-LAB\"\r\nif not exist \"%LOCALAPPDATA%\\WSM-LAB\\Observer.exe\" (\r\n  copy /y \"%~dp0Observer.exe\" \"%LOCALAPPDATA%\\WSM-LAB\\Observer.exe\" >nul\r\n  if errorlevel 1 (\r\n    echo WSM: observer copy failed.\r\n    pause\r\n    exit /b 1\r\n  )\r\n)\r\nstart \"\" \"%LOCALAPPDATA%\\WSM-LAB\\Observer.exe\" {}\r\n",if launch_app{"--guest-lab-app"}else{"--guest-lab"})
}
pub fn config(memory:u64,share:&Path,launch_app:bool)->String{
    let script=if launch_app{"StartApp.cmd"}else{"StartObserver.cmd"};
    let share=escape(&share.to_string_lossy());
    format!("<Configuration><MemoryInMB>{memory}</MemoryInMB><Networking>Disable</Networking><VGpu>Disable</VGpu><VideoInput>Disable</VideoInput><AudioInput>Disable</AudioInput><ClipboardRedirection>Disable</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection><MappedFolders><MappedFolder><HostFolder>{share}</HostFolder><SandboxFolder>C:\\WSMObserver</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder></MappedFolders><LogonCommand><Command>C:\\Windows\\System32\\cmd.exe /d /c C:\\WSMObserver\\{script}</Command></LogonCommand></Configuration>")
}
struct Handle(H);
impl Drop for Handle{fn drop(&mut self){unsafe{if self.0!=0&&self.0!=-1{CloseHandle(self.0);}}}}
struct Watch{dir:Handle,event:Handle,path:PathBuf,acl:bool}
impl Watch{
    fn new(path:&Path,acl:bool)->io::Result<Self>{
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe{
            let h=CreateFileW(wide.as_ptr(),1,7,ptr::null_mut(),3,0x42000000,0);
            if h==-1{return Err(io::Error::last_os_error());}
            let dir=Handle(h);
            let e=CreateEventW(ptr::null_mut(),1,0,ptr::null());
            if e==0{return Err(io::Error::last_os_error());}
            Ok(Self{dir,event:Handle(e),path:path.to_path_buf(),acl})
        }
    }
    fn run(self,stop:Arc<AtomicBool>,tx:SyncSender<Entry>,dropped:Arc<AtomicUsize>,ready:SyncSender<io::Result<()>>){
        let mut ready=Some(ready);
        let send=|entry:Entry|{if matches!(tx.try_send(entry),Err(TrySendError::Full(_))){dropped.fetch_add(1,Ordering::Relaxed);}};
        let mut buffer=vec![0u32;16384];let mut previous=String::new();
        while !stop.load(Ordering::Relaxed){
            let mut ov=Overlapped{internal:0,internal_high:0,offset:0,offset_high:0,event:self.event.0};
            let mut bytes=0u32;
            unsafe{
                ResetEvent(self.event.0);
                let status=ReadDirectoryChangesW(self.dir.0,buffer.as_mut_ptr().cast(),65536,1,if self.acl{0x100}else{0x5f},ptr::null_mut(),&mut ov,0);
                if status==0&&GetLastError()!=997{let e=io::Error::last_os_error();if let Some(r)=ready.take(){let _=r.send(Err(io::Error::new(e.kind(),e.to_string())));}send(Entry::new("WARNING",&format!("Watch failed: {e}"),""));break;}
                if let Some(r)=ready.take(){let _=r.send(Ok(()));}
                loop{
                    match WaitForSingleObject(self.event.0,180){
                        0=>break,
                        258 if !stop.load(Ordering::Relaxed)=>continue,
                        _=>{
                            CancelIoEx(self.dir.0,&mut ov);
                            // Wait before releasing the overlapped buffer, including cancellation.
                            GetOverlappedResult(self.dir.0,&mut ov,&mut bytes,1);
                            return;
                        }
                    }
                }
                if GetOverlappedResult(self.dir.0,&mut ov,&mut bytes,0)==0{
                    send(Entry::new("WARNING",&format!("Notification failure: {}",io::Error::last_os_error()),""));break;
                }
                if bytes==0||bytes>65536{send(Entry::new("WARNING","Notification buffer overflow; events may be missing",""));continue;}
                let slice=std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(),bytes as usize);
                let mut pos=0;
                loop{
                    if slice.len().saturating_sub(pos)<12{send(Entry::new("WARNING","Malformed notification",""));break;}
                    let word=|i:usize|u32::from_le_bytes(slice[pos+i..pos+i+4].try_into().unwrap());
                    let next=word(0) as usize;let action=word(4);let length=word(8) as usize;
                    if length%2!=0||length>slice.len()-pos-12{send(Entry::new("WARNING","Malformed notification name",""));break;}
                    let name:Vec<u16>=slice[pos+12..pos+12+length].chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect();
                    let full=self.path.join(OsString::from_wide(&name)).to_string_lossy().into_owned();
                    if self.acl{if action==3{send(Entry::new("ACL",&full,""));}}
                    else{match action{
                        1=>send(Entry::new("CREATE",&full,"")),2=>send(Entry::new("DELETE",&full,"")),3=>send(Entry::new("MODIFY",&full,"")),
                        4=>{if !previous.is_empty(){send(Entry::new("RENAME","",&previous));}previous=full;},
                        5=>{send(Entry::new("RENAME",&full,&previous));previous.clear();},_=>{}
                    }}
                    if next==0{break;}
                    if next<12+length||next>slice.len()-pos||next%4!=0{send(Entry::new("WARNING","Malformed notification offset",""));break;}
                    pos+=next;
                }
            }
        }
        if !previous.is_empty(){send(Entry::new("RENAME","",&previous));}
    }
}
pub struct Observer{stop:Arc<AtomicBool>,pub rx:Receiver<Entry>,workers:Vec<JoinHandle<()>>,pub dropped:Arc<AtomicUsize>}
impl Observer{
    pub fn start(folder:&Path)->io::Result<Self>{
        if !folder.is_dir(){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Select an existing directory"));}
        let path=fs::canonicalize(folder)?;
        let watches=[Watch::new(&path,false)?,Watch::new(&path,true)?];
        let (tx,rx)=mpsc::sync_channel(512);let stop=Arc::new(AtomicBool::new(false));let dropped=Arc::new(AtomicUsize::new(0));
        let mut workers=Vec::new();let (ready_tx,ready_rx)=mpsc::sync_channel(2);
        for watch in watches{let stop=stop.clone();let tx=tx.clone();let dropped=dropped.clone();let ready=ready_tx.clone();workers.push(thread::spawn(move||watch.run(stop,tx,dropped,ready)));}
        drop(ready_tx);let observer=Self{stop,rx,workers,dropped};
        for _ in 0..2{ready_rx.recv_timeout(std::time::Duration::from_secs(2)).map_err(|_|io::Error::new(io::ErrorKind::TimedOut,"Observer did not start"))??;}
        Ok(observer)
    }
    pub fn stop(&mut self){self.stop.store(true,Ordering::Relaxed);for worker in self.workers.drain(..){let _=worker.join();}}
}
impl Drop for Observer{fn drop(&mut self){self.stop();}}
pub fn self_test()->bool{
    let xml=config(2048,Path::new(r"C:\A&B"),false);
    let cfg=xml.contains("A&amp;B")&&xml.contains("<ReadOnly>true</ReadOnly>")&&xml.contains("<Networking>Disable</Networking>")&&xml.contains("<ClipboardRedirection>Disable</ClipboardRedirection>")&&xml.contains("<VideoInput>Disable</VideoInput>")&&xml.contains("<AudioInput>Disable</AudioInput>")&&xml.contains("<VGpu>Disable</VGpu>")&&xml.contains("StartObserver.cmd")&&bootstrap_script(false).contains("--guest-lab\r\n")&&!bootstrap_script(false).contains("--guest-lab-app")&&bootstrap_script(true).contains("--guest-lab-app")&&xml.contains("<PrinterRedirection>Disable</PrinterRedirection>")&&clean("x\ty\n")=="x y ";
    let id=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let file=std::env::temp_dir().join(format!("WSM-rust-{}-{id}.tsv",std::process::id()));
    let row=Entry::new("RENAME",r"C:\Test\new.txt",r"C:\Test\old.txt");
    let session=Entry::new("SESSION_STARTED","C:\\Test","");let app=Entry::new("APP_STARTED","C:\\Test\\example.exe","");
    if save(&file,&[row.clone(),session,app]).is_err(){return false;}
    let ok=load(&file).map(|rows|rows.len()==3&&rows[1].kind=="SESSION_STARTED"&&rows[2].kind=="APP_STARTED"&&rows[0].kind==row.kind&&rows[0].old==row.old&&rows[0].path==row.path&&rows[0].time==row.time).unwrap_or(false);
    let no_overwrite=save(&file,&[row]).is_err();
    let _=fs::remove_file(file);
    cfg&&ok&&no_overwrite&&watch_self_test(id)
}

// CI exercises the actual native directory-change API, not just the TSV parser.
fn watch_self_test(id:u128)->bool{
    use std::time::{Duration,Instant};
    let dir=std::env::temp_dir().join(format!("WSM-watch-{}-{id}",std::process::id()));
    if fs::create_dir(&dir).is_err(){return false}
    let result=(||->io::Result<bool>{
        let mut obs=Observer::start(&dir)?;
        let deadline=Instant::now()+Duration::from_secs(4);
        let mut seen=false;
        for n in 0..12{
            let name=format!("TestFolder{n}");
            fs::create_dir(dir.join(&name))?;
            let wait=Instant::now()+Duration::from_millis(250);
            while Instant::now()<wait&&Instant::now()<deadline{
                if let Ok(e)=obs.rx.recv_timeout(Duration::from_millis(50)){
                    if e.kind=="CREATE"&&e.path.ends_with(name.as_str()){seen=true;break}
                }
            }
            if seen||Instant::now()>=deadline{break}
        }
        obs.stop();
        Ok(seen)
    })().unwrap_or(false);
    let _=fs::remove_dir_all(dir);
    result
}
