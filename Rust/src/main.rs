// Windows Sandbox Manager 2.19 — native UI and Sandbox LAB migration.
// No external crates. Native Win32 controls, GDI glass styling, short tab animation.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() { eprintln!("Windows Sandbox Manager requires Windows."); }

#[cfg(windows)]
mod lab;
#[cfg(windows)] mod wmi;
#[cfg(windows)] mod hyper;
#[cfg(windows)] mod media;
#[cfg(windows)] mod download;
#[cfg(windows)] mod appearance;
#[cfg(windows)]
mod win {
    use std::{fs, io, mem, os::windows::ffi::{OsStrExt,OsStringExt}, os::windows::fs::MetadataExt, ffi::OsString, path::{Path, PathBuf}, ptr, time::{Instant,SystemTime,UNIX_EPOCH},sync::atomic::Ordering};
    use crate::lab::{self, Entry, Observer};
    use crate::{hyper::{self,Hv,Profile,GB},media,download,wmi,appearance};
    use std::sync::mpsc::{self,Receiver,Sender};
    use std::collections::HashMap;

    type H = isize;
    type W = usize;
    type L = isize;
    const WM_DESTROY:u32=2; const WM_SIZE:u32=5; const WM_PAINT:u32=15;
    const WM_DRAWITEM:u32=0x2b; const WM_GETMINMAXINFO:u32=0x24; const WM_CLOSE:u32=16; const WM_ERASEBKGND:u32=20; const WM_COMMAND:u32=0x111;
    const WM_TIMER:u32=0x113; const WM_CTLCOLORSTATIC:u32=0x138;
    const WM_CTLCOLORBTN:u32=0x135; const WM_CTLCOLOREDIT:u32=0x133;
    const WM_SETFONT:u32=0x30; const BM_GETCHECK:u32=0xf0; const BM_SETCHECK:u32=0xf1;
    const WS_CHILD:u32=0x40000000; const WS_VISIBLE:u32=0x10000000; const WS_TABSTOP:u32=0x10000;
    const WS_BORDER:u32=0x00800000; const WS_OVERLAPPEDWINDOW:u32=0x00cf0000;
    const NATIVE:u8=1; const HYPER:u8=2; const LAB:u8=4; const SETTINGS:u8=8; const GUEST:u8=16; const ALL:u8=15; const OWNER:u32=0xb;
    const TAB_FIRST:usize=101; const HOST:usize=200; const TITLE:usize=201; const INFO:usize=202;
    const RAM:usize=203; const NET:usize=204; const CAM:usize=205; const MIC:usize=206; const CLIP:usize=207;
    const GO_NATIVE:usize=208; const GO_BACKEND:usize=209; const GO_LAB:usize=210; const ANIM:usize=211; const GLASS:usize=212; const LIGHT:usize=213; const NORMAL:usize=214; const BEAUTIFUL:usize=215; const PREVIEW:usize=216; const QUALITY:usize=217;
    const LAB_NATIVE:usize=218;const LAB_IMPORT:usize=219;const LAB_LIST:usize=220;const LAB_STATUS:usize=221;
    const G_FOLDER:usize=222;const G_START:usize=223;const G_STOP:usize=224;const G_SAVE:usize=225;
    const LANG_RU:usize=226;const LANG_UK:usize=227;const LANG_EN:usize=228;const HOVER:usize=229;const WINTER:usize=230;const SNOW:usize=231;const FULL:usize=232;const MEM_REFRESH:usize=233;
    const HV_CPU:usize=260;const HV_CAP:usize=261;const HV_BUD:usize=262;const HV_SWITCH:usize=263;const HV_RESET:usize=264;const HV_FIXED:usize=265;const HV_IMPORT:usize=266;const HV_MEDIA:usize=267;const HV_GET:usize=268;const HV_READY:usize=269;const HV_STOP:usize=270;const HV_EMERGENCY:usize=271;const HV_COMPACT:usize=272;const HV_RESTORE:usize=273;const HV_MANAGER:usize=274;const HV_STATE:usize=275;const LAB_EMERGENCY:usize=276;const G_AUTO:usize=277;
    const WALL:usize=285;const WALL_CLEAR:usize=286;const VOL_LABEL:usize=287;const WALL_NAME:usize=288;const HV_RAM:usize=278;const HV_NET:usize=279;const HV_REFRESH:usize=280;
    const WM_CTLCOLORLISTBOX:u32=0x134;const LB_ADDSTRING:u32=0x180;const LB_RESETCONTENT:u32=0x184;const LB_SETHORIZONTALEXTENT:u32=0x194;
    const WS_VSCROLL:u32=0x00200000;const WS_HSCROLL:u32=0x00100000;

    fn rgb(r:u32,g:u32,b:u32)->u32{r|(g<<8)|(b<<16)}
    fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
    fn wpath(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}

    #[repr(C)] #[derive(Clone,Copy)]
    struct Rect { left:i32, top:i32, right:i32, bottom:i32 }
    #[repr(C)] struct Point {x:i32,y:i32}
    #[repr(C)] struct OpenFileName{size:u32,owner:H,instance:H,filter:*const u16,custom:*mut u16,max_custom:u32,filter_index:u32,file:*mut u16,max_file:u32,file_title:*mut u16,max_title:u32,initial_dir:*const u16,title:*const u16,flags:u32,file_offset:u16,file_extension:u16,default_ext:*const u16,custom_data:isize,hook:usize,template:*const u16,reserved:*mut core::ffi::c_void,reserved_flags:u32,flags_ex:u32}
    #[repr(C)] struct TrackMouse {size:u32,flags:u32,hwnd:H,hover_time:u32}
    #[repr(C)] struct MonitorInfo{size:u32,monitor:Rect,work:Rect,flags:u32}
    #[repr(C)] struct Placement{length:u32,flags:u32,show:u32,min:Point,max:Point,normal:Rect}
    #[repr(C)] struct MinMax {reserved:Point,max_size:Point,max_pos:Point,min_track:Point,max_track:Point}
    #[repr(C)] struct DrawItem {ctype:u32,id:u32,item_id:u32,action:u32,state:u32,hwnd:H,dc:H,rect:Rect,data:usize}
    #[repr(C)] struct Vertex {x:i32,y:i32,r:u16,g:u16,b:u16,a:u16}
    #[repr(C)] struct GradientRect {upper:u32,lower:u32}
    #[repr(C)] struct Msg {hwnd:H,message:u32,wparam:W,lparam:L,time:u32,pt:Point,private:u32}
    #[repr(C)] struct Paint {dc:H,erase:i32,rect:Rect,restore:i32,update:i32,reserved:[u8;32]}
    #[repr(C)] struct WndClass {
        style:u32, proc:Option<unsafe extern "system" fn(H,u32,W,L)->L>,
        cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,
        menu:*const u16,class:*const u16
    }
    #[repr(C)] struct Memory {length:u32,load:u32,total:u64,free:u64,total_page:u64,free_page:u64,total_virtual:u64,free_virtual:u64,extended:u64}
    #[link(name="user32")] extern "system" {
        fn RegisterClassW(c:*const WndClass)->u16;
        fn CreateWindowExW(ex:u32,class:*const u16,name:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:H,menu:H,instance:H,param:*mut core::ffi::c_void)->H;
        fn DefWindowProcW(h:H,m:u32,w:W,l:L)->L;
        fn ShowWindow(h:H,n:i32)->i32;
        fn UpdateWindow(h:H)->i32;
        fn GetMessageW(m:*mut Msg,h:H,min:u32,max:u32)->i32;
        fn TranslateMessage(m:*const Msg)->i32;
        fn DispatchMessageW(m:*const Msg)->L;
        fn PostQuitMessage(code:i32);
        fn DestroyWindow(h:H)->i32;
        fn PostMessageW(h:H,msg:u32,w:W,l:L)->i32;
        fn GetClientRect(h:H,r:*mut Rect)->i32;
        fn MoveWindow(h:H,x:i32,y:i32,w:i32,height:i32,repaint:i32)->i32;
        fn SetWindowTextW(h:H,text:*const u16)->i32;
        fn GetWindowTextW(h:H,text:*mut u16,max:i32)->i32;
        fn SendMessageW(h:H,msg:u32,w:W,l:L)->L;
        fn LoadCursorW(h:H,name:*const u16)->H;
        fn LoadIconW(h:H,name:*const u16)->H;
        fn DrawIconEx(dc:H,x:i32,y:i32,icon:H,w:i32,h:i32,step:u32,brush:H,flags:u32)->i32;
        fn DrawTextW(dc:H,text:*const u16,n:i32,r:*mut Rect,flags:u32)->i32;
        fn DrawFocusRect(dc:H,r:*const Rect)->i32;
        fn EnableWindow(h:H,enable:i32)->i32;
        fn BeginPaint(h:H,p:*mut Paint)->H;
        fn EndPaint(h:H,p:*const Paint)->i32;
        fn FillRect(dc:H,r:*const Rect,b:H)->i32;
        fn InvalidateRect(h:H,r:*const Rect,erase:i32)->i32;
        fn SetTimer(h:H,id:usize,period:u32,callback:usize)->usize;
        fn KillTimer(h:H,id:usize)->i32;
        fn MessageBoxW(h:H,text:*const u16,title:*const u16,flags:u32)->i32;
        fn IsIconic(h:H)->i32;
        fn TrackMouseEvent(e:*mut TrackMouse)->i32;
        fn GetWindowLongPtrW(h:H,index:i32)->isize;
        fn SetWindowLongPtrW(h:H,index:i32,value:isize)->isize;
        fn GetWindowPlacement(h:H,p:*mut Placement)->i32;
        fn SetWindowPlacement(h:H,p:*const Placement)->i32;
        fn MonitorFromWindow(h:H,flags:u32)->H;
        fn GetMonitorInfoW(h:H,info:*mut MonitorInfo)->i32;
        fn SetWindowPos(h:H,after:H,x:i32,y:i32,w:i32,height:i32,flags:u32)->i32;
    }
    #[link(name="comdlg32")] extern "system"{
        fn GetOpenFileNameW(p:*mut OpenFileName)->i32;
        fn GetSaveFileNameW(p:*mut OpenFileName)->i32;
    }
    #[link(name="comctl32")] extern "system"{
        fn SetWindowSubclass(h:H,p:Option<unsafe extern "system" fn(H,u32,W,L,usize,usize)->L>,id:usize,data:usize)->i32;
        fn RemoveWindowSubclass(h:H,p:Option<unsafe extern "system" fn(H,u32,W,L,usize,usize)->L>,id:usize)->i32;
        fn DefSubclassProc(h:H,m:u32,w:W,l:L)->L;
    
    }
    #[link(name="gdi32")] extern "system" {
        fn CreateSolidBrush(color:u32)->H;
        fn CreatePen(style:i32,width:i32,color:u32)->H;
        fn SelectObject(dc:H,obj:H)->H;
        fn RoundRect(dc:H,l:i32,t:i32,r:i32,b:i32,w:i32,h:i32)->i32;
        fn MoveToEx(dc:H,x:i32,y:i32,old:*mut Point)->i32;
        fn LineTo(dc:H,x:i32,y:i32)->i32;
        fn SetBkMode(dc:H,mode:i32)->i32;
        fn SaveDC(dc:H)->i32;
        fn RestoreDC(dc:H,save:i32)->i32;
        fn CreateRoundRectRgn(l:i32,t:i32,r:i32,b:i32,w:i32,h:i32)->H;
        fn ExtSelectClipRgn(dc:H,r:H,mode:i32)->i32;
        fn DeleteObject(h:H)->i32;
        fn SetTextColor(dc:H,c:u32)->u32;
        fn SetBkColor(dc:H,c:u32)->u32;
        fn CreateFontW(h:i32,w:i32,esc:i32,ori:i32,weight:i32,italic:u32,underline:u32,strike:u32,charset:u32,out:u32,clip:u32,quality:u32,pitch:u32,face:*const u16)->H;
    }
    #[link(name="msimg32")] extern "system" {
        fn GradientFill(dc:H,v:*const Vertex,n:u32,mesh:*const GradientRect,count:u32,mode:u32)->i32;
    }
    #[link(name="kernel32")] extern "system" {
        fn GetModuleHandleW(name:*const u16)->H;
        fn GlobalMemoryStatusEx(m:*mut Memory)->i32;
    }
    #[link(name="shell32")] extern "system" {
        fn ShellExecuteW(hwnd:H,op:*const u16,file:*const u16,parameters:*const u16,dir:*const u16,show:i32)->H;
    }

    struct Control {h:H,id:usize,group:u8,x:i32,y:i32,w:i32,height:i32}
    enum WorkerEvent{Progress(String),Done(Result<String,String>,usize)}
    struct Request{mode:String,ram:u64,cpu:u64,capacity:u64,budget:u64,net:bool,switch:String,reset:bool,fixed:bool,path:Option<PathBuf>}
    struct App {
        hwnd:H, instance:H, controls:Vec<Control>, tab:usize, selected_hv:usize,
        bg:H, side:H, edit:H, accent:H, font:H, title_font:H,
        glass:bool, quality:usize, icon:H, animated:bool, marker:f64, from:f64, to:f64, beginning:Instant,
        lang:usize,winter:bool,snow:bool,snow_phase:u32,hover_anim:bool,hover_id:usize,hover_out:usize,hover_clock:Instant,
        wallpaper:Option<PathBuf>,guest:bool,entries:Vec<Entry>,log_limited:bool,worker:Option<Receiver<WorkerEvent>>,budget_watch:bool,auto_guest:bool,guest_tripped:bool,changes:HashMap<String,Instant>,acls:HashMap<String,Instant>,observer:Option<Observer>,full:bool,placement:Option<Placement>,style:isize,
    }
    // The pointer is accessed only on the single window/message-loop thread.
    static mut APP:*mut App=ptr::null_mut();
    fn mode(id:usize)->&'static str{match id{102=>"win10",103=>"win11",104=>"win11-21h2",_=>"native"}}
    fn tr(ru:&'static str,uk:&'static str,en:&'static str)->&'static str{unsafe{if APP.is_null(){ru}else{match (*APP).lang{1=>uk,2=>en,_=>ru}}}}
    fn name(id:usize)->&'static str{match id{102=>"Windows 10 LTSC 2019",103=>"Windows 11",104=>"Windows 11 21H2",105=>"Malware LAB",106=>tr("Настройки","Налаштування","Settings"),_=>tr("Оригинальный Sandbox","Оригінальний Sandbox","Original Sandbox")}}
    fn prefs_dir()->io::Result<PathBuf>{std::env::var_os("LOCALAPPDATA").map(|p|PathBuf::from(p).join("WindowsSandboxManagerCS")).ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"LOCALAPPDATA"))}
    fn pref(key:&str)->Option<String>{prefs_dir().ok().and_then(|p|fs::read_to_string(p.join(key)).ok()).map(|s|s.trim().to_owned())}
    fn store_pref(key:&str,value:&str)->io::Result<()>{let p=prefs_dir()?;fs::create_dir_all(&p)?;fs::write(p.join(key),value)}
    fn flag(key:&str,default:bool)->bool{pref(key).map(|p|p!="off").unwrap_or(default)}
    fn load_glass()->(bool,usize){
        let value=prefs_dir().ok().and_then(|p|fs::read_to_string(p.join("glass.txt")).ok()).unwrap_or_default();
        if let Some((on,level))=value.trim().split_once(':'){
            if let Ok(n)=level.parse::<usize>(){if n<=2&&(on=="on"||on=="off"){return (on=="on",n);}}
        }
        (true,1)
    }
    fn store_glass(on:bool,level:usize)->io::Result<()>{
        let p=prefs_dir()?;fs::create_dir_all(&p)?;fs::write(p.join("glass.txt"),format!("{}:{}",if on{"on"}else{"off"},level))
    }
    fn quality_name(n:usize)->&'static str{match n{0=>tr("Лёгкий","Легкий","Light"),2=>tr("Красивый","Красивий","Beautiful"),_=>tr("Нормальный","Нормальний","Normal")}}
    fn memory()->io::Result<Memory>{
        let mut m:Memory=unsafe{mem::zeroed()};m.length=mem::size_of::<Memory>() as u32;
        if unsafe{GlobalMemoryStatusEx(&mut m)}==0{Err(io::Error::last_os_error())}else{Ok(m)}
    }
    unsafe fn message(h:H,s:&str){MessageBoxW(h,wide(s).as_ptr(),wide("Windows Sandbox Manager — Rust").as_ptr(),0x30);}
    unsafe fn get(id:usize)->H{
        if APP.is_null(){return 0;}
        (&(*APP).controls).iter().find(|c|c.id==id).map(|c|c.h).unwrap_or(0)
    }
    unsafe fn text(id:usize,t:&str){let h=get(id);if h!=0{SetWindowTextW(h,wide(t).as_ptr());}}
    unsafe fn checked(id:usize)->bool{let h=get(id);h!=0&&SendMessageW(h,BM_GETCHECK,0,0)==1}
    unsafe fn launch(h:H,file:&Path,params:&str)->io::Result<()>{
        let p=wpath(file);let a=wide(params);
        let result=ShellExecuteW(h,wide("open").as_ptr(),p.as_ptr(),a.as_ptr(),ptr::null(),1);
        if result<=32{Err(io::Error::new(io::ErrorKind::Other,format!("ShellExecute: {result}")))}else{Ok(())}
    }
    unsafe fn input(id:usize)->String{
        let mut val=vec![0u16;32768];let n=GetWindowTextW(get(id),val.as_mut_ptr(),val.len() as i32);
        String::from_utf16_lossy(&val[..n.max(0) as usize])
    }
    unsafe fn refresh_memory(){
        if let Ok(m)=memory(){
            text(HOST,&format!("{}: {:.1} GiB RAM • {:.1} GiB {} • {} CPU",tr("Хост","Хост","Host"),m.total as f64/1073741824.0,m.free as f64/1073741824.0,tr("свободно","вільно","free"),std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1)));
        }
    }
    unsafe fn ram_limit()->io::Result<u64>{
        let ram:u64=input(RAM).trim().parse().map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,tr("Введите ОЗУ в МБ","Введіть ОЗП у МБ","Enter RAM in MB")))?;
        let m=memory()?;let total=m.total/1048576;let free=m.free/1048576;
        if ram<2048||ram>total.saturating_sub(1024)||ram>free.saturating_sub(512){return Err(io::Error::new(io::ErrorKind::InvalidInput,tr("Недостаточно доступной ОЗУ; оставьте резерв хосту.","Недостатньо доступної ОЗП; залиште резерв хосту.","Insufficient free RAM; leave a reserve for the host.")));}
        Ok(ram)
    }
    fn sandbox_available()->io::Result<()>{
        let root=std::env::var_os("SystemRoot").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"SystemRoot"))?;
        if !PathBuf::from(root).join("System32").join("WindowsSandbox.exe").is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,tr("Включите компонент Windows Sandbox.","Увімкніть компонент Windows Sandbox.","Enable the Windows Sandbox feature.")));}
        Ok(())
    }
    unsafe fn launch_native(h:H)->io::Result<()>{
        sandbox_available()?;let ram=ram_limit()?;
        let config=format!("<Configuration><MemoryInMB>{ram}</MemoryInMB><Networking>{}</Networking><VideoInput>{}</VideoInput><AudioInput>{}</AudioInput><ClipboardRedirection>{}</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection></Configuration>",
            if checked(NET){"Default"}else{"Disable"},if checked(CAM){"Enable"}else{"Disable"},if checked(MIC){"Enable"}else{"Disable"},if checked(CLIP){"Enable"}else{"Disable"});
        let dir=prefs_dir()?;fs::create_dir_all(&dir)?;let label=input(VOL_LABEL);let label=label.trim();
        let file=if (*APP).wallpaper.is_some()||!label.is_empty(){appearance::prepare(&dir,config,(*APP).wallpaper.as_deref(),label).map_err(|e|io::Error::new(io::ErrorKind::Other,e))?}else{let file=dir.join("RustOriginalSandbox.wsb");fs::write(&file,config)?;file};
        launch(h,&file,"")
    }
    unsafe fn launch_lab(h:H)->io::Result<()>{
        sandbox_available()?;let ram=ram_limit()?;
        if MessageBoxW(h,wide(tr("Откроется Sandbox LAB: сеть, камера, микрофон, vGPU и буфер обмена выключены. Только папка с наблюдателем доступна для чтения. Журнал исчезнет при закрытии гостя. Продолжить?","Відкриється Sandbox LAB: мережа, камера, мікрофон, vGPU та буфер обміну вимкнені. Лише папка зі спостерігачем доступна для читання. Журнал зникне при закритті гостя. Продовжити?","Sandbox LAB disables networking, camera, microphone, vGPU and clipboard. Only the observer folder is mapped read-only. Guest logs are discarded on close. Continue?")).as_ptr(),wide("Malware LAB").as_ptr(),0x124)!=6{return Ok(());}
        let root=prefs_dir()?.join("RustLab");fs::create_dir_all(&root)?;
        for parent in root.ancestors(){if fs::symlink_metadata(parent)?.file_attributes()&0x400!=0{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Reparse point in observer folder"));}}
        let id=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir=root.join(format!("session-{}-{id}",std::process::id()));fs::create_dir(&dir)?;
        let share=dir.join("observer");fs::create_dir(&share)?;
        fs::copy(std::env::current_exe()?,share.join("Observer.exe"))?;
        let file=dir.join("RustLab.wsb");fs::write(&file,lab::config(ram,&share))?;
        launch(h,&file,"")
    }
    unsafe fn choose_file(h:H,save:bool)->Option<PathBuf>{choose_file_filter(h,save,"WSM LAB TSV\0*.tsv\0All files\0*.*\0\0")}
    unsafe fn choose_file_filter(h:H,save:bool,filter:&str)->Option<PathBuf>{
        let filter:Vec<u16>=filter.encode_utf16().collect();
        let mut filename=[0u16;4096];if save{let tmp=wide("wsm-lab.tsv");filename[..tmp.len()].copy_from_slice(&tmp);}
        let ext=wide("tsv");let mut d:OpenFileName=mem::zeroed();d.size=mem::size_of::<OpenFileName>() as u32;d.owner=h;d.filter=filter.as_ptr();d.file=filename.as_mut_ptr();d.max_file=filename.len() as u32;d.default_ext=ext.as_ptr();d.flags=0x800|0x80000|if save{0x2}else{0x1000};
        let ok=if save{GetSaveFileNameW(&mut d)}else{GetOpenFileNameW(&mut d)};
        if ok==0{return None;}let n=filename.iter().position(|&c|c==0).unwrap_or(filename.len());Some(PathBuf::from(OsString::from_wide(&filename[..n])))
    }
    unsafe fn log_add(row:Entry){
        if (*APP).entries.len()>=lab::MAX_ROWS{(*APP).log_limited=true;return;}
        let display=wide(&row.display());SendMessageW(get(LAB_LIST),LB_ADDSTRING,0,display.as_ptr() as L);
        (*APP).entries.push(row);
    }
    unsafe fn import_log(h:H)->io::Result<()>{
        if let Some(path)=choose_file(h,false){let rows=lab::load(&path)?;SendMessageW(get(LAB_LIST),LB_RESETCONTENT,0,0);(*APP).entries.clear();(*APP).log_limited=false;for row in rows{log_add(row);}log_status(false);}
        Ok(())
    }
    unsafe fn log_status(running:bool){
        let count=(*APP).entries.len();text(LAB_STATUS,&format!("{}: {} / {} • {}",tr("Записей","Записів","Records"),count,lab::MAX_ROWS,if (*APP).log_limited{tr("Лимит: события пропущены","Ліміт: події пропущено","Limit: events omitted")}else if running{tr("Наблюдение","Спостереження","Watching")}else{tr("Остановлено","Зупинено","Stopped")}));
        if (*APP).guest{EnableWindow(get(G_START),(!running) as i32);EnableWindow(get(G_STOP),running as i32);EnableWindow(get(G_FOLDER),(!running) as i32);EnableWindow(get(G_AUTO),(!running) as i32);}
    }
    unsafe fn drain_observer(){
        let mut rows=Vec::new();let mut dropped=0;
        if let Some(obs)=(*APP).observer.as_ref(){
            for _ in 0..512{match obs.rx.try_recv(){Ok(r)=>rows.push(r),Err(_)=>break,}}
            dropped=obs.dropped.swap(0,Ordering::Relaxed);
        }
        for row in rows{
            if (*APP).auto_guest&&!(*APP).guest_tripped{
                let now=Instant::now();
                let map=if row.kind=="ACL"{&mut (*APP).acls}else{&mut (*APP).changes};
                map.retain(|_,t|now.duration_since(*t).as_secs()<5);map.insert(row.path.clone(),now);
                if row.kind=="WARNING"||(*APP).acls.len()>=20||(*APP).changes.len()>=100{(*APP).guest_tripped=true;}
            }
            log_add(row);
        }
        if dropped>0&&(*APP).auto_guest{(*APP).guest_tripped=true;}
        if (*APP).auto_guest&&(*APP).guest_tripped{
            (*APP).auto_guest=false;log_add(Entry::new("WARNING","Mass changes or notification loss: requesting guest shutdown",""));
            // Only after explicit opt-in and Microsoft VM detection. This is a
            // guest-local best-effort action, not a trusted host kill switch.
            if let Ok(exe)=hyper::sys("shutdown.exe"){
                use std::os::windows::process::CommandExt;
                let r=std::process::Command::new(exe).args(["/s","/t","0","/f"]).creation_flags(0x08000000).spawn();
                if let Err(e)=r{log_add(Entry::new("WARNING",&format!("Guest shutdown request failed: {e}"),""));}
            }
        }
        if dropped>0{log_add(Entry::new("WARNING",&format!("{}: {dropped}",tr("Пропущено событий","Пропущено подій","Dropped events")),""));}
        log_status((*APP).observer.is_some());
    }
    unsafe fn guest_start(h:H)->io::Result<()>{
        if !(*APP).guest||(*APP).observer.is_some(){return Ok(());}
        if MessageBoxW(h,wide(tr("Следите только за выбранной папкой гостя. Журнал — уведомления, не доказательство отсутствия угроз. Начать?","Спостерігайте лише за вибраною папкою гостя. Журнал — сповіщення, не доказ відсутності загроз. Почати?","Monitor only the chosen guest directory. Notifications are not proof that the environment is clean. Start?")).as_ptr(),wide("Guest observer").as_ptr(),0x124)!=6{return Ok(());}
        let folder=PathBuf::from(input(G_FOLDER));
        (*APP).auto_guest=false;(*APP).guest_tripped=false;(*APP).changes.clear();(*APP).acls.clear();
        if checked(G_AUTO){
            let verify=(||->Result<bool,String>{let _com=wmi::Apartment::init()?;let scope=wmi::Scope::connect(r"root\cimv2")?;let machine=scope.one("Win32_ComputerSystem")?;Ok(machine.text("Manufacturer")?.eq_ignore_ascii_case("Microsoft Corporation")&&machine.text("Model")?.eq_ignore_ascii_case("Virtual Machine"))})();
            if verify!=Ok(true){return Err(io::Error::new(io::ErrorKind::Other,"Guest VM could not be confirmed. Auto-off not armed."))}
            if MessageBoxW(h,wide("ARM GUEST SHUTDOWN? This shuts down the current Windows instance if 100 distinct file changes or 20 ACL events occur in 5 seconds, or events are lost. False positives are possible. Never arm on your host.").as_ptr(),wide("Malware LAB").as_ptr(),0x124)!=6{return Ok(());}
            (*APP).auto_guest=true;
        }
        let obs=Observer::start(&folder)?;
        (*APP).entries.clear();(*APP).log_limited=false;SendMessageW(get(LAB_LIST),LB_RESETCONTENT,0,0);(*APP).observer=Some(obs);SetTimer(h,2,200,0);log_status(true);Ok(())
    }
    unsafe fn guest_stop(h:H){
        (*APP).auto_guest=false;if let Some(obs)=(*APP).observer.as_mut(){obs.stop();}drain_observer();(*APP).observer=None;KillTimer(h,2);log_status(false);
    }
    unsafe fn hv_numbers(id:usize,min:u64,max:u64)->Result<u64,String>{let n=input(id).trim().parse::<u64>().map_err(|_|"Enter a valid number".to_owned())?;if n<min||n>max{return Err(format!("Value must be {min}..{max}"))}Ok(n)}
    unsafe fn hv_request(id:usize,h:H)->Result<Option<Request>,String>{
        let t=if (*APP).tab==105{(*APP).selected_hv}else{(*APP).tab};let mode=mode(t).to_owned();
        let resource=matches!(id,GO_BACKEND|GO_LAB|HV_IMPORT|HV_MEDIA|HV_GET);
        let (ram,cpu,capacity,budget)=if resource{
            let m=memory().map_err(hyper::err)?;
            let ram=hv_numbers(HV_RAM,if t==102{2048}else{4096},(m.total/1048576).saturating_sub(1024))?;
            if ram>(m.free/1048576).saturating_sub(512){return Err("Insufficient free RAM (512 MiB reserved for host)".into())}
            let cpu=hv_numbers(HV_CPU,if t==102{1}else{2},std::thread::available_parallelism().map(|n|n.get() as u64).unwrap_or(1))?;
            let capacity=hv_numbers(HV_CAP,if t==102{32}else{64},2048)?*GB;let budget=hv_numbers(HV_BUD,0,16384)?*GB;
            if checked(HV_FIXED)&&budget>0&&budget<capacity+ram*1048576+2*GB{return Err("Fixed disk budget must include capacity + RAM + 2 GiB".into())}(ram,cpu,capacity,budget)
        }else{(2048,2,40*GB,0)};
        let file_filter=if id==HV_IMPORT{"VHDX (*.vhdx)\0*.vhdx\0\0"}else{"Windows media (*.iso;*.wim;*.esd)\0*.iso;*.wim;*.esd\0\0"};
        let path=if matches!(id,HV_IMPORT|HV_MEDIA){match choose_file_filter(h,false,file_filter){Some(p)=>Some(p),None=>return Ok(None)}}else{None};
        if matches!(id,HV_EMERGENCY|LAB_EMERGENCY|HV_RESTORE|GO_LAB|HV_READY|HV_GET|HV_COMPACT){
            let prompt=match id{
                HV_EMERGENCY|LAB_EMERGENCY=>tr("Аварийно выключить только выбранную VM? Несохранённые данные гостя будут потеряны.","Аварійно вимкнути лише вибрану VM? Незбережені дані буде втрачено.","Power off only the selected VM? Unsaved guest data will be lost."),
                HV_RESTORE=>tr("Восстановить собственную контрольную точку? Изменения сеанса будут удалены.","Відновити власну контрольну точку? Зміни сеансу буде видалено.","Restore the owned checkpoint? Session changes will be discarded."),
                GO_LAB=>tr("Защищённый LAB: сеть и перенаправления отключены, отдельный слой записи. Изоляция не абсолютна. Продолжить?","Захищений LAB: мережу й перенаправлення вимкнено, окремий шар запису. Ізоляція не абсолютна. Продовжити?","Protected LAB: network and redirection disabled, separate write layer. Isolation is not absolute. Continue?"),
                HV_READY=>tr("Windows настроена и виртуальная машина выключена?","Windows налаштована та VM вимкнена?","Windows setup complete and VM powered off?"),
                HV_GET=>tr("Загрузить официальный ISO Microsoft и подготовить VHDX? Архивные ссылки могут не работать. Нужен временный запас диска.","Завантажити офіційний ISO Microsoft та підготувати VHDX? Архівні посилання можуть не працювати.","Download Microsoft ISO and create VHDX? Historical links may be unavailable; temporary free space is needed."),
                _=>tr("Уплотнить собственный выключенный динамический VHDX?","Ущільнити власний вимкнений динамічний VHDX?","Compact the owned offline dynamic VHDX?")};
            if MessageBoxW(h,wide(prompt).as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)!=6{return Ok(None);}
        }
        Ok(Some(Request{mode,ram,cpu,capacity,budget,net:checked(HV_NET),switch:input(HV_SWITCH),reset:checked(HV_RESET),fixed:checked(HV_FIXED),path}))
    }
    unsafe fn set_busy(busy:bool){for id in [GO_BACKEND,GO_LAB,HV_IMPORT,HV_MEDIA,HV_GET,HV_READY,HV_STOP,HV_EMERGENCY,LAB_EMERGENCY,HV_COMPACT,HV_RESTORE,HV_REFRESH]{EnableWindow(get(id),(!busy) as i32);} }
    unsafe fn start_worker(h:H,id:usize)->Result<(),String>{
        if (*APP).worker.is_some(){return Err("A VM operation is already in progress".into())}
        let req=match hv_request(id,h)?{Some(x)=>x,None=>return Ok(())};let (tx,rx)=mpsc::channel();
        (*APP).worker=Some(rx);set_busy(true);text(HV_STATE,"Working…");text(LAB_STATUS,"Hyper-V: working…");SetTimer(h,5,100,0);
        std::thread::spawn(move||{let progress=|s:String|{let _=tx.send(WorkerEvent::Progress(s));};
            let res=(||->Result<String,String>{
                let _lock=hyper::lock()?;let _com=wmi::Apartment::init()?;let hv=Hv::new()?;
                if matches!(id,HV_IMPORT|HV_MEDIA|HV_GET){
                    let folder=hyper::folder(&req.mode)?;
                    let result=(||->Result<Profile,String>{
                        if id==HV_IMPORT{media::import(&hv,&req.mode,folder.clone(),req.path.ok_or("Missing VHDX")?,req.budget,req.ram,req.cpu)}
                        else if id==HV_MEDIA{media::deploy(&hv,&req.mode,folder.clone(),&req.path.ok_or("Missing media")?,req.capacity,req.budget,req.fixed,req.ram,req.cpu,&progress)}
                        else{let iso=download::get(&req.mode,&folder,&progress)?;let p=media::deploy(&hv,&req.mode,folder.clone(),&iso,req.capacity,req.budget,req.fixed,req.ram,req.cpu,&progress)?;std::fs::remove_file(iso).map_err(hyper::err)?;Ok(p)}
                    })();
                    let p=result.map_err(|e|format!("{e} | New files/logs: {}",folder.display()))?;
                    return Ok(format!("{}: VHDX ready. Start, finish guest setup, power off, then mark ready.",p.name()))
                }
                let mut p=Profile::load(&req.mode)?;
                match id{
                    GO_BACKEND|GO_LAB=>{progress("Validating VM, resources and isolation…".into());hv.start(&mut p,req.ram,req.cpu,req.net,&req.switch,req.reset,id==GO_LAB,req.budget)?;Ok("VM start requested; VMConnect opened".into())},
                    HV_READY=>{if !hv.off(&p)?||p.maintenance||p.lab{return Err("VM not safely powered off".into())}p.ready=true;p.save()?;Ok("Profile marked ready after user confirmation".into())},
                    HV_STOP=>{hv.stop(&p,false)?;Ok("Guest shutdown requested".into())},
                    HV_EMERGENCY|LAB_EMERGENCY=>{hv.stop(&p,true)?;Ok("Emergency power off confirmed".into())},
                    HV_RESTORE=>{hv.reset(&mut p)?;Ok("Checkpoint restore completed".into())},
                    HV_COMPACT=>{let before=p.used()?;hv.compact(&mut p)?;Ok(format!("Compaction {:.2} → {:.2} GiB",before as f64/GB as f64,p.used()? as f64/GB as f64))},
                    HV_REFRESH=>Ok(format!("{} • {} • {:.1} GiB / {:.1} GiB capacity",if hv.off(&p)?{"Off"}else{"Active"},if p.ready{"Ready"}else{"Setup required"},p.used()? as f64/GB as f64,p.capacity as f64/GB as f64)),
                    _=>Err("Unknown operation".into())
                }
            })();
            let _=tx.send(WorkerEvent::Done(res,id));
        });Ok(())
    }
    unsafe fn worker_poll(h:H){let mut events=Vec::new();if let Some(rx)=(*APP).worker.as_ref(){while let Ok(e)=rx.try_recv(){events.push(e);}}
        for event in events{match event{
            WorkerEvent::Progress(s)=>{text(HV_STATE,&s);text(LAB_STATUS,&s);},
            WorkerEvent::Done(res,origin)=>{(*APP).worker=None;KillTimer(h,5);set_busy(false);match res{Ok(s)=>{if !s.is_empty(){text(HV_STATE,&s);text(LAB_STATUS,&s);}},Err(e)=>{text(HV_STATE,&e);text(LAB_STATUS,&e);if origin!=0{message(h,&e);}else{KillTimer(h,6);(*APP).budget_watch=false;message(h,&format!("Disk budget monitoring stopped: {e}"));}}}if matches!(origin,GO_BACKEND|GO_LAB)&&!(*APP).budget_watch{(*APP).budget_watch=true;SetTimer(h,6,5000,0);}}
        }}
    }
    unsafe fn budget_poll(h:H){
        if (*APP).worker.is_some(){return;}let folder=match hyper::root(){Ok(p)=>p,Err(_)=>return};if !folder.exists(){KillTimer(h,6);(*APP).budget_watch=false;return;}
        // Check in a background worker, only after explicit VM work; leave cold start untouched.
        let (tx,rx)=mpsc::channel();(*APP).worker=Some(rx);set_busy(true);SetTimer(h,5,100,0);
        std::thread::spawn(move||{let result=(||->Result<String,String>{let _lock=hyper::lock()?;let _com=wmi::Apartment::init()?;let hv=Hv::new()?;for mode in ["win10","win11","win11-21h2"]{let p=match Profile::load(mode){Ok(p)=>p,Err(_)=>continue};if p.budget!=0&&!hv.off(&p)?&&hyper::budget(p.used()?,p.budget).is_err(){hv.stop(&p,p.lab)?;return Ok(format!("Host budget threshold: shutdown requested for {mode}"));}}Ok(String::new())})();let _=tx.send(WorkerEvent::Done(result,0));});
    }
    unsafe fn add(class:&str,label:&str,id:usize,group:u8,style:u32,x:i32,y:i32,w:i32,height:i32){
        let hwnd=(*APP).hwnd;let instance=(*APP).instance;
        let h=CreateWindowExW(0,wide(class).as_ptr(),wide(label).as_ptr(),WS_CHILD|WS_VISIBLE|style,x,y,w,height,hwnd,id as H,instance,ptr::null_mut());
        if h!=0{
            if class=="BUTTON"&&style&0xf==OWNER{SetWindowSubclass(h,Some(button_proc),id,0);}
            let font=if id==TITLE{(*APP).title_font}else{(*APP).font};
            SendMessageW(h,WM_SETFONT,font as W,1);
            (&mut (*APP).controls).push(Control{h,id,group,x,y,w,height});
        }
    }
    unsafe fn initialise(){
        for i in 0..6{add("BUTTON",name(TAB_FIRST+i),TAB_FIRST+i,ALL,WS_TABSTOP|OWNER,18,110+i as i32*65,230,52);}
        add("STATIC","Sandbox Manager",250,ALL|GUEST,0,76,23,179,31);
        add("STATIC","v3.0 • Rust",251,ALL|GUEST,0,76,55,177,27);
        add("STATIC","",HOST,ALL|GUEST,0,286,29,540,33);
        add("BUTTON","",MEM_REFRESH,ALL,WS_TABSTOP|OWNER,830,25,138,35);
        add("STATIC","",TITLE,ALL|GUEST,0,286,85,682,50);
        add("STATIC","",INFO,ALL|GUEST,0,286,146,682,64);
        add("STATIC","",252,NATIVE,0,286,258,250,35);
        add("EDIT","2048",RAM,NATIVE,WS_TABSTOP|WS_BORDER|0x2000,560,255,170,34);
        add("BUTTON","",NET,NATIVE,3|WS_TABSTOP,286,319,250,35);
        add("BUTTON","",CAM,NATIVE,3|WS_TABSTOP,555,319,250,35);
        add("BUTTON","",MIC,NATIVE,3|WS_TABSTOP,286,369,250,35);
        add("BUTTON","",CLIP,NATIVE,3|WS_TABSTOP,555,369,250,35);
        SendMessageW(get(NET),BM_SETCHECK,1,0);
        add("BUTTON","",GO_NATIVE,NATIVE,WS_TABSTOP|OWNER,286,532,460,48);
        add("STATIC","",254,NATIVE,0,286,586,682,50);
        add("BUTTON","",WALL,NATIVE,WS_TABSTOP|OWNER,286,412,250,33);add("BUTTON","",WALL_CLEAR,NATIVE,WS_TABSTOP|OWNER,544,412,185,33);
        add("STATIC","",WALL_NAME,NATIVE,0,738,413,230,33);
        add("STATIC","",289,NATIVE,0,286,463,225,30);add("EDIT","",VOL_LABEL,NATIVE,WS_TABSTOP|WS_BORDER,518,460,450,35);
        add("STATIC","",281,HYPER,0,286,213,115,24);add("EDIT","4096",HV_RAM,HYPER,WS_TABSTOP|WS_BORDER|0x2000,405,211,100,29);
        add("STATIC","vCPU",282,HYPER,0,526,213,60,24);add("EDIT","2",HV_CPU,HYPER,WS_TABSTOP|WS_BORDER|0x2000,589,211,65,29);
        add("STATIC","",283,HYPER,0,671,213,190,24);add("EDIT","40",HV_CAP,HYPER,WS_TABSTOP|WS_BORDER|0x2000,871,211,97,29);
        add("STATIC","",284,HYPER,0,286,253,195,24);add("EDIT","0",HV_BUD,HYPER,WS_TABSTOP|WS_BORDER|0x2000,485,251,100,29);
        add("BUTTON","",HV_FIXED,HYPER,WS_TABSTOP|3,605,251,360,30);
        add("BUTTON","",HV_NET,HYPER,WS_TABSTOP|3,286,292,160,30);add("EDIT","Default Switch",HV_SWITCH,HYPER,WS_TABSTOP|WS_BORDER,450,292,518,30);
        add("BUTTON","",HV_RESET,HYPER,WS_TABSTOP|3,286,331,680,30);
        SendMessageW(get(HV_RESET),BM_SETCHECK,1,0);
        add("STATIC","",HV_STATE,HYPER,0,286,367,682,53);
        for (id,x,y,w) in [(GO_BACKEND,286,423,330),(HV_STOP,626,423,342),(HV_GET,286,469,218),(HV_IMPORT,514,469,218),(HV_MEDIA,742,469,226),(HV_READY,286,515,218),(HV_RESTORE,514,515,218),(HV_COMPACT,742,515,226),(HV_EMERGENCY,286,561,218),(HV_MANAGER,514,561,218),(HV_REFRESH,742,561,226)]{add("BUTTON","",id,HYPER,WS_TABSTOP|OWNER,x,y,w,40);}

        add("BUTTON","",LAB_NATIVE,LAB,WS_TABSTOP|OWNER,286,248,316,44);
        add("BUTTON","",GO_LAB,LAB,WS_TABSTOP|OWNER,610,248,358,44);
        add("BUTTON","",LAB_IMPORT,LAB,WS_TABSTOP|OWNER,286,301,316,42);
        add("BUTTON","",LAB_EMERGENCY,LAB,WS_TABSTOP|OWNER,610,301,358,42);
        let folder=std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p|p.join("Desktop").to_string_lossy().into_owned()).unwrap_or_default();
        add("EDIT",&folder,G_FOLDER,GUEST,WS_TABSTOP|WS_BORDER,286,240,682,35);
        add("BUTTON","",G_START,GUEST,WS_TABSTOP|OWNER,286,288,220,42);
        add("BUTTON","",G_STOP,GUEST,WS_TABSTOP|OWNER,516,288,220,42);
        add("BUTTON","",G_SAVE,GUEST,WS_TABSTOP|OWNER,746,288,222,42);
        add("BUTTON","Auto-off (guest only)",G_AUTO,GUEST,WS_TABSTOP|3,286,330,682,24);
        add("STATIC","",LAB_STATUS,LAB|GUEST,0,286,353,682,29);
        add("LISTBOX","",LAB_LIST,LAB|GUEST,WS_TABSTOP|WS_BORDER|WS_VSCROLL|WS_HSCROLL|0x100,286,389,682,235);
        SendMessageW(get(LAB_LIST),LB_SETHORIZONTALEXTENT,2600,0);
        add("BUTTON","Русский",LANG_RU,SETTINGS,WS_TABSTOP|OWNER,286,238,209,42);
        add("BUTTON","Українська",LANG_UK,SETTINGS,WS_TABSTOP|OWNER,505,238,209,42);
        add("BUTTON","English",LANG_EN,SETTINGS,WS_TABSTOP|OWNER,724,238,209,42);
        add("BUTTON","",GLASS,SETTINGS,WS_TABSTOP|3,286,288,650,30);
        add("STATIC","",QUALITY,SETTINGS,0,286,322,650,24);
        for i in 0..3{add("BUTTON",quality_name(i),LIGHT+i,SETTINGS,WS_TABSTOP|OWNER,286+219*i as i32,352,209,42);}
        add("BUTTON","",ANIM,SETTINGS,WS_TABSTOP|3,286,409,315,32);
        add("BUTTON","",HOVER,SETTINGS,WS_TABSTOP|3,610,409,345,32);
        add("BUTTON","",WINTER,SETTINGS,WS_TABSTOP|3,286,449,315,32);
        add("BUTTON","",SNOW,SETTINGS,WS_TABSTOP|3,610,449,345,32);
        add("BUTTON","",PREVIEW,SETTINGS,OWNER,286,500,650,65);EnableWindow(get(PREVIEW),0);
        add("BUTTON","F11",FULL,ALL|GUEST,WS_TABSTOP|OWNER,18,608,230,33);
        for (id,on) in [(GLASS,(*APP).glass),(ANIM,(*APP).animated),(HOVER,(*APP).hover_anim),(WINTER,(*APP).winter),(SNOW,(*APP).snow)]{SendMessageW(get(id),BM_SETCHECK,on as W,0);}
        refresh_memory();update_view();log_status(false);update_snow();
    }
    unsafe fn refresh_labels(){
        for i in 0..6{text(TAB_FIRST+i,name(TAB_FIRST+i));}
        for (id,label) in [
            (MEM_REFRESH,tr("Обновить","Оновити","Refresh")),(252,tr("Оперативная память, МБ","Оперативна пам’ять, МБ","Memory, MB")),
            (NET,tr("Интернет","Інтернет","Internet")),(CAM,tr("Камера","Камера","Camera")),(MIC,tr("Микрофон","Мікрофон","Microphone")),(CLIP,tr("Буфер обмена","Буфер обміну","Clipboard")),
            (GO_NATIVE,tr("Запустить Windows Sandbox","Запустити Windows Sandbox","Start Windows Sandbox")),(GO_BACKEND,tr("Запуск Hyper-V","Запуск Hyper-V","Start Hyper-V")),
            (LAB_NATIVE,tr("Запустить Sandbox LAB","Запустити Sandbox LAB","Start Sandbox LAB")),(GO_LAB,tr("Защищённый Hyper-V","Захищений Hyper-V","Protected Hyper-V")),(LAB_IMPORT,tr("Импорт журнала TSV","Імпорт журналу TSV","Import TSV log")),
            (G_AUTO,tr("Автовыключение гостя при массовых изменениях","Автовимкнення гостя при масових змінах","Guest auto-off on mass changes")),(G_START,tr("Начать наблюдение","Почати спостереження","Start watching")),(G_STOP,tr("Остановить","Зупинити","Stop")),(G_SAVE,tr("Сохранить TSV","Зберегти TSV","Save TSV")),
            (GLASS,tr("Стиль Liquid Glass","Стиль Liquid Glass","Liquid Glass style")),(QUALITY,tr("Качество стекла","Якість скла","Glass quality")),
            (ANIM,tr("Анимации вкладок","Анімації вкладок","Tab animations")),(HOVER,tr("Плавное наведение","Плавне наведення","Hover animations")),
            (WINTER,tr("Зимняя тема","Зимова тема","Winter theme")),(SNOW,tr("Анимация снега","Анімація снігу","Falling snow")),
            (WALL,tr("Выбрать обои…","Обрати шпалери…","Choose wallpaper…")),(WALL_CLEAR,tr("Стандартные","Стандартні","Default")),(289,tr("Метка диска C:","Мітка диска C:","C: volume label")),
            (254,tr("Версия гостя зависит от хоста; CPU и диск управляются самим Sandbox.","Версія гостя залежить від хоста; CPU та диск керуються Sandbox.","Guest OS matches the host; Sandbox controls CPU and disk.")),
            (281,tr("ОЗУ, МБ","ОЗП, МБ","RAM, MB")),(283,tr("Ёмкость, ГиБ","Ємність, ГіБ","Capacity, GiB")),(284,tr("Бюджет, ГиБ (0=нет)","Бюджет, ГіБ (0=ні)","Host budget, GiB (0=off)")),
            (HV_FIXED,tr("Фиксированный VHDX","Фіксований VHDX","Fixed VHDX")),(HV_NET,tr("Интернет","Інтернет","Network")),(HV_RESET,tr("Сброс изменений при следующем запуске","Скидання змін при наступному запуску","Reset session changes on next start")),
            (HV_IMPORT,tr("Импорт VHDX","Імпорт VHDX","Import VHDX")),(HV_MEDIA,tr("Из ISO/WIM/ESD","З ISO/WIM/ESD","From ISO/WIM/ESD")),(HV_GET,tr("Получить ISO → VHDX","Отримати ISO → VHDX","Get ISO → VHDX")),(HV_READY,tr("Настройка завершена","Налаштування завершено","Setup complete")),
            (HV_RESTORE,tr("Сброс сеанса","Скинути сеанс","Reset session")),(HV_COMPACT,tr("Сжать VHDX","Стиснути VHDX","Compact VHDX")),(HV_STOP,tr("Выключить VM","Вимкнути VM","Shut down VM")),(HV_EMERGENCY,tr("Срочное выключение","Термінове вимкнення","Emergency power off")),(LAB_EMERGENCY,tr("Срочное выключение","Термінове вимкнення","Emergency power off")),(HV_MANAGER,tr("Hyper-V Manager","Hyper-V Manager","Hyper-V Manager")),(HV_REFRESH,tr("Обновить статус","Оновити статус","Refresh status")),
        ]{text(id,label);}
        for i in 0..3{text(LIGHT+i,quality_name(i));}
        EnableWindow(get(SNOW),(*APP).winter as i32);
    }
    unsafe fn layout(h:H){
        if APP.is_null(){return;}
        let mut r=Rect{left:0,top:0,right:0,bottom:0};GetClientRect(h,&mut r);
        let sx=(r.right.max(1) as f64/1000.0).max(0.65);let sy=(r.bottom.max(1) as f64/650.0).max(0.65);
        for c in &(*APP).controls{
            MoveWindow(c.h,(c.x as f64*sx) as i32,(c.y as f64*sy) as i32,(c.w as f64*sx) as i32,(c.height as f64*sy) as i32,1);
        }
        InvalidateRect(h,ptr::null(),0);
    }
    unsafe fn update_view(){
        let tab=(*APP).tab;let group=if (*APP).guest{GUEST}else if tab==101{NATIVE}else if tab==105{LAB}else if tab==106{SETTINGS}else{HYPER};
        refresh_labels();text(TITLE,if group==GUEST{"Malware LAB • Guest observer"}else{name(tab)});
        text(INFO,match group{
            NATIVE=>tr("Настройте память и устройства перед запуском оригинального Sandbox.","Налаштуйте пам’ять і пристрої перед запуском Sandbox.","Configure RAM and device redirection before launching the original Sandbox."),
            SETTINGS=>tr("Язык, стекло и анимации сохраняются. Настоящего размытия нет.","Мова, скло та анімації зберігаються. Справжнього розмиття немає.","Language, glass and animation preferences are saved. No desktop blur."),
            LAB=>tr("Sandbox LAB и защищённый Hyper-V. Настройте выбранную VM слева. Журнал гостя не является гарантией безопасности.","Sandbox LAB і захищений Hyper-V. Спершу налаштуйте вибрану VM.","Sandbox LAB and protected Hyper-V. Configure the selected VM first. Guest logs do not guarantee safety."),
            GUEST=>tr("Выберите папку в госте. Журнал не определяет вирусы. Автоотключение гостя — опционально, возможны пропуски.","Виберіть папку в гості. Журнал не визначає віруси та не вимикає VM. Можливі пропуски.","Choose a guest folder. Notifications do not detect malware. Optional guest-only shutdown is best effort."),
            _=>tr("Hyper-V: запуск от администратора. Только базовый сеанс (камера, микрофон, буфер отключены). Бюджет — порог, не квота.","Hyper-V: запуск від адміністратора. Лише базовий сеанс. Бюджет — поріг, не квота.","Hyper-V: administrator required. Basic session only, no device redirection. Budget is monitored, not a hard quota."),
        });
        for i in LIGHT..=BEAUTIFUL{EnableWindow(get(i),(*APP).glass as i32);}
        text(PREVIEW,&format!("{} • {}",if (*APP).glass{"Liquid Glass"}else{tr("Обычный стиль","Звичайний стиль","Classic")},if (*APP).glass{quality_name((*APP).quality)}else{tr("Выключено","Вимкнено","Off")}));
        for c in &(*APP).controls{ShowWindow(c.h,if c.group&group!=0{5}else{0});InvalidateRect(c.h,ptr::null(),0);}
        layout((*APP).hwnd);
    }
    unsafe fn select(h:H,id:usize){
        if id==(*APP).tab{return;}
        (*APP).tab=id;if (102..=104).contains(&id){(*APP).selected_hv=id;text(HV_CAP,if id==102{"40"}else{"64"});text(HV_STATE,"");}
        (*APP).from=(*APP).marker;(*APP).to=110.0+((id-TAB_FIRST) as f64)*65.0;(*APP).beginning=Instant::now();
        if (*APP).animated{SetTimer(h,1,16,0);}else{(*APP).marker=(*APP).to;KillTimer(h,1);}
        update_view();
    }
    fn palette(winter:bool)->(u32,u32,u32,u32){if winter{(rgb(12,25,38),rgb(13,34,40),rgb(28,49,61),rgb(96,211,178))}else{(rgb(15,23,39),rgb(12,19,32),rgb(24,36,57),rgb(100,217,244))}}
    unsafe fn theme(){
        let (bg,side,edit,accent)=palette((*APP).winter);
        let old=[(*APP).bg,(*APP).side,(*APP).edit,(*APP).accent];
        (*APP).bg=CreateSolidBrush(bg);(*APP).side=CreateSolidBrush(side);(*APP).edit=CreateSolidBrush(edit);(*APP).accent=CreateSolidBrush(accent);
        for b in old{if b!=0{DeleteObject(b);}}
        update_view();update_snow();
    }
    unsafe fn update_snow(){
        if !(*APP).guest&&(*APP).winter&&(*APP).snow&&IsIconic((*APP).hwnd)==0{SetTimer((*APP).hwnd,4,50,0);}else{KillTimer((*APP).hwnd,4);}
        InvalidateRect((*APP).hwnd,ptr::null(),0);
    }
    unsafe fn toggle_full(h:H){
        if !(*APP).full{
            let mut placement:Placement=mem::zeroed();placement.length=mem::size_of::<Placement>() as u32;
            let mut mi:MonitorInfo=mem::zeroed();mi.size=mem::size_of::<MonitorInfo>() as u32;
            if GetWindowPlacement(h,&mut placement)==0||GetMonitorInfoW(MonitorFromWindow(h,2),&mut mi)==0{return;}
            (*APP).style=GetWindowLongPtrW(h,-16);(*APP).placement=Some(placement);(*APP).full=true;
            SetWindowLongPtrW(h,-16,(*APP).style&!(WS_OVERLAPPEDWINDOW as isize));
            SetWindowPos(h,0,mi.monitor.left,mi.monitor.top,mi.monitor.right-mi.monitor.left,mi.monitor.bottom-mi.monitor.top,0x34);text(FULL,"Esc / F11");
        }else if let Some(p)=(*APP).placement.take(){
            (*APP).full=false;SetWindowLongPtrW(h,-16,(*APP).style);
            SetWindowPos(h,0,0,0,0,0,0x27);SetWindowPlacement(h,&p);text(FULL,"F11");
        }
    }
    unsafe extern "system" fn button_proc(h:H,m:u32,w:W,l:L,id:usize,_data:usize)->L{
        if !APP.is_null(){
            if m==0x200&&(*APP).hover_id!=id{
                (*APP).hover_out=(*APP).hover_id;(*APP).hover_id=id;(*APP).hover_clock=Instant::now();
                let mut t=TrackMouse{size:mem::size_of::<TrackMouse>() as u32,flags:2,hwnd:h,hover_time:0};TrackMouseEvent(&mut t);
                if (*APP).hover_anim{SetTimer((*APP).hwnd,3,16,0);}else{let old=get((*APP).hover_out);if old!=0{InvalidateRect(old,ptr::null(),0);}InvalidateRect(h,ptr::null(),0);}
            }else if m==0x2a3&&(*APP).hover_id==id{
                (*APP).hover_out=id;(*APP).hover_id=0;(*APP).hover_clock=Instant::now();
                if (*APP).hover_anim{SetTimer((*APP).hwnd,3,16,0);}else{let old=get((*APP).hover_out);if old!=0{InvalidateRect(old,ptr::null(),0);}InvalidateRect(h,ptr::null(),0);}
            }
            if m==0x82{RemoveWindowSubclass(h,Some(button_proc),id);}
        }DefSubclassProc(h,m,w,l)
    }
    fn blend(a:u32,b:u32,k:u32)->u32{
        let mix=|shift:u32|{let x=(a>>shift)&255;let y=(b>>shift)&255;(x*(100-k)+y*k)/100};
        rgb(mix(0),mix(8),mix(16))
    }
    fn vertex(x:i32,y:i32,c:u32)->Vertex{Vertex{x,y,r:((c&255)<<8) as u16,g:(((c>>8)&255)<<8) as u16,b:(((c>>16)&255)<<8) as u16,a:0}}
    unsafe fn draw_glass(dc:H,r:Rect,fill:u32,edge:u32,enabled:bool,level:usize){
        let radius=17;
        if r.right-r.left<8||r.bottom-r.top<8{return;}
        let brush=CreateSolidBrush(fill);let pen=CreatePen(0,1,edge);
        let old_b=SelectObject(dc,brush);let old_p=SelectObject(dc,pen);
        RoundRect(dc,r.left,r.top,r.right,r.bottom,radius,radius);
        SelectObject(dc,old_b);SelectObject(dc,old_p);DeleteObject(brush);DeleteObject(pen);
        if enabled&&level>0{
            let clip=CreateRoundRectRgn(r.left+1,r.top+1,r.right-1,r.bottom-1,radius-2,radius-2);
            let saved=SaveDC(dc);
            if saved!=0&&clip!=0{
                ExtSelectClipRgn(dc,clip,1);
                let colors=[vertex(r.left+1,r.top+1,blend(fill,rgb(255,255,255),if level==2{19}else{9})),vertex(r.right-1,r.bottom-1,blend(fill,rgb(0,0,0),if level==2{15}else{7}))];
                GradientFill(dc,colors.as_ptr(),2,&GradientRect{upper:0,lower:1},1,1);
                let shine=CreatePen(0,1,blend(fill,rgb(255,255,255),if level==2{55}else{28}));
                let old=SelectObject(dc,shine);
                MoveToEx(dc,r.left+12,r.top+2,ptr::null_mut());LineTo(dc,r.right-12,r.top+2);
                if level==2{MoveToEx(dc,r.left+12,r.bottom-3,ptr::null_mut());LineTo(dc,r.right-12,r.bottom-3);}
                SelectObject(dc,old);DeleteObject(shine);
            }
            if saved!=0{RestoreDC(dc,saved);}if clip!=0{DeleteObject(clip);}
        }
    }
    unsafe fn draw_button(d:&DrawItem){
        let id=d.id as usize;let app=&*APP;let sidebar=(101..=106).contains(&id);
        let on=(sidebar&&id==app.tab)||((LIGHT..=BEAUTIFUL).contains(&id)&&id-LIGHT==app.quality&&app.glass)||((LANG_RU..=LANG_EN).contains(&id)&&id-LANG_RU==app.lang);
        let primary=id==GO_NATIVE||id==GO_BACKEND||id==GO_LAB||id==LAB_NATIVE||id==G_START||on;
        let pressed=d.state&1!=0;let disabled=d.state&4!=0&&id!=PREVIEW;
        let mut r=d.rect;FillRect(d.dc,&r,if sidebar{app.side}else{app.bg});r.left+=1;r.top+=1;r.right-=1;r.bottom-=1;
        let mut fill=if disabled{rgb(24,36,48)}else if primary{rgb(24,94,105)}else{rgb(28,49,65)};
        let elapsed=(app.hover_clock.elapsed().as_secs_f64()/0.21).min(1.0);let ease=elapsed*elapsed*(3.0-2.0*elapsed);
        let hover=if disabled{0.0}else if app.hover_id==id{if app.hover_anim{ease}else{1.0}}else if app.hover_out==id&&app.hover_anim{1.0-ease}else{0.0};
        if pressed{fill=blend(fill,rgb(0,0,0),20);}else{fill=blend(fill,rgb(255,255,255),(hover*14.0) as u32);}
        let edge=if on{rgb(101,222,199)}else{blend(rgb(62,89,108),palette(app.winter).3,(hover*75.0) as u32)};
        draw_glass(d.dc,r,fill,edge,app.glass,app.quality);
        let mut buf=[0u16;256];let n=GetWindowTextW(d.hwnd,buf.as_mut_ptr(),buf.len() as i32);
        let old=SelectObject(d.dc,app.font);SetBkMode(d.dc,1);SetTextColor(d.dc,if disabled{rgb(124,145,160)}else{rgb(241,250,253)});
        r.left+=9;r.right-=9;DrawTextW(d.dc,buf.as_ptr(),n,&mut r,0x1|0x4|0x20|0x8000|0x800);
        if d.state&0x10!=0&&!disabled&&id!=PREVIEW{r.top+=5;r.bottom-=5;DrawFocusRect(d.dc,&r);}
        SelectObject(d.dc,old);
    }
    unsafe extern "system" fn wndproc(h:H,m:u32,w:W,l:L)->L{
        if APP.is_null(){return DefWindowProcW(h,m,w,l);}
        match m{
            WM_GETMINMAXINFO=>{if l!=0{let mm=&mut *(l as *mut MinMax);mm.min_track.x=900;mm.min_track.y=625;}0}
            WM_DRAWITEM=>{if l!=0{draw_button(&*(l as *const DrawItem));return 1;}0}
            WM_SIZE=>{layout(h);update_snow();0}
            WM_ERASEBKGND=>1,
            WM_PAINT=>{
                let mut p:Paint=mem::zeroed();let dc=BeginPaint(h,&mut p);
                let mut r=Rect{left:0,top:0,right:0,bottom:0};GetClientRect(h,&mut r);
                FillRect(dc,&r,(*APP).bg);
                let sx=(r.right.max(1) as f64/1000.0).max(0.65);let sy=(r.bottom.max(1) as f64/650.0).max(0.65);
                FillRect(dc,&Rect{left:0,top:0,right:(266.0*sx) as i32,bottom:r.bottom},(*APP).side);
                let icon_size=(42.0*sx.min(sy)) as i32;
                if (*APP).icon!=0{DrawIconEx(dc,(22.0*sx) as i32,(27.0*sy) as i32,(*APP).icon,icon_size,icon_size,0,0,3);}
                if !(*APP).guest{let y=((*APP).marker*sy) as i32;
                FillRect(dc,&Rect{left:(5.0*sx) as i32,top:y,right:(11.0*sx) as i32,bottom:y+(52.0*sy) as i32},(*APP).accent);}
                if (*APP).winter&&!(*APP).guest{
                    for i in 0..24u32{let x=(22+(i*73)%217) as f64*sx;let y=(505+(i*31+(*APP).snow_phase.wrapping_mul(1+i%3))%92) as f64*sy;let z=if i%3==0{3}else{2};
                        FillRect(dc,&Rect{left:x as i32,top:y as i32,right:x as i32+z,bottom:y as i32+z},(*APP).accent);}
                }
                EndPaint(h,&p);0
            }
            WM_CTLCOLORSTATIC|WM_CTLCOLORBTN|WM_CTLCOLOREDIT|WM_CTLCOLORLISTBOX=>{
                let side=(&(*APP).controls).iter().find(|c|c.h==l).map(|c|c.x<266).unwrap_or(false);
                let (bg,sidebar,edit,_)=palette((*APP).winter);let color=if m==WM_CTLCOLOREDIT||m==WM_CTLCOLORLISTBOX{edit}else if side{sidebar}else{bg};
                SetTextColor(w as H,rgb(235,248,248));SetBkColor(w as H,color);
                if m==WM_CTLCOLOREDIT||m==WM_CTLCOLORLISTBOX{(*APP).edit}else if side{(*APP).side}else{(*APP).bg}
            }
            WM_COMMAND=>{
                let id=w&0xffff;let notification=(w>>16)&0xffff;if notification!=0{return 0;}
                let guest=(*APP).guest;
                if guest&&!matches!(id,G_START|G_STOP|G_SAVE|G_AUTO|FULL){return 0;}
                if (101..=106).contains(&id){select(h,id);}
                else if id==FULL{toggle_full(h);}
                else if id==MEM_REFRESH{refresh_memory();}
                else if (LANG_RU..=LANG_EN).contains(&id){
                    (*APP).lang=id-LANG_RU;let _=store_pref("language.txt",&(*APP).lang.to_string());refresh_memory();update_view();log_status((*APP).observer.is_some());
                }else if id==GLASS||(LIGHT..=BEAUTIFUL).contains(&id){
                    if id==GLASS{(*APP).glass=checked(GLASS);}else{(*APP).quality=id-LIGHT;}
                    if let Err(e)=store_glass((*APP).glass,(*APP).quality){message(h,&e.to_string());}update_view();
                }else if id==ANIM||id==HOVER||id==WINTER||id==SNOW{
                    if id==ANIM{(*APP).animated=checked(ANIM);let _=store_pref("rust-animation.txt",if (*APP).animated{"on"}else{"off"});if !(*APP).animated{KillTimer(h,1);(*APP).marker=(*APP).to;}}
                    if id==HOVER{(*APP).hover_anim=checked(HOVER);let _=store_pref("hover-animation.txt",if (*APP).hover_anim{"on"}else{"off"});}
                    if id==WINTER{(*APP).winter=checked(WINTER);let _=store_pref("theme.txt",if (*APP).winter{"winter"}else{"dark"});theme();}
                    if id==SNOW{(*APP).snow=checked(SNOW);let _=store_pref("snow-animation.txt",if (*APP).snow{"on"}else{"off"});update_snow();}
                    update_view();
                }else{
                    let result=match id{
                        WALL=>{if let Some(p)=choose_file_filter(h,false,"Images\0*.jpg;*.jpeg;*.png;*.bmp\0\0"){text(WALL_NAME,&p.file_name().unwrap_or_default().to_string_lossy());(*APP).wallpaper=Some(p);}Ok(())},
                        WALL_CLEAR=>{(*APP).wallpaper=None;text(WALL_NAME,"");Ok(())},
                        GO_NATIVE=>launch_native(h),LAB_NATIVE=>launch_lab(h),LAB_IMPORT=>import_log(h),
                        GO_BACKEND|GO_LAB|HV_IMPORT|HV_MEDIA|HV_GET|HV_READY|HV_STOP|HV_EMERGENCY|LAB_EMERGENCY|HV_COMPACT|HV_RESTORE|HV_REFRESH=>start_worker(h,id).map_err(|e|io::Error::new(io::ErrorKind::Other,e)),
                        HV_MANAGER=>hyper::sys("virtmgmt.msc").map_err(|e|io::Error::new(io::ErrorKind::Other,e)).and_then(|p|launch(h,&p,"")),
                        G_START=>guest_start(h),G_STOP=>{guest_stop(h);Ok(())},G_SAVE=>{drain_observer();if let Some(path)=choose_file(h,true){lab::save(&path,&(*APP).entries)}else{Ok(())}},_=>Ok(())
                    };
                    if let Err(e)=result{message(h,&e.to_string());}
                }0
            }
            WM_TIMER=>{
                match w{
                    1=>{let t=((*APP).beginning.elapsed().as_secs_f64()/0.28).min(1.0);let e=1.0-(1.0-t).powi(3);(*APP).marker=(*APP).from+((*APP).to-(*APP).from)*e;if t>=1.0{KillTimer(h,1);}InvalidateRect(h,ptr::null(),0);}
                    2=>drain_observer(),
                    3=>{let a=get((*APP).hover_id);let b=get((*APP).hover_out);if a!=0{InvalidateRect(a,ptr::null(),0);}if b!=0{InvalidateRect(b,ptr::null(),0);}if (*APP).hover_clock.elapsed().as_millis()>=210{KillTimer(h,3);(*APP).hover_out=0;}}
                    4=>{(*APP).snow_phase=(*APP).snow_phase.wrapping_add(1);let mut r:Rect=mem::zeroed();GetClientRect(h,&mut r);let s=r.bottom as f64/650.0;let area=Rect{left:0,top:(500.0*s)as i32,right:(r.right as f64*0.266)as i32,bottom:(602.0*s)as i32};InvalidateRect(h,&area,0);}
                    5=>worker_poll(h),6=>budget_poll(h),
                    _=>{}
                }0
            }
            WM_CLOSE=>{if (*APP).worker.is_some(){message(h,"Wait for the current VM operation to finish.");return 0;}if (*APP).budget_watch&&MessageBoxW(h,wide("Closing the launcher stops host budget monitoring. Close anyway?").as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)!=6{return 0;}DestroyWindow(h);0}
            WM_DESTROY=>{for i in 1..=6{KillTimer(h,i);}PostQuitMessage(0);0}
            _=>DefWindowProcW(h,m,w,l)
        }
    }
    pub unsafe fn run(guest:bool){
        let instance=GetModuleHandleW(ptr::null());
        let class=wide("WSMRustNativeWindow");
        let icon=LoadIconW(instance,1 as *const u16);
        let wc=WndClass{style:3,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance,icon,cursor:LoadCursorW(0,32512 as *const u16),background:0,menu:ptr::null(),class:class.as_ptr()};
        if RegisterClassW(&wc)==0{message(0,"Не удалось зарегистрировать окно Win32.");return;}
        let h=CreateWindowExW(0,class.as_ptr(),wide("Windows Sandbox Manager 3.0 • Rust").as_ptr(),WS_OVERLAPPEDWINDOW,0x80000000u32 as i32,0x80000000u32 as i32,1020,690,0,0,instance,ptr::null_mut());
        if h==0{message(0,"Не удалось создать окно.");return;}
        let face=wide("Segoe UI");
        let font=CreateFontW(-17,0,0,0,400,0,0,0,1,0,0,5,0,face.as_ptr());
        let title_font=CreateFontW(-28,0,0,0,600,0,0,0,1,0,0,5,0,face.as_ptr());
        let animated=flag("rust-animation.txt",true);let (glass,quality)=load_glass();
        let lang=pref("language.txt").and_then(|s|s.parse().ok()).filter(|v:&usize|*v<=2).unwrap_or(0);
        let winter=pref("theme.txt").map(|s|s!="dark").unwrap_or(true);let snow=flag("snow-animation.txt",true);let hover_anim=flag("hover-animation.txt",true);
        let (bg,side,edit,accent)=palette(winter);
        APP=Box::into_raw(Box::new(App{hwnd:h,instance,controls:Vec::new(),tab:101,selected_hv:102,bg:CreateSolidBrush(bg),side:CreateSolidBrush(side),edit:CreateSolidBrush(edit),accent:CreateSolidBrush(accent),font,title_font,glass,quality,icon,animated,marker:110.0,from:110.0,to:110.0,beginning:Instant::now(),lang,winter,snow,snow_phase:0,hover_anim,hover_id:0,hover_out:0,hover_clock:Instant::now(),wallpaper:None,guest,entries:Vec::new(),log_limited:false,worker:None,budget_watch:false,auto_guest:false,guest_tripped:false,changes:HashMap::new(),acls:HashMap::new(),observer:None,full:false,placement:None,style:0}));
        initialise();ShowWindow(h,1);UpdateWindow(h);
        let mut msg:Msg=mem::zeroed();
        while GetMessageW(&mut msg,0,0,0)>0{if msg.message==0x100&&(msg.wparam==0x7a||(msg.wparam==0x1b&&(*APP).full)){toggle_full(h);continue;}TranslateMessage(&msg);DispatchMessageW(&msg);}
        let app=Box::from_raw(APP);APP=ptr::null_mut();
        for g in [app.bg,app.side,app.edit,app.accent,app.font,app.title_font]{if g!=0{DeleteObject(g);}}
    }
}
#[cfg(windows)]
fn main(){let args:Vec<_>=std::env::args().collect();if args.iter().any(|a|a=="--guest-appearance"){std::process::exit(if appearance::apply().is_ok(){0}else{1});}if args.iter().any(|a|a=="--self-test"){let result=if !lab::self_test()||!media::self_test()||!download::self_test()||!appearance::self_test(){Err("Pure self-tests failed".to_owned())}else{wmi::self_test()};
    if let Err(e)=&result{let _=std::fs::write(std::env::temp_dir().join("wsm-rust-self-test.txt"),e);}
    std::process::exit(if result.is_ok(){0}else{1});}unsafe{win::run(args.iter().any(|a|a=="--guest-lab"));}}
