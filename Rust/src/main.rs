// Windows Sandbox Manager 3.3.0-rc.15 — native UI and Sandbox LAB migration.
// No external crates. Native Win32 controls, GDI glass styling, short tab animation.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() { eprintln!("Windows Sandbox Manager requires Windows."); }

#[cfg(windows)]
mod lab;
#[cfg(windows)] mod wmi;
#[cfg(windows)] mod hyper;
#[cfg(windows)] mod media;
#[cfg(windows)] mod install;
#[cfg(windows)] mod download;
#[cfg(windows)] mod mega;
#[cfg(windows)] mod catalog;
#[cfg(windows)] mod appearance;
#[cfg(windows)] mod crypto;
#[cfg(windows)] mod dbi;
#[cfg(windows)] mod sandbox;
#[cfg(windows)] mod native_audit;
#[cfg(windows)] mod compat_observer;
#[cfg(windows)] mod hover;
#[cfg(windows)]
mod win {
    use std::{fs, io, mem, os::windows::ffi::{OsStrExt,OsStringExt}, os::windows::fs::MetadataExt, ffi::OsString, path::{Path, PathBuf}, ptr, time::{Instant,SystemTime,UNIX_EPOCH},sync::{Arc,atomic::{AtomicBool,Ordering}}};
    use crate::lab::{self, Entry, Observer};
    use crate::{hyper::{self,Hv,Profile,GB},media,install,download,mega,catalog,wmi,appearance,dbi,sandbox,native_audit,compat_observer};
    use std::sync::mpsc::{self,Receiver,SyncSender};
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
    const WS_CLIPCHILDREN:u32=0x02000000; const WS_BORDER:u32=0x00800000; const WS_OVERLAPPEDWINDOW:u32=0x00cf0000;
    const NATIVE:u8=1; const HYPER:u8=2; const LAB:u8=4; const SETTINGS:u8=8; const GUEST:u8=16; const TOOLS:u8=32; const CATALOG:u8=64; const PERSONAL:u8=128; const ALL:u8=239; const OWNER:u32=0xb;
    const TAB_FIRST:usize=101; const HOST:usize=200; const TITLE:usize=201; const INFO:usize=202;
    const RAM:usize=203; const NET:usize=204; const CAM:usize=205; const MIC:usize=206; const CLIP:usize=207;
    const GO_NATIVE:usize=208; const GO_BACKEND:usize=209; const GO_LAB:usize=210; const ANIM:usize=211; const GLASS:usize=212; const LIGHT:usize=213; const NORMAL:usize=214; const BEAUTIFUL:usize=215; const PREVIEW:usize=216; const QUALITY:usize=217;
    const LAB_NATIVE:usize=218;const LAB_IMPORT:usize=219;const LAB_LIST:usize=220;const LAB_STATUS:usize=221;
    const G_FOLDER:usize=222;const G_START:usize=223;const G_STOP:usize=224;const G_SAVE:usize=225;
    const LANG_RU:usize=226;const LANG_UK:usize=227;const LANG_EN:usize=228;const HOVER:usize=229;const WINTER:usize=230;const SNOW:usize=231;const FULL:usize=232;const MEM_REFRESH:usize=233;
    const HV_CPU:usize=260;const HV_CAP:usize=261;const HV_BUD:usize=262;const HV_SWITCH:usize=263;const HV_RESET:usize=264;const HV_FIXED:usize=265;const HV_IMPORT:usize=266;const HV_MEDIA:usize=267;const HV_GET:usize=268;const HV_READY:usize=269;const HV_STOP:usize=270;const HV_EMERGENCY:usize=271;const HV_COMPACT:usize=272;const HV_RESTORE:usize=273;const HV_MANAGER:usize=274;const HV_STATE:usize=275;const LAB_EMERGENCY:usize=276;const G_AUTO:usize=277;
    const WALL:usize=285;const WALL_CLEAR:usize=286;const VOL_LABEL:usize=287;const WALL_NAME:usize=288;const HV_RAM:usize=278;const HV_NET:usize=279;const HV_REFRESH:usize=280;
    const HV_CAM:usize=290;const HV_MIC:usize=291;const HV_CLIP:usize=292;const HV_SWITCHES:usize=293;
    const TOOL_URL:usize=294;const TOOL_HASH:usize=295;const TOOL_VHDX:usize=296;const TOOL_WIM:usize=297;const TOOL_ESD:usize=298;const DBI_SCAN:usize=299;const DBI_BUILD:usize=300;const TOOL_STATUS:usize=301;const CANCEL_WORK:usize=302;const CLEAN_BASE:usize=303;const OPEN_DATA:usize=304;const COPY_DIAG:usize=305;const REM_WINDOW:usize=306;const REM_SYSTEM:usize=307;const GITHUB:usize=308;const LAB_FILTER:usize=309;const LAB_COMMAND:usize=310;const G_FILE_LIMIT:usize=311;const G_ACL_LIMIT:usize=312;
    const LAB_VM_STATUS:usize=317;const LAB_RUN_APP:usize=318;const G_APP:usize=319;const LAB_OPEN_LOGS:usize=320;const LAB_DISK:usize=321;const LAB_LEGACY:usize=322;const LAB_AUDIT:usize=323;const OP_STATUS:usize=324;const HV_CHECK:usize=325;const PROFILE_FOLDER:usize=326;const TOOL_PREP_VHDX:usize=327;const HV_DOWNLOAD:usize=328;const TOOL_AUTO:usize=329;const TOOL_ISO_SOURCE:usize=330;const TOOL_VM_SOURCE:usize=331;
    const CAT_WIN10:usize=332;const CAT_WIN11:usize=333;const CAT_21H2:usize=334;const CAT_URL:usize=335;const CAT_HASH:usize=336;const CAT_STATE:usize=337;const CAT_SAVE:usize=338;const CAT_CLEAR:usize=339;const CAT_GET:usize=340;const CAT_FILE:usize=341;const CAT_IMPORT:usize=342;const CAT_ISO:usize=343;const CAT_EXPORT:usize=344;const CAT_PROGRESS:usize=345;const CAT_REMOTE:usize=348;const CAT_BUILD:usize=349;const CAT_RECOVER:usize=350;const CAT_SIZE:usize=351;const CAT_CONFIG:usize=352;const PERSONAL_STATE:usize=353;const CAT_SIZE_LABEL:usize=354;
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
    #[repr(C)] struct ProcEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,exe:[u16;260]}
    #[repr(C)] struct Memory {length:u32,load:u32,total:u64,free:u64,total_page:u64,free_page:u64,total_virtual:u64,free_virtual:u64,extended:u64}
    #[link(name="user32")] extern "system" {
        fn RegisterClassW(c:*const WndClass)->u16;
        fn CreateWindowExW(ex:u32,class:*const u16,name:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:H,menu:H,instance:H,param:*mut core::ffi::c_void)->H;
        fn DefWindowProcW(h:H,m:u32,w:W,l:L)->L;
        fn ShowWindow(h:H,n:i32)->i32;
        fn FindWindowW(class:*const u16,name:*const u16)->H;
        fn SetForegroundWindow(h:H)->i32;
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
        fn GetUpdateRect(h:H,r:*mut Rect,erase:i32)->i32;
        fn ValidateRect(h:H,r:*const Rect)->i32;
        fn SetTimer(h:H,id:usize,period:u32,callback:usize)->usize;
        fn KillTimer(h:H,id:usize)->i32;
        fn MessageBoxW(h:H,text:*const u16,title:*const u16,flags:u32)->i32;
        fn IsIconic(h:H)->i32;
        fn IsZoomed(h:H)->i32;
        fn IsWindowVisible(h:H)->i32;
        fn GetSystemMetrics(index:i32)->i32;
        fn OpenClipboard(h:H)->i32;
        fn CloseClipboard()->i32;
        fn EmptyClipboard()->i32;
        fn SetClipboardData(format:u32,memory:H)->H;
        fn GetWindowTextLengthW(h:H)->i32;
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
        fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->H;
        fn Process32FirstW(s:H,p:*mut ProcEntry)->i32;
        fn Process32NextW(s:H,p:*mut ProcEntry)->i32;
        fn CloseHandle(h:H)->i32;
        fn GlobalAlloc(flags:u32,size:usize)->H;
        fn GlobalLock(h:H)->*mut core::ffi::c_void;
        fn GlobalUnlock(h:H)->i32;
        fn GlobalFree(h:H)->H;
    }
    #[link(name="shell32")] extern "system" {
        fn ShellExecuteW(hwnd:H,op:*const u16,file:*const u16,parameters:*const u16,dir:*const u16,show:i32)->H;
    }

    #[link(name="dwmapi")]extern "system"{fn DwmSetWindowAttribute(h:H,attr:u32,value:*const u32,size:u32)->i32;fn DwmExtendFrameIntoClientArea(h:H,margins:*const [i32;4])->i32;}
    unsafe fn chrome(h:H){let (_,side,_,accent)=palette((*APP).winter);let margins=[0;4];DwmExtendFrameIntoClientArea(h,&margins);for (a,v) in [(38,1),(20,1),(34,accent),(35,side),(36,rgb(235,248,248))]{DwmSetWindowAttribute(h,a,&v,4);}}
    unsafe fn copy_clip(h:H,s:&str)->io::Result<()>{let w=wide(s);let mem=GlobalAlloc(2,w.len()*2);if mem==0{return Err(io::Error::last_os_error())}let p=GlobalLock(mem);if p.is_null(){GlobalFree(mem);return Err(io::Error::last_os_error())}ptr::copy_nonoverlapping(w.as_ptr(),p.cast::<u16>(),w.len());GlobalUnlock(mem);if OpenClipboard(h)==0{GlobalFree(mem);return Err(io::Error::last_os_error())}let ok=EmptyClipboard()!=0&&SetClipboardData(13,mem)!=0;CloseClipboard();if !ok{GlobalFree(mem);return Err(io::Error::last_os_error())}Ok(())}
    struct Control {h:H,id:usize,group:u8,x:i32,y:i32,w:i32,height:i32}
    enum WorkerEvent{Progress(String),Pick(Vec<media::Choice>,SyncSender<Option<u32>>),Switches(Vec<String>),CancelEnabled(bool),ConfirmBasic(SyncSender<bool>),ConfirmRetry(PathBuf,SyncSender<bool>),PublicCatalog(Option<catalog::PublicEntry>,String),BuilderFolder(PathBuf),Done(Result<String,String>,usize),Monitor(Result<(bool,String),String>)}
    struct Request{mode:String,ram:u64,cpu:u64,capacity:u64,budget:u64,net:bool,switch:String,reset:bool,fixed:bool,path:Option<PathBuf>,dest:Option<PathBuf>,cam:bool,mic:bool,files:bool,url:String,hash:String,expected:u64,personal:bool}
    struct App {
        hwnd:H, instance:H, controls:Vec<Control>, tab:usize, selected_hv:usize, catalog_mode:usize, public_mode:usize, public_entry:Option<(usize,catalog::PublicEntry)>, last_system:usize, built:u8, remember_window:bool, remember_system:bool,
        bg:H, side:H, edit:H, accent:H, font:H, title_font:H,
        glass:bool, quality:usize, icon:H, animated:bool, marker:f64, from:f64, to:f64, beginning:Instant,
        lang:usize,winter:bool,snow:bool,snow_phase:u32,hover_anim:bool,hover:crate::hover::Hover,
        wallpaper:Option<PathBuf>,guest:bool,lab_status_rx:Option<Receiver<(usize,u8)>>,lab_attach_rx:Option<Receiver<Result<(),String>>>,lab_native:Option<bool>,lab_hv:u8,entries:Vec<Entry>,log_limited:bool,worker:Option<Receiver<WorkerEvent>>,monitor:Option<Receiver<WorkerEvent>>,cancel:Option<Arc<AtomicBool>>,cancel_enabled:bool,operation_target:usize,last_status:String,last_error:String,budget_watch:bool,auto_guest:bool,guest_tripped:bool,file_limit:usize,acl_limit:usize,changes:HashMap<String,Instant>,acls:HashMap<String,Instant>,observer:Option<Observer>,full:bool,placement:Option<Placement>,style:isize,
    }
    // The pointer is accessed only on the single window/message-loop thread.
    static mut APP:*mut App=ptr::null_mut();
    fn mode(id:usize)->&'static str{match id{102=>"win10",103=>"win11",104=>"win11-21h2",_=>"native"}}
    fn tr(ru:&'static str,uk:&'static str,en:&'static str)->&'static str{unsafe{if APP.is_null(){ru}else{match (*APP).lang{1=>uk,2=>en,_=>ru}}}}
    fn name(id:usize)->&'static str{match id{102=>"Windows 10 LTSC 2019",103=>"Windows 11",104=>"Windows 11 21H2",105=>"Malware LAB",106=>tr("Настройки","Налаштування","Settings"),107=>tr("Инструменты","Інструменти","Tools"),108=>"WSM Image Catalog",109=>tr("Мои образы","Мої образи","My images"),_=>tr("Оригинальный Sandbox","Оригінальний Sandbox","Original Sandbox")}}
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
        let ctl=get(id);if ctl==0{return String::new()}let len=GetWindowTextLengthW(ctl).clamp(0,32767) as usize;let mut val=vec![0u16;len+1];let n=GetWindowTextW(ctl,val.as_mut_ptr(),val.len() as i32);
        String::from_utf16_lossy(&val[..n.max(0) as usize])
    }
    unsafe fn refresh_memory(){
        if let Ok(m)=memory(){
            text(HOST,&format!("{}: {:.1} GiB RAM • {:.1} GiB {} • {} CPU",tr("Хост","Хост","Host"),m.total as f64/1073741824.0,m.free as f64/1073741824.0,tr("свободно","вільно","free"),std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1)));
        }
    }
    fn valid_ram(ram:u64,total:u64)->bool{ram>0&&ram<=total}
    unsafe fn ram_warning(h:H,ram:u64,free:u64,recommended:u64)->bool{
        if ram<=free.saturating_sub(512)&&ram>=recommended{return true}
        let msg=format!("{}: {} MiB • {}: {} MiB
{}",
            tr("Выбрано","Вибрано","Selected"),ram,tr("Свободно на хосте","Вільно на хості","Free on host"),free,
            tr("Памяти может не хватить для загрузки гостя или работы хоста. Продолжить?","Пам'яті може не вистачити для гостя або хоста. Продовжити?","The guest may not boot or the host may run low on RAM. Continue?"));
        MessageBoxW(h,wide(&msg).as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)==6
    }
    unsafe fn ram_limit(h:H)->io::Result<Option<u64>>{
        let ram:u64=input(RAM).trim().parse().map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,tr("Введите ОЗУ в МБ","Введіть ОЗП у МБ","Enter RAM in MB")))?;
        let m=memory()?;let total=m.total/1048576;let free=m.free/1048576;
        if !valid_ram(ram,total){return Err(io::Error::new(io::ErrorKind::InvalidInput,format!("{}: 1..{total} MiB",tr("ОЗУ хоста","ОЗП хоста","Host RAM"))));}
        Ok(if ram_warning(h,ram,free,2048){Some(ram)}else{None})
    }
    pub fn resource_self_test()->bool{(unsafe{LoadIconW(GetModuleHandleW(ptr::null()),1 as *const u16)!=0})&&valid_ram(512,7965)&&valid_ram(2048,7965)&&valid_ram(7965,7965)&&!valid_ram(7966,7965)&&!valid_ram(0,7965)&&sandbox_process("WindowsSandboxRemoteSession.exe")&&sandbox_process("vmmemWindowsSandbox")&&!sandbox_process("WindowsSandboxServer.exe")&&!sandbox_process("vmwp.exe")}
    fn sandbox_process(name:&str)->bool{
        ["WindowsSandbox.exe","WindowsSandboxClient.exe","WindowsSandboxRemoteSession.exe","vmmemWindowsSandbox","vmmemWindowsSandbox.exe"].iter().any(|n|name.eq_ignore_ascii_case(n))
    }
    fn sandbox_running()->Option<bool>{unsafe{
        let snap=CreateToolhelp32Snapshot(2,0);if snap==-1||snap==0{return None}
        let mut p:ProcEntry=mem::zeroed();p.size=mem::size_of::<ProcEntry>()as u32;
        let mut ok=Process32FirstW(snap,&mut p);if ok==0{CloseHandle(snap);return None}
        let mut found=false;
        while ok!=0{let n=p.exe.iter().position(|x|*x==0).unwrap_or(p.exe.len());let name=String::from_utf16_lossy(&p.exe[..n]);
            if sandbox_process(&name){found=true;break;}ok=Process32NextW(snap,&mut p);}
        CloseHandle(snap);Some(found)
    }}
    unsafe fn render_lab_vm_status(){
        let n=match (*APP).lab_native{Some(true)=>tr("обнаружен","виявлено","detected"),Some(false)=>tr("не обнаружен","не виявлено","not detected"),None=>tr("неизвестно","невідомо","unknown")};
        let v=match (*APP).lab_hv{1=>tr("выключена","вимкнена","off"),2=>tr("активна / пауза","активна / пауза","active / paused"),3=>tr("нет профиля","немає профілю","no profile"),_=>tr("проверка / нет доступа","перевірка / немає доступу","checking / unavailable")};
        text(LAB_VM_STATUS,&format!("Sandbox: {n}  •  Hyper-V: {v}"));
    }
    unsafe fn lab_status_result(){
        if (*APP).guest||(*APP).tab!=105{return}
        if let Some(rx)=(*APP).lab_status_rx.as_ref(){match rx.try_recv(){
            Ok((target,hv))=>{(*APP).lab_status_rx=None;KillTimer((*APP).hwnd,8);if target==(*APP).selected_hv{(*APP).lab_hv=hv;render_lab_vm_status();}},
            Err(mpsc::TryRecvError::Disconnected)=>{(*APP).lab_status_rx=None;KillTimer((*APP).hwnd,8);},_=>{}}}
    }
    unsafe fn lab_status_poll(){
        if (*APP).guest||(*APP).tab!=105{return}
        (*APP).lab_native=sandbox_running();lab_status_result();render_lab_vm_status();
        if (*APP).lab_status_rx.is_some(){SetTimer((*APP).hwnd,8,250,0);return}
        SetTimer((*APP).hwnd,8,250,0);let target=(*APP).selected_hv;let mode=mode(target);
        let (tx,rx)=mpsc::channel();(*APP).lab_status_rx=Some(rx);
        std::thread::spawn(move||{let hv=match Profile::load(mode){Ok(p)=>(||->Result<u8,String>{let _com=wmi::Apartment::init()?;let hv=Hv::new()?;Ok(if hv.off(&p)?{1}else{2})})().unwrap_or(0),Err(_)=>3};let _=tx.send((target,hv));});
    }
    fn sandbox_available()->io::Result<()>{
        let root=std::env::var_os("SystemRoot").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"SystemRoot"))?;
        if !PathBuf::from(root).join("System32").join("WindowsSandbox.exe").is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,tr("Включите компонент Windows Sandbox.","Увімкніть компонент Windows Sandbox.","Enable the Windows Sandbox feature.")));}
        Ok(())
    }
    unsafe fn launch_native(h:H)->io::Result<()>{
        sandbox_available()?;let ram=match ram_limit(h)?{Some(r)=>r,None=>return Ok(())};
        let config=format!("<Configuration><MemoryInMB>{ram}</MemoryInMB><Networking>{}</Networking><VideoInput>{}</VideoInput><AudioInput>{}</AudioInput><ClipboardRedirection>{}</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection></Configuration>",
            if checked(NET){"Default"}else{"Disable"},if checked(CAM){"Enable"}else{"Disable"},if checked(MIC){"Enable"}else{"Disable"},if checked(CLIP){"Enable"}else{"Disable"});
        let dir=prefs_dir()?;fs::create_dir_all(&dir)?;let label=input(VOL_LABEL);let label=label.trim();
        let file=if (*APP).wallpaper.is_some()||!label.is_empty(){appearance::prepare(&dir,config,(*APP).wallpaper.as_deref(),label).map_err(|e|io::Error::new(io::ErrorKind::Other,e))?}else{let file=dir.join("RustOriginalSandbox.wsb");fs::write(&file,config)?;file};
        launch(h,&file,"")
    }
    unsafe fn launch_windows_audit(h:H,app:Option<PathBuf>)->io::Result<()>{
        ensure_group(NATIVE);sandbox_available()?;
        if sandbox_running()==Some(true){
            message(h,tr("Закройте текущую Sandbox сами, сохранив нужные данные, затем запустите новый LAB. Для просмотра уже открытой используйте «Журналы Windows».","Закрийте поточну Sandbox самостійно, зберігши потрібні дані, і запустіть нову LAB. Для поточної використайте «Журнали Windows».","Close the existing Sandbox yourself after saving needed data. Use Windows logs to open the current guest."));return Ok(())
        }
        let ram=match ram_limit(h)?{Some(r)=>r,None=>return Ok(())};
        let notice=tr("Новый изолированный LAB включит штатный аудит записи, удаления и прав файлов ТОЛЬКО в госте. Журнал Security ограничен 64 МиБ с перезаписью старых событий. Аудит может создать много записей. Сеть, камера, микрофон, vGPU и буфер обмена выключены; Smart App Control не меняется. Логи остаются в госте. Продолжить?","Нова ізольована LAB увімкне штатний аудит запису, видалення та прав файлів ЛИШЕ у гості. Журнал Security обмежено 64 МіБ із перезаписом старих подій. Аудит може створити багато записів. Мережу, камеру, мікрофон, vGPU та буфер вимкнено; Smart App Control не змінюється. Журнали залишаються у гості. Продовжити?","New isolated LAB enables built-in write, deletion and permission auditing ONLY inside the guest. Security log capped at 64 MiB, overwriting old events. Auditing can generate many records. Networking, camera, mic, vGPU and clipboard stay disabled. Smart App Control unchanged. Logs remain in the guest. Continue?");
        if MessageBoxW(h,wide(notice).as_ptr(),wide("Windows audit • Malware LAB").as_ptr(),0x124)!=6{return Ok(())}
        if let Some(src)=app.as_ref(){
            let msg=format!("{}\n{}",tr("Только выбранный EXE будет доступен для чтения в C:\\WSMApp. Запускайте его вручную в госте после запуска аудита. Защита Windows может отказать в запуске. Продолжить?","Лише обраний EXE буде доступний для читання в C:\\WSMApp. Запускайте його вручну у гості після початку аудиту. Захист Windows може заблокувати запуск. Продовжити?","Only the selected EXE is mapped read-only to C:\\WSMApp. Run it manually inside the guest after auditing starts. Windows may block it. Continue?"),src.display());
            if MessageBoxW(h,wide(&msg).as_ptr(),wide("Guest application").as_ptr(),0x124)!=6{return Ok(())}
        }
        let root=prefs_dir()?.join("RustLab");fs::create_dir_all(&root)?;
        hyper::safe_dir(&root).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;
        let id=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir=root.join(format!("audit-{}-{id}",std::process::id()));fs::create_dir(&dir)?;
        let share=if let Some(src)=app{
            let m=hyper::safe_file(&src).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;
            if !exe_path(&src)||m.len()==0||m.len()>512*1024*1024{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Select a standalone EXE up to 512 MiB"))}
            let p=dir.join("app");fs::create_dir(&p)?;fs::copy(src,p.join("Selected.exe"))?;Some(p)
        }else{None};
        let file=dir.join("WindowsAuditLab.wsb");fs::write(&file,native_audit::config(ram,share.as_deref()))?;
        launch(h,&file,"")?;lab_status_poll();text(LAB_STATUS,tr("Запрошен новый LAB • проверьте результат настройки аудита внутри гостя","Запитано нову LAB • перевірте аудит у гості","New LAB requested • verify audit setup inside guest"));Ok(())
    }
    unsafe fn audit_help(h:H)->io::Result<()>{
        let commands=native_audit::audit_commands().join("\r\n");
        let msg=format!("{}\n\n{}\n\n{}",tr("Внутри Sandbox: Windows Logs → Security → Filter Current Log → 4663,4670,4660. Нажимайте F5 для обновления. 4663 содержит путь и процесс; 4670 — изменение прав; 4660 — удаление без имени объекта. Не все файловые операции записываются.","У Sandbox: Windows Logs → Security → Filter Current Log → 4663,4670,4660. F5 для оновлення. 4663 містить шлях та процес; 4670 — зміну прав; 4660 — видалення без імені об'єкта. Не всі дії записуються.","Inside Sandbox: Windows Logs → Security → Filter Current Log → 4663,4670,4660. F5 refreshes. 4663 contains path and process; 4670 permission changes; 4660 deletion without object name. Not every operation is audited."),
            tr("Если автозапуск не настроил аудит, проверьте вывод консоли. В новой одноразовой LAB команды можно выполнить ВНУТРИ гостя в CMD от администратора:","Якщо автозапуск не налаштував аудит, перевірте консоль. У новій одноразовій LAB команди виконуйте ЛИШЕ усередині гостя у CMD адміністратора:","If automatic setup failed, inspect its console. In a new disposable LAB only, run these in an elevated CMD INSIDE the guest:"),commands);
        message(h,&msg);
        let offer=format!("{}\n\n{}\n\n{}",tr("Экспорт до 3000 событий в XML из CMD внутри гостя:","Експорт до 3000 подій у XML з CMD у гості:","Export up to 3000 events from guest CMD to XML:"),native_audit::EXPORT,tr("Сохранение происходит внутри гостя. Импорт XML возможен лишь из отдельно безопасно перенесённого файла. Копировать команду на буфер хоста?","Збереження відбувається у гості. Імпорт XML можливий лише з окремо безпечно перенесеного файла. Копіювати команду в буфер хоста?","File remains in the guest. Import only a separately safely transferred XML. Copy the command to the host clipboard?"));
        if MessageBoxW(h,wide(&offer).as_ptr(),wide("Windows audit • XML").as_ptr(),0x124)==6{copy_clip(h,native_audit::EXPORT)?;}Ok(())
    }
    unsafe fn launch_lab(h:H,csharp:bool)->io::Result<()>{
        ensure_group(NATIVE);sandbox_available()?;
        if sandbox_running()==Some(true){message(h,tr("Закройте текущую Sandbox сами, предварительно сохранив нужные данные, затем запустите новую LAB.","Закрийте поточну Sandbox самі, попередньо збережіть потрібні дані, потім запустіть нову LAB.","Close the current Sandbox yourself after saving needed data, then launch a fresh LAB."));return Ok(())}
        let ram=match ram_limit(h)?{Some(r)=>r,None=>return Ok(())};
        let mode=if csharp{
            tr("C# 2.18: в госте запустится оригинальный наблюдатель. Нажмите «Начать наблюдение» в его окне. На хосте C# не запускается.","C# 2.18: у гості запуститься оригінальний спостерігач. Натисніть «Почати спостереження» у його вікні. На хості C# не запускається.","C# 2.18: the unchanged observer opens in the guest. Click Start watching. C# is not executed on the host.")
        }else{
            tr("Rust: нативный наблюдатель запустится напрямую, если политика Windows разрешит его EXE.","Rust: нативний спостерігач запуститься напряму, якщо політика Windows дозволить EXE.","Rust: the native observer opens directly if Windows permits its EXE.")
        };
        let notice=format!("{}\n\n{}",mode,tr("Новая Sandbox: сеть, vGPU, камера, микрофон, принтер и буфер обмена отключены. Единственная общая папка содержит только Observer.exe, доступна для чтения. Smart App Control не меняется. Если блокируется любой EXE, используйте аудит Windows. Журналы исчезнут при закрытии гостя. Продолжить?","Нова Sandbox: мережа, vGPU, камера, мікрофон, принтер та буфер обміну вимкнені. Єдина спільна папка містить лише Observer.exe, доступна для читання. Smart App Control не змінюється. Якщо EXE заблоковано, використайте аудит Windows. Журнали зникнуть після закриття гостя. Продовжити?","New Sandbox: networking, vGPU, camera, microphone, printer and clipboard are disabled. Only the observer EXE is in the read-only mapped folder. Smart App Control is unchanged. If any EXE is blocked, use Windows audit. Guest logs disappear on close. Continue?"));
        if MessageBoxW(h,wide(&notice).as_ptr(),wide("Malware LAB").as_ptr(),0x124)!=6{return Ok(())}
        let root=prefs_dir()?.join("RustLab");fs::create_dir_all(&root)?;
        hyper::safe_dir(&root).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;
        let id=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir=root.join(format!("observer-{}-{id}",std::process::id()));fs::create_dir(&dir)?;
        let share=dir.join("observer");fs::create_dir(&share)?;
        hyper::safe_dir(&share).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;
        if csharp{compat_observer::stage(&share)?;}else{fs::copy(std::env::current_exe()?,share.join("Observer.exe"))?;}
        let file=dir.join("ObserverLab.wsb");fs::write(&file,lab::config(ram,&share))?;
        launch(h,&file,"")?;lab_status_poll();text(LAB_STATUS,tr("Запуск запрошен • проверьте окно наблюдателя в Sandbox","Запуск запитано • перевірте вікно спостерігача у Sandbox","Launch requested • check observer window inside Sandbox"));Ok(())
    }
    unsafe fn open_guest_logs(h:H,disk:bool)->io::Result<()>{
        if (*APP).lab_attach_rx.is_some(){return Ok(())}
        if sandbox_running()==Some(false){
            message(h,tr("Сначала запустите новый Sandbox LAB с аудитом Windows.","Спочатку запустіть нову Sandbox LAB з аудитом Windows.","Start a new Sandbox LAB with Windows audit first."));return Ok(())
        }
        let (tx,rx)=mpsc::channel();(*APP).lab_attach_rx=Some(rx);
        EnableWindow(get(LAB_OPEN_LOGS),0);EnableWindow(get(LAB_DISK),0);
        text(LAB_STATUS,tr("Открытие штатной программы в госте…","Відкриття штатної програми у гості…","Opening Windows tool in guest…"));
        SetTimer(h,9,200,0);
        std::thread::spawn(move||{let _=tx.send(sandbox::open_windows_tool(disk));});Ok(())
    }
    unsafe fn lab_attach_result(h:H){
        let result=match (*APP).lab_attach_rx.as_ref().map(|rx|rx.try_recv()){
            Some(Ok(res))=>res,Some(Err(mpsc::TryRecvError::Disconnected))=>Err("Observer launch worker stopped".into()),_=>return
        };
        (*APP).lab_attach_rx=None;KillTimer(h,9);EnableWindow(get(LAB_OPEN_LOGS),1);EnableWindow(get(LAB_DISK),1);
        match result{
            Ok(())=>text(LAB_STATUS,tr("Команда открытия передана гостю • аудит проверяйте в Security","Команду відкриття передано гостю • аудит перевірте у Security","Tool launch sent to guest • check Security audit")),
            Err(e)=>{log_status(false);message(h,&e);}
        }
    }
    fn exe_path(path:&Path)->bool{path.extension().and_then(|s|s.to_str()).map(|s|s.eq_ignore_ascii_case("exe")).unwrap_or(false)}
    fn native_lab_guest()->bool{
        if !std::env::var("USERNAME").map(|s|s.eq_ignore_ascii_case("WDAGUtilityAccount")).unwrap_or(false){return false}
        std::env::current_exe().map(|p|hyper::same(&p,Path::new(r"C:\WSMObserver\Observer.exe"))||std::env::var_os("LOCALAPPDATA").map(|d|hyper::same(&p,&PathBuf::from(d).join("WSM-LAB").join("Observer.exe"))).unwrap_or(false)).unwrap_or(false)
    }
    fn guest_vm()->bool{if native_lab_guest(){return true} (||->Result<bool,String>{let _com=wmi::Apartment::init()?;let scope=wmi::Scope::connect(r"root\cimv2")?;let machine=scope.one("Win32_ComputerSystem")?;Ok(machine.text("Manufacturer")?.eq_ignore_ascii_case("Microsoft Corporation")&&machine.text("Model")?.eq_ignore_ascii_case("Virtual Machine"))})().unwrap_or(false)}
    fn managed_lab_guest()->bool{
        let root=match std::env::var_os("SystemDrive"){Some(v)=>PathBuf::from(v.to_string_lossy().to_string()+"\\"),None=>return false};
        let expected=root.join("WSM-LAB").join("Observer.exe");
        std::env::current_exe().map(|p|hyper::same(&p,&expected)).unwrap_or(false)&&guest_vm()
    }
    unsafe fn guest_auto_observe(h:H,hyper_auto:bool)->io::Result<()>{
        if !(*APP).guest||(!native_lab_guest()&&!(hyper_auto&&managed_lab_guest())){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"Automatic observation requires the verified LAB guest"))}
        if (*APP).observer.is_some(){return Ok(())}
        let drive=std::env::var("SystemDrive").unwrap_or_else(|_|"C:".into());let folder=if native_lab_guest(){PathBuf::from(std::env::var_os("USERPROFILE").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"USERPROFILE"))?).join("Desktop")}else{PathBuf::from(format!("{drive}\\"))};
        let (observer,watched)=match Observer::start(&folder){Ok(o)=>(o,folder),Err(e)=>{
            let profile=PathBuf::from(std::env::var_os("USERPROFILE").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"USERPROFILE"))?);
            log_add(Entry::new("WARNING",&format!("Selected folder observer unavailable: {e}; watching user profile"),""));
            (Observer::start(&profile)?,profile)
        }};
        text(G_FOLDER,&watched.to_string_lossy());(*APP).observer=Some(observer);(*APP).auto_guest=false;
        log_add(Entry::new("SESSION_STARTED",&watched.to_string_lossy(),""));SetTimer(h,2,200,0);log_status(true);Ok(())
    }
    unsafe fn guest_launch_app(h:H,staged:bool)->io::Result<()>{
        if !(*APP).guest||!guest_vm()||(staged&&!native_lab_guest()){return Err(io::Error::new(io::ErrorKind::PermissionDenied,"Application launching is restricted to a confirmed guest context"))}
        let source=if staged{PathBuf::from(r"C:\WSMObserver\Selected.exe")}else{match choose_file_filter(h,false,"Executable (*.exe)\0*.exe\0\0"){Some(p)=>p,None=>return Ok(())}};
        if !exe_path(&source){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Select an EXE file"))}
        if !staged&&MessageBoxW(h,wide(tr("Запустить выбранный EXE внутри текущей гостевой Windows?","Запустити вибраний EXE у поточній гостьовій Windows?","Launch the selected EXE in the current guest Windows?")).as_ptr(),wide("Guest application").as_ptr(),0x124)!=6{return Ok(())}
        if staged{let m=fs::symlink_metadata(&source)?;if !m.is_file()||m.len()==0||m.len()>512*1024*1024{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Invalid staged EXE"))}}else{let _=hyper::safe_file(&source).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))?;}
        let path=if staged{
            let folder=PathBuf::from(std::env::var_os("USERPROFILE").ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"USERPROFILE"))?).join("Desktop").join(format!("WSM-{}",hyper::unique()));
            fs::create_dir_all(&folder)?;let dest=folder.join("Selected.exe");fs::copy(&source,&dest)?;dest
        }else{source};
        if staged&&(*APP).observer.is_none(){
            let folder=PathBuf::from(input(G_FOLDER));let observer=Observer::start(&folder)?;
            (*APP).observer=Some(observer);SetTimer(h,2,200,0);log_status(true);
        }
        let mut cmd=std::process::Command::new(&path);if let Some(dir)=path.parent(){cmd.current_dir(dir);}
        cmd.spawn()?;log_add(Entry::new("APP_STARTED",&path.to_string_lossy(),""));log_status((*APP).observer.is_some());Ok(())
    }
    unsafe fn choose_file(h:H,save:bool)->Option<PathBuf>{choose_file_filter(h,save,"WSM LAB TSV\0*.tsv\0All files\0*.*\0\0")}
    unsafe fn choose_file_filter(h:H,save:bool,filter:&str)->Option<PathBuf>{
        let is_vhdx=filter.starts_with("VHDX");let filter:Vec<u16>=filter.encode_utf16().collect();
        let mut filename=[0u16;4096];if save{let tmp=wide(if is_vhdx{"Windows-base.vhdx"}else{"wsm-lab.tsv"});filename[..tmp.len()].copy_from_slice(&tmp);}
        let ext=wide(if is_vhdx{"vhdx"}else{"tsv"});let mut d:OpenFileName=mem::zeroed();d.size=mem::size_of::<OpenFileName>() as u32;d.owner=h;d.filter=filter.as_ptr();d.file=filename.as_mut_ptr();d.max_file=filename.len() as u32;d.default_ext=ext.as_ptr();d.flags=0x800|0x80000|if save{0x2}else{0x1000};
        let ok=if save{GetSaveFileNameW(&mut d)}else{GetOpenFileNameW(&mut d)};
        if ok==0{return None;}let n=filename.iter().position(|&c|c==0).unwrap_or(filename.len());Some(PathBuf::from(OsString::from_wide(&filename[..n])))
    }
    unsafe fn log_add(row:Entry){log_batch(std::iter::once(row));}
    unsafe fn log_batch(rows:impl IntoIterator<Item=Entry>){
        let filter=input(LAB_FILTER).to_lowercase();let list=get(LAB_LIST);
        SendMessageW(list,0x000b,0,0);
        for row in rows{
            if (*APP).entries.len()>=lab::MAX_ROWS{
                (*APP).log_limited=true;
                if !(*APP).guest{break}
                let n=500.min((&(*APP).entries).len());
                let visible=(&(*APP).entries)[..n].iter().filter(|r|matches_filter(r,&filter)).count();
                (&mut (*APP).entries).drain(..n);for _ in 0..visible{SendMessageW(list,0x182,0,0);}
            }
            if matches_filter(&row,&filter){let display=wide(&row.display());SendMessageW(list,LB_ADDSTRING,0,display.as_ptr() as L);}
            (*APP).entries.push(row);
        }
        SendMessageW(list,0x000b,1,0);InvalidateRect(list,ptr::null(),1);
    }
    fn matches_filter(row:&Entry,filter:&str)->bool{filter.is_empty()||row.display().to_lowercase().contains(filter)}
    unsafe fn filter_log(){let h=get(LAB_LIST);if h==0{return}let filter=input(LAB_FILTER).to_lowercase();SendMessageW(h,0x000b,0,0);SendMessageW(h,LB_RESETCONTENT,0,0);for row in &(*APP).entries{if matches_filter(row,&filter){let d=wide(&row.display());SendMessageW(h,LB_ADDSTRING,0,d.as_ptr() as L);}}SendMessageW(h,0x000b,1,0);InvalidateRect(h,ptr::null(),1);log_status((*APP).observer.is_some());}
    unsafe fn import_log(h:H)->io::Result<()>{
        if let Some(path)=choose_file_filter(h,false,"Audit logs (*.xml;*.tsv)\0*.xml;*.tsv\0Windows XML\0*.xml\0Observer TSV\0*.tsv\0\0"){let rows=if path.extension().and_then(|x|x.to_str()).map(|x|x.eq_ignore_ascii_case("xml")).unwrap_or(false){native_audit::load_xml(&path)?}else{lab::load(&path)?};SendMessageW(get(LAB_LIST),LB_RESETCONTENT,0,0);(*APP).entries.clear();(*APP).log_limited=false;log_batch(rows);log_status(false);}
        Ok(())
    }
    unsafe fn log_status(running:bool){
        let count=(*APP).entries.len();let filter=input(LAB_FILTER).to_lowercase();let visible=if filter.is_empty(){count}else{(&(*APP).entries).iter().filter(|r|matches_filter(r,&filter)).count()};text(LAB_STATUS,&format!("{}: {} / {} • {}",tr("Записей","Записів","Records"),visible,count,if (*APP).log_limited{tr("Лимит: события пропущены","Ліміт: події пропущено","Limit: events omitted")}else if running{tr("Наблюдение","Спостереження","Watching")}else if !(*APP).guest{tr("Логи внутри гостя / импорт","Журнали у гості / імпорт","Guest-local logs / import")}else{tr("Остановлено","Зупинено","Stopped")}));
        if (*APP).guest{EnableWindow(get(G_START),(!running) as i32);EnableWindow(get(G_STOP),running as i32);EnableWindow(get(G_FOLDER),(!running) as i32);EnableWindow(get(G_AUTO),(!running) as i32);EnableWindow(get(G_FILE_LIMIT),(!running) as i32);EnableWindow(get(G_ACL_LIMIT),(!running) as i32);}
    }
    unsafe fn drain_observer(){
        let mut rows=Vec::new();let mut dropped=0;
        if let Some(obs)=(*APP).observer.as_ref(){
            for _ in 0..512{match obs.rx.try_recv(){Ok(r)=>rows.push(r),Err(_)=>break,}}
            dropped=obs.dropped.swap(0,Ordering::Relaxed);
        }
        if rows.is_empty()&&dropped==0{return}
        for row in &rows{
            if (*APP).auto_guest&&!(*APP).guest_tripped{
                let now=Instant::now();
                let map=if row.kind=="ACL"{&mut (*APP).acls}else{&mut (*APP).changes};
                map.retain(|_,t|now.duration_since(*t).as_secs()<5);map.insert(row.path.to_lowercase(),now);
                if row.kind=="WARNING"||(*APP).acls.len()>=(*APP).acl_limit||(*APP).changes.len()>=(*APP).file_limit{(*APP).guest_tripped=true;}
            }
        }
        log_batch(rows);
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
            (*APP).file_limit=hv_numbers(G_FILE_LIMIT,10,10000).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))? as usize;
            (*APP).acl_limit=hv_numbers(G_ACL_LIMIT,5,10000).map_err(|e|io::Error::new(io::ErrorKind::InvalidInput,e))? as usize;
            let verify=(||->Result<bool,String>{let _com=wmi::Apartment::init()?;let scope=wmi::Scope::connect(r"root\cimv2")?;let machine=scope.one("Win32_ComputerSystem")?;Ok(machine.text("Manufacturer")?.eq_ignore_ascii_case("Microsoft Corporation")&&machine.text("Model")?.eq_ignore_ascii_case("Virtual Machine"))})();
            if verify!=Ok(true){return Err(io::Error::new(io::ErrorKind::Other,"Guest VM could not be confirmed. Auto-off not armed."))}
            if MessageBoxW(h,wide(&format!("ARM GUEST SHUTDOWN? This shuts down the current Windows instance if {} distinct file changes or {} ACL events occur in 5 seconds, or events are lost. False positives are possible. Never arm on your host.",(*APP).file_limit,(*APP).acl_limit)).as_ptr(),wide("Malware LAB").as_ptr(),0x124)!=6{return Ok(());}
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
        let t=if matches!((*APP).tab,105|107|108|109){(*APP).selected_hv}else{(*APP).tab};let mode=mode(t).to_owned();ensure_group(HYPER);
        let resource=matches!(id,GO_BACKEND|GO_LAB|HV_IMPORT|HV_MEDIA|HV_GET|TOOL_PREP_VHDX|CAT_BUILD);
        let (ram,cpu,capacity,budget)=if resource{
            let m=memory().map_err(hyper::err)?;
            let ram=hv_numbers(HV_RAM,1,m.total/1048576)?;
            if matches!(id,GO_BACKEND|GO_LAB|HV_MEDIA|HV_GET|TOOL_PREP_VHDX|CAT_BUILD)&&!ram_warning(h,ram,m.free/1048576,if t==102{2048}else{4096}){return Ok(None)}
            let cpu=hv_numbers(HV_CPU,1,std::thread::available_parallelism().map(|n|n.get() as u64).unwrap_or(1))?;
            let capacity=if matches!(id,HV_MEDIA|HV_GET|CAT_BUILD){hv_numbers(HV_CAP,if t==102{32}else{64},2048)?*GB}else{40*GB};let budget=hv_numbers(HV_BUD,0,16384)?*GB;
            if matches!(id,HV_MEDIA|HV_GET|TOOL_WIM|TOOL_ESD)&&checked(HV_FIXED)&&budget>0&&budget<capacity+ram*1048576+2*GB{return Err("Fixed disk budget must include capacity + RAM + 2 GiB".into())}(ram,cpu,capacity,budget)
        }else{(2048,2,40*GB,0)};
        let file_filter=if id==HV_IMPORT{"VHDX (*.vhdx)\0*.vhdx\0\0"}else{"Bootable Windows ISO (*.iso)\0*.iso\0\0"};
        let mut path=if id==CAT_RECOVER{match choose_file_filter(h,false,"WSM profile (profile.txt)\0profile.txt\0\0"){Some(p)=>Some(p),None=>return Ok(None)}}else if id==CAT_EXPORT{match choose_file_filter(h,true,"VHDX (*.vhdx)\0*.vhdx\0\0"){Some(p)=>Some(p),None=>return Ok(None)}}else if matches!(id,HV_IMPORT|HV_MEDIA|DBI_SCAN|DBI_BUILD){match choose_file_filter(h,false,if matches!(id,DBI_SCAN|DBI_BUILD){"WIM (*.wim)\0*.wim\0\0"}else{file_filter}){Some(p)=>Some(p),None=>return Ok(None)}}else{None};
        let dest=if id==CAT_RECOVER{
            let prompt=tr("Продолжить существующую сборку без установки? Если VM работает, ожидаем подтверждение KVP. Если она выключена, оба ISO должны быть отключены; VHDX будет отсоединён и перемещён на тот же диск. Ручной образ НЕ проверен на Sysprep, шифрование и редакцию: только личное использование, не публикуйте как проверенный. Исходные ISO и файлы сборки сохраняются. Продолжить?",
                "Продовжити наявну збірку без інсталяції? Якщо VM працює, очікуємо KVP. Якщо вимкнена, від'єднайте обидва ISO; VHDX буде від'єднано і перенесено на той самий диск. Ручний образ НЕ перевірено на Sysprep, шифрування та редакцію: лише особисте використання. ISO і файли збірки зберігаються. Продовжити?",
                "Recover an existing builder without reinstalling? If running, wait for KVP proof. If off, remove both DVDs; its VHDX will be detached and moved on the same drive. Manual recovery is NOT verified for Sysprep, encryption or edition: private use only, do not publish as verified. ISO and builder files are retained. Continue?");
            if MessageBoxW(h,wide(prompt).as_ptr(),wide("WSM Image Builder").as_ptr(),0x124)!=6{return Ok(None)}
            match choose_file_filter(h,true,"VHDX (*.vhdx)\0*.vhdx\0\0"){Some(p)=>Some(p),None=>return Ok(None)}
        }else if id==CAT_BUILD{
            if t!=102&&(ram<4096||cpu<2){return Err(tr("Для Windows 11 нужны минимум 4096 МБ ОЗУ и 2 vCPU.","Для Windows 11 потрібно щонайменше 4096 МБ ОЗП і 2 vCPU.","Windows 11 requires at least 4096 MiB RAM and 2 vCPU.").into())}
            let prompt=tr("Создать готовый VHDX из проверенного английского Windows Evaluation? Установка и Sysprep внутри новой изолированной VM. KVP только на время подготовки, без сети и доступа к дискам хоста. Для Windows 11: vTPM и Secure Boot, иногда требуется подтверждение TPM в Hyper-V Manager. Применяются условия лицензии Windows. Новый скачанный ISO удаляется после успеха. Готовый VHDX: OOBE при первом запуске.\n\nДа — скачать ISO автоматически.\nНет — выбрать проверенный ISO с диска.\nОтмена — ничего не делать.",
                "Створити VHDX із перевіреного англійського Windows Evaluation? Встановлення і Sysprep у новій ізольованій VM. KVP тимчасово, без мережі та доступу до дисків хоста. Windows 11: vTPM і Secure Boot, іноді потрібно підтвердження TPM у Hyper-V Manager. Діють умови ліцензії. Новий ISO видаляється після успіху. Перший запуск: OOBE.\n\nТак — завантажити ISO автоматично.\nНі — обрати перевірений ISO з диска.\nСкасувати — нічого не робити.",
                "Build a ready VHDX from pinned English Windows Evaluation media? Setup and Sysprep run inside a new isolated VM. Temporary KVP; no network or host disk access. Windows 11: vTPM and Secure Boot; some hosts need TPM confirmation in Hyper-V Manager. Windows license terms apply. Newly downloaded ISO removed after success. First boot requires OOBE.\n\nYes — download ISO automatically.\nNo — select a pinned local ISO.\nCancel — do nothing.");
            let label=if t==103{"Windows 11 26H2"}else{name(t)};
            match MessageBoxW(h,wide(prompt).as_ptr(),wide(&format!("WSM Image Builder • {label}")).as_ptr(),0x23){
              6=>{},7=>{path=match choose_file_filter(h,false,file_filter){Some(p)=>Some(p),None=>return Ok(None)}},_=>return Ok(None)
            }
            match choose_file_filter(h,true,"VHDX (*.vhdx)\0*.vhdx\0\0"){Some(p)=>Some(p),None=>return Ok(None)}
        }else{None};
        if matches!(id,HV_EMERGENCY|LAB_EMERGENCY|HV_RESTORE|GO_LAB|HV_READY|HV_GET|HV_MEDIA|HV_COMPACT|CLEAN_BASE|CAT_EXPORT){
            let prompt=match id{
                CAT_EXPORT=>tr("Экспортировать копию готового выключенного VHDX в выбранный новый файл? Он может содержать личные данные гостя. Нужны свободное место и права на использование образа; автоматической публикации нет.","Експортувати копію готового вимкненого VHDX у новий файл? Він може містити персональні дані гостя. Потрібні вільне місце й права на використання; автоматичної публікації немає.","Export the ready powered-off VHDX to a new file? It may contain guest personal data. Free space and image use rights required; no automatic publication."),
                HV_EMERGENCY|LAB_EMERGENCY=>tr("Аварийно выключить только выбранную VM? Несохранённые данные гостя будут потеряны.","Аварійно вимкнути лише вибрану VM? Незбережені дані буде втрачено.","Power off only the selected VM? Unsaved guest data will be lost."),
                HV_RESTORE=>tr("Восстановить собственную контрольную точку? Изменения сеанса будут удалены.","Відновити власну контрольну точку? Зміни сеансу буде видалено.","Restore the owned checkpoint? Session changes will be discarded."),
                GO_LAB=>tr("Защищённый LAB: сеть и перенаправления отключены, отдельный слой записи. Изоляция не абсолютна. Продолжить?","Захищений LAB: мережу й перенаправлення вимкнено, окремий шар запису. Ізоляція не абсолютна. Продовжити?","Protected LAB: network and redirection disabled, separate write layer. Isolation is not absolute. Continue?"),
                HV_READY=>tr("Проверьте winver в госте: установлена нужная Windows, завершена первичная настройка, VM выключена. Отключить установочные DVD и отметить готовой?","Перевірте winver у гості: встановлена потрібна Windows, початкове налаштування завершено, VM вимкнена. Від'єднати DVD та позначити готовою?","Check winver in the guest: correct Windows edition/build, first-run setup complete, VM powered off. Eject setup DVDs and mark ready?"),
                HV_GET=>tr("Скачать английский Windows Enterprise Evaluation с серверов Microsoft и установить внутри новой VM? Образ пробный; применяются условия лицензии. На хосте проверяется место, ISO не монтируется. В госте нет сети и доступа к дискам хоста. Если старая ссылка недоступна, используйте доверенный ISO вручную. Может потребоваться клавиша загрузки DVD, TPM для Windows 11 и завершение первичной настройки.","Завантажити англійський Windows Enterprise Evaluation із серверів Microsoft та встановити в новій VM? Образ пробний; діють умови ліцензії. ISO не монтується на хості. Гість без мережі та доступу до дисків хоста. Якщо старе посилання недоступне, оберіть довірений ISO вручну. Можуть знадобитися клавіша DVD, TPM та початкове налаштування.","Download English Windows Enterprise Evaluation from Microsoft and install in a new VM? Evaluation license terms apply. Host free space is checked; no host mounts. Guest network and host-disk access are disabled. If the historical URL is unavailable, use trusted ISO media manually. DVD boot key, Windows 11 TPM and first-run setup may require interaction."),
                HV_MEDIA=>tr("Установить Windows внутри новой изолированной VM Hyper-V с загрузочного ISO? Подтверждая, вы выбираете доверенный лицензированный образ и принимаете применимые условия Windows Setup. Разметка только нового VHDX, сеть выключена, на хосте диск не монтируется. Возможно потребуется нажать клавишу загрузки DVD, выбрать редакцию и завершить OOBE в госте.","Встановити Windows у новій ізольованій VM Hyper-V з ISO? Підтверджуючи, ви обираєте довірений ліцензований образ та приймаєте відповідні умови Windows Setup. Розмітка лише нового VHDX, мережа вимкнена, на хості диск не монтується. Можливий вибір редакції та OOBE у гості.","Install Windows inside a new isolated Hyper-V VM from a bootable ISO? By confirming, you select trusted licensed media and accept the applicable Windows Setup terms. Only the new blank VHDX is partitioned; network off, no host mount. The guest may need a DVD boot key, edition selection and OOBE."),
                CLEAN_BASE=>tr("Очистить хранилище компонентов гостя через DISM и сжать его VHDX?","Очистити сховище компонентів гостя та стиснути VHDX?","Run offline guest component cleanup and compact its VHDX?"),_=>tr("Уплотнить собственный выключенный динамический VHDX?","Ущільнити власний вимкнений динамічний VHDX?","Compact the owned offline dynamic VHDX?")};
            let prompt=format!("{}\n\n{prompt}",name(t));if MessageBoxW(h,wide(&prompt).as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)!=6{return Ok(None);}
        }
        let personal=(*APP).tab==109&&matches!(id,TOOL_VHDX|TOOL_PREP_VHDX);
        let (url,hash,expected)=if (*APP).tab==108&&id==TOOL_PREP_VHDX{
            let (_,e)=(*APP).public_entry.as_ref().filter(|(target,_)|*target==t).ok_or("No verified public catalog entry for this edition")?;
            (e.entry.url.clone(),e.entry.hash.clone(),e.bytes)
        }else if personal{
            (input(CAT_URL).trim().to_owned(),input(CAT_HASH).trim().to_owned(),catalog::personal_bytes(&input(CAT_SIZE))?)
        }else{(input(TOOL_URL).trim().to_owned(),input(TOOL_HASH).trim().to_owned(),0)};
        if matches!(id,TOOL_VHDX|TOOL_WIM|TOOL_ESD|TOOL_PREP_VHDX){download::validate_custom(&url,&hash)?;if mega::is_url(&url)&&matches!(id,TOOL_WIM|TOOL_ESD){return Err("MEGA is supported for VHDX only".into())}let prompt=if id==TOOL_PREP_VHDX{tr("Загрузить проверенный VHDX и подготовить новую VM без ISO? Нужен доверенный лицензированный образ x64 для Hyper-V Gen 2 и SHA-256 издателя. VM не будет автоматически запущена; проверьте Windows в госте без сети.","Завантажити перевірений VHDX та підготувати нову VM без ISO? Потрібен довірений ліцензований x64 образ Hyper-V Gen 2 і SHA-256 видавця. VM не буде автоматично запущено.","Download a trusted licensed Gen 2 x64 VHDX, verify publisher SHA-256 and prepare a new VM without ISO? The VM will remain off; verify Windows in the guest without networking.")}else{tr("Скачать образ по HTTPS/MEGA и проверить SHA-256 издателя? Используйте только доверенные лицензированные образы.","Завантажити образ через HTTPS/MEGA та перевірити SHA-256 видавця? Використовуйте лише довірені ліцензовані образи.","Download this image from a trusted licensed HTTPS/MEGA publisher and verify SHA-256?")};if MessageBoxW(h,wide(&format!("{}\n\n{}\n\n{prompt}",name(t),if mega::is_url(&url){"MEGA (public file link)"}else{&url})).as_ptr(),wide("Download").as_ptr(),0x124)!=6{return Ok(None);}}
        if matches!(id,GO_BACKEND)&& (checked(HV_CAM)||checked(HV_MIC)||checked(HV_CLIP))&&MessageBoxW(h,wide("Device redirection reduces isolation. Enable it only for a trusted normal VM, never malware testing. Continue?").as_ptr(),wide("Hyper-V").as_ptr(),0x124)!=6{return Ok(None);}
        Ok(Some(Request{mode,ram,cpu,capacity,budget,net:checked(HV_NET),switch:input(HV_SWITCH),reset:checked(HV_RESET),fixed:checked(HV_FIXED),path,dest,cam:checked(HV_CAM),mic:checked(HV_MIC),files:checked(HV_CLIP),url,hash,expected,personal}))
    }
    // A worker owns a fixed profile. The sidebar remains navigable, except
    // switching to a different VM profile, until the operation completes.
    unsafe fn render_operation(){
        if (*APP).guest{return}
        let busy=(*APP).worker.is_some();
        let cancelling=(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false);
        let state=if cancelling{tr("Остановка запрошена","Зупинку запитано","Cancel requested")}else if busy{tr("Операция выполняется","Операція виконується","Operation in progress")}else{tr("Нет активных задач","Немає активних завдань","No active tasks")};
        text(OP_STATUS,&if busy{format!("{state} • {}",name((*APP).operation_target))}else{state.to_owned()});
        let setup_pending=!busy&&(102..=104).contains(&(*APP).tab)&&Profile::load(mode((*APP).selected_hv)).map(|p|!p.ready&&install::pending(&p)).unwrap_or(false);
        text(CANCEL_WORK,if setup_pending{tr("Прервать установку VM","Перервати встановлення VM","Stop VM setup")}else if cancelling{tr("Ожидание остановки…","Очікуємо зупинку…","Cancelling…")}else{tr("Отмена подготовки","Скасувати підготовку","Cancel preparation")});
        EnableWindow(get(CANCEL_WORK),(setup_pending||(busy&&(*APP).cancel_enabled&&!cancelling)) as i32);
        if !(&(*APP).last_status).is_empty(){
            if (*APP).operation_target==(*APP).selected_hv{text(HV_STATE,&(*APP).last_status);}
            text(TOOL_STATUS,&(*APP).last_status);text(CAT_PROGRESS,&(*APP).last_status);
        }
    }
    unsafe fn operation_status(s:String){(*APP).last_status=s;render_operation();}
    unsafe fn request_cancel(){
        if (*APP).cancel_enabled{if let Some(c)=(*APP).cancel.as_ref(){
            c.store(true,Ordering::Relaxed);
            operation_status(tr("Отмена запрошена. Ожидаем безопасного завершения текущего этапа; файлы сохраняются.","Скасування запитано. Очікуємо безпечного завершення етапу; файли зберігаються.","Cancellation requested. Waiting for the current safe stopping point; files are preserved.").to_owned());
        }}
    }
    unsafe fn set_busy(busy:bool){
        for id in [102,103,104,GO_BACKEND,GO_LAB,HV_IMPORT,HV_MEDIA,HV_GET,HV_READY,HV_STOP,HV_EMERGENCY,LAB_EMERGENCY,HV_COMPACT,HV_RESTORE,HV_REFRESH,HV_SWITCHES,DBI_SCAN,DBI_BUILD,TOOL_VHDX,TOOL_WIM,TOOL_ESD,CLEAN_BASE,HV_CHECK,TOOL_PREP_VHDX,HV_DOWNLOAD,TOOL_AUTO,CAT_WIN10,CAT_WIN11,CAT_21H2,CAT_SAVE,CAT_CLEAR,CAT_GET,CAT_FILE,CAT_IMPORT,CAT_ISO,CAT_EXPORT,CAT_REMOTE,CAT_BUILD,CAT_RECOVER,CAT_CONFIG,CAT_URL,CAT_HASH,CAT_SIZE]{let h=get(id);if h!=0{EnableWindow(h,(!busy) as i32);}}
        render_operation();
    }
    unsafe fn start_worker(h:H,id:usize)->Result<(),String>{
        if (*APP).worker.is_some(){return Err("A VM operation is already in progress".into())}
        if id==CLEAN_BASE{message(h,tr("Очистка компонентов выполняется только внутри доверенной гостевой Windows. После выключения VM используйте «Сжать VHDX».","Очищення компонентів виконується лише у довіреній гостьовій Windows. Після вимкнення VM використайте «Стиснути VHDX».","Run component cleanup inside the trusted guest. Shut the VM down, then use Compact VHDX."));return Ok(())}
        // Only explicitly requested Hyper-V operations ask for administrator
        // privileges. Normal Sandbox, guest observers, and ordinary UI remain
        // unelevated; only the separately confirmed Basic Session change can alter host policy.
        if !matches!(id,DBI_SCAN|DBI_BUILD|TOOL_VHDX|TOOL_WIM|TOOL_ESD|HV_CHECK|CAT_REMOTE)&&!hyper::elevated_admin(){
            let q=tr("Для управления Hyper-V нужны права администратора. Открыть отдельное окно от администратора? После подтверждения UAC повторите нужную операцию в новом окне. Текущее окно и ваши данные не будут закрыты.","Для керування Hyper-V потрібні права адміністратора. Відкрити окреме вікно від адміністратора? Після підтвердження UAC повторіть дію в новому вікні. Поточне вікно та дані не буде закрито.","Hyper-V management requires administrator privileges. Open a separate elevated window? After the UAC prompt, repeat the operation in the new window. The existing window and its data will stay open.");
            if MessageBoxW(h,wide(q).as_ptr(),wide("Hyper-V").as_ptr(),0x124)==6{
                let exe=std::env::current_exe().map_err(hyper::err)?;
                let path=wide(&exe.to_string_lossy());
                let result=ShellExecuteW(h,wide("runas").as_ptr(),path.as_ptr(),ptr::null(),ptr::null(),1);
                if result<=32{return Err(format!("Administrator launch not completed (ShellExecute {result}). No Hyper-V operation was started."))}
            }
            return Ok(())
        }
        if id==CAT_REMOTE{
            (*APP).public_entry=None;(*APP).public_mode=(*APP).selected_hv;
            text(CAT_STATE,tr("Проверяю публичный каталог…","Перевіряю публічний каталог…","Checking public catalog…"));
        }
        let req=match hv_request(id,h)?{Some(x)=>x,None=>return Ok(())};let (tx,rx)=mpsc::channel();
        let cancel=Arc::new(AtomicBool::new(false));(*APP).cancel=Some(cancel.clone());(*APP).cancel_enabled=matches!(id,HV_GET|HV_MEDIA|DBI_SCAN|DBI_BUILD|TOOL_VHDX|TOOL_WIM|TOOL_ESD|TOOL_PREP_VHDX|CAT_EXPORT|CAT_REMOTE|CAT_BUILD|CAT_RECOVER);
        (*APP).operation_target=(*APP).selected_hv;(*APP).last_error.clear();(*APP).worker=Some(rx);operation_status(tr("Подготовка операции…","Підготовка операції…","Preparing operation…").to_owned());set_busy(true);SetTimer(h,5,100,0);
        std::thread::spawn(move||{let progress=|s:String|{let _=tx.send(WorkerEvent::Progress(s));};
            let select=|items:Vec<media::Choice>|->Result<u32,String>{let (sx,rx)=mpsc::sync_channel(1);tx.send(WorkerEvent::Pick(items,sx)).map_err(hyper::err)?;rx.recv().map_err(hyper::err)?.ok_or("Image selection cancelled".into())};
            let res=(||->Result<String,String>{
                if id==HV_CHECK{return Ok(hyper::diagnostics());}
                if id==CAT_REMOTE{
                    let (entry,source)=catalog::public_fetch(&req.mode,&progress,&cancel)?;
                    if cancel.load(Ordering::Relaxed){return Err("Catalog check cancelled".into())}
                    tx.send(WorkerEvent::PublicCatalog(entry,source)).map_err(hyper::err)?;
                    return Ok(String::new())
                }
                let _lock=hyper::lock()?;
                if matches!(id,DBI_SCAN|DBI_BUILD){return dbi::from_media(&req.mode,&req.path.ok_or("Missing WIM/ISO")?,id==DBI_BUILD,&progress,&select,&cancel);}
                let _com=if matches!(id,TOOL_VHDX|TOOL_WIM|TOOL_ESD){None}else{Some(wmi::Apartment::init()?)};
                let hv=if matches!(id,TOOL_VHDX|TOOL_WIM|TOOL_ESD){None}else{Some(Hv::new()?)};
                if matches!(id,TOOL_VHDX|TOOL_WIM|TOOL_ESD){
                    let base=hyper::root()?.parent().ok_or("Data path")?.join("Downloads");fs::create_dir_all(&base).map_err(hyper::err)?;hyper::safe_dir(&base)?;
                    if req.personal&&id==TOOL_VHDX{
                        if let Some(path)=download::reuse_vhdx(&base,&req.hash,req.expected,0,0,&progress,&cancel)?{
                            return Ok(format!("Verified personal VHDX already available (no duplicate download).\n{}",path.display()))
                        }
                        let folder=base.join(hyper::unique());fs::create_dir(&folder).map_err(hyper::err)?;
                        let path=download::personal_vhdx(&req.url,&req.hash,req.expected,&req.mode,&folder,&progress,&cancel)?;
                        return Ok(format!("Personal VHDX downloaded and SHA-256 verified. No VM was created.\n{}",path.display()))
                    }
                    let folder=base.join(hyper::unique());fs::create_dir(&folder).map_err(hyper::err)?;
                    let ext=if id==TOOL_VHDX{"vhdx"}else if id==TOOL_WIM{"wim"}else{"esd"};
                    let path=download::custom(&req.url,&req.hash,ext,&req.mode,&folder,&progress,&cancel)?;
                    return Ok(format!("Verified image downloaded. Use a bootable ISO for installation; VHDX files can be imported, WIM files can be analyzed in Dynamic Base Lab.\n{}",path.display()))
                }
                let hv=hv.ok_or("Hyper-V initialization was not completed")?;
                if matches!(id,HV_IMPORT|HV_MEDIA|HV_GET|TOOL_PREP_VHDX){
                    if let Some(old)=hv.retry_candidate(&req.mode)?{
                        let (sx,rx)=mpsc::sync_channel(1);tx.send(WorkerEvent::ConfirmRetry(old.clone(),sx)).map_err(hyper::err)?;
                        if !rx.recv().map_err(hyper::err)?||cancel.load(Ordering::Relaxed){return Ok("Retry cancelled. The old profile is unchanged.".into())}
                        // Recheck the old selection and VM state after approval.
                        if hv.retry_candidate(&req.mode)?.as_ref()!=Some(&old){return Err("Profile changed; retry blocked".into())}
                        let next=hyper::select_retry_folder(&req.mode)?;
                        progress(format!("New attempt: {}. Old VM and files preserved: {}",next.display(),old.display()));
                    }
                    hyper::check_new_folder(&req.mode)?;
                }
                // The earlier error was a host policy prerequisite, not a
                // missing VM. Ask on the UI thread; perform WMI only in worker.
                if matches!(id,HV_GET|HV_MEDIA|TOOL_PREP_VHDX|GO_BACKEND|GO_LAB|CAT_BUILD){
                    if matches!(id,GO_BACKEND|GO_LAB){let _=Profile::load(&req.mode)?;}
                    if hv.enhanced_allowed()?{
                        let (sx,rx)=mpsc::sync_channel(1);
                        tx.send(WorkerEvent::ConfirmBasic(sx)).map_err(hyper::err)?;
                        let approved=rx.recv().map_err(hyper::err)?;
                        if !approved||cancel.load(Ordering::Relaxed){return Ok("Operation cancelled. Hyper-V policy not changed.".into())}
                        progress("Applying confirmed Basic Session policy and rechecking…".into());
                        hv.disable_enhanced_idle()?;
                    }
                    hv.basic()?;
                }
                if id==CAT_RECOVER{
                    let dest=req.dest.as_ref().ok_or("Missing recovery output")?;
                    let profile=req.path.as_ref().ok_or("Missing builder profile")?;
                    let result=install::recover_image(&hv,&req.mode,profile,dest,&progress,&cancel).map_err(|e|format!("{e} | Builder profile: {} | Output: {}",profile.display(),dest.display()))?;
                    if let Some(dir)=dest.parent(){let _=tx.send(WorkerEvent::BuilderFolder(dir.to_path_buf()));}
                    return Ok(result)
                }
                if id==CAT_BUILD{
                    let dest=req.dest.as_ref().ok_or("Missing output VHDX path")?;
                    let result=install::build_image(&hv,&req.mode,req.path.as_deref(),dest,req.capacity,req.budget,req.ram,req.cpu,&progress,&cancel)?;
                    if let Some(dir)=dest.parent(){let _=tx.send(WorkerEvent::BuilderFolder(dir.to_path_buf()));}
                    return Ok(result)
                }
                if id==TOOL_PREP_VHDX{
                    hv.basic()?; // fail before downloading if host isolation prerequisites are unmet
                    let base=hyper::root()?.parent().ok_or("Data path")?.join("Downloads");fs::create_dir_all(&base).map_err(hyper::err)?;hyper::safe_dir(&base)?;
                    let source=if let Some(path)=download::reuse_vhdx(&base,&req.hash,req.expected,req.ram,req.budget,&progress,&cancel)?{path}else{let stage=base.join(hyper::unique());fs::create_dir(&stage).map_err(hyper::err)?;download::for_vm(&req.url,&req.hash,req.expected,&req.mode,&stage,req.ram,req.budget,&progress,&cancel)?};
                    let stage=source.parent().ok_or("Missing download folder")?.to_owned();
                    let result=(||->Result<Profile,String>{
                        if cancel.load(Ordering::Relaxed){return Err("Cancelled; verified download preserved".into())}
                        progress("Checking standalone VHDX metadata via Hyper-V (no host mount)…".into());
                        let (capacity,fixed)=hv.standalone(&source)?;
                        if cancel.load(Ordering::Relaxed){return Err("Cancelled; verified download preserved".into())}
                        hyper::budget(hyper::size(&source)?.checked_add(req.ram*1048576+2*GB).ok_or("Size overflow")?,req.budget)?;
                        hyper::free(&stage,req.ram*1048576+2*GB)?;
                        let folder=hyper::folder(&req.mode)?;
                        if req.personal{
                            progress("Creating a differencing disk over the verified personal VHDX; original retained…".into());
                            let mut p=media::import(&hv,&req.mode,folder,source.clone(),req.budget,req.ram,req.cpu)?;
                            p.maintenance=true;p.save()?;hv.isolate_unready(&p)?;p.maintenance=false;p.save()?;
                            if cancel.load(Ordering::Relaxed){return Err(format!("Cancelled; VM remains off, files preserved at {}",p.folder.display()))}
                            return Ok(p)
                        }
                        // No duplicate multi-GiB base: move only the newly downloaded file.
                        hyper::move_new(&source,&folder.join("system.vhdx"))?;
                        fs::copy(stage.join("source.txt"),folder.join("source.txt")).map_err(hyper::err)?;
                        if cancel.load(Ordering::Relaxed){return Err(format!("Cancelled; verified image preserved at {}",folder.display()))}
                        progress("Creating powered-off Hyper-V VM, no host disk attachment…".into());
                        let mut p=hv.create(&req.mode,folder,None,capacity,req.budget,fixed,req.ram,req.cpu)?;
                        p.maintenance=true;p.save()?;hv.isolate_unready(&p)?;p.maintenance=false;p.save()?;
                        if cancel.load(Ordering::Relaxed){return Err(format!("Cancelled; VM remains off, files preserved at {}",p.folder.display()))}
                        Ok(p)
                    })();
                    let p=result.map_err(|e|format!("{e} | Download logs: {} | Profile: {}",stage.display(),hyper::profile_folder(&req.mode).map(|r|r.display().to_string()).unwrap_or_default()))?;
                    return Ok(format!("{}: verified VHDX prepared. No ISO, VM remains off. Start Hyper-V, check winver and first-run setup in the guest (network disabled), power off, then mark Setup complete.",p.name()))
                }
                if id==HV_SWITCHES{let mut switches=Vec::new();for sw in hv.scope.query("SELECT * FROM Msvm_VirtualEthernetSwitch")?{switches.push(sw.text("ElementName")?);}switches.sort();switches.dedup();tx.send(WorkerEvent::Switches(switches)).map_err(hyper::err)?;return Ok(String::new())}
                if matches!(id,HV_IMPORT|HV_MEDIA|HV_GET){
                    if matches!(id,HV_MEDIA|HV_GET){hv.basic()?;}
                    // Preflight before any VM directory or multi-GiB download.
                    // A failed or cancelled transfer must not block the next attempt.
                    let root=hyper::root()?;
                    let reserve=if matches!(id,HV_MEDIA|HV_GET){
                        progress("1/4 • Checking Hyper-V, disk budget and free space…".into());
                        install::preflight(&req.mode,&root,req.capacity,req.budget,req.fixed,req.ram)?
                    }else{0};
                    let official_iso=if id==HV_GET{
                        let base=root.parent().ok_or("Data path")?.join("Downloads");fs::create_dir_all(&base).map_err(hyper::err)?;hyper::safe_dir(&base)?;
                        if let Some(iso)=download::reuse_pinned(&req.mode,&base,reserve,&progress,&cancel)?{Some(iso)}
                        else{
                            let d=base.join(hyper::unique());fs::create_dir(&d).map_err(hyper::err)?;
                            progress("2/4 • Downloading Microsoft Evaluation ISO…".into());
                            match download::get(&req.mode,&d,reserve,&progress,&cancel){
                                Ok(iso)=>Some(iso),
                                Err(e)=>{let _=fs::remove_dir(&d);return Err(format!("{e} | No new VM was created. Retry or choose a trusted bootable ISO. Download folder: {}",d.display()))}
                            }
                        }
                    }else{None};
                    if cancel.load(Ordering::Relaxed){return Err("Cancelled before creating VM. Completed download, if any, was preserved.".into())}
                    if matches!(id,HV_GET|HV_MEDIA){install::preflight(&req.mode,&root,req.capacity,req.budget,req.fixed,req.ram)?;}
                    let folder=hyper::folder(&req.mode)?;
                    let result=(||->Result<Profile,String>{
                        if id==HV_IMPORT{media::import(&hv,&req.mode,folder.clone(),req.path.ok_or("Missing VHDX")?,req.budget,req.ram,req.cpu)}
                        else{
                            let iso=if id==HV_GET{official_iso.ok_or("Missing downloaded ISO")?}else{req.path.ok_or("Missing ISO")?};
                            progress("3/4 • Preparing the new isolated VM without mounting host disks…".into());
                            install::prepare(&hv,&req.mode,folder.clone(),&iso,req.capacity,req.budget,req.fixed,req.ram,req.cpu,id==HV_GET,None,&progress,&cancel)
                        }
                    })();
                    let p=result.map_err(|e|format!("{e} | New files/logs: {}",folder.display()))?;
                    return Ok(if id==HV_IMPORT{format!("{}: VHDX imported. Start, finish setup, power off, then mark ready.",p.name())}else{format!("{}: 4/4 • VM powered on; DVD first. Focus VMConnect and press Space at the DVD boot prompt. Do not press a key after first reboot. Finish Setup, verify winver, power off and mark ready.",p.name())})
                }
                let mut p=Profile::load(&req.mode)?;
                match id{
                    CAT_EXPORT=>catalog::export(&hv,&p,&req.path.ok_or("Missing export file")?,&progress,&cancel),
                    GO_BACKEND|GO_LAB=>{progress("Validating VM, resources and isolation…".into());if id==GO_BACKEND&&install::pending(&p)&&!p.ready{let _=tx.send(WorkerEvent::CancelEnabled(true));}hv.start(&mut p,req.ram,req.cpu,req.net,&req.switch,req.reset,id==GO_LAB,req.budget,req.cam,req.mic,req.files,&progress,&cancel)?;Ok(if id==GO_LAB{"Protected VM started. Inside guest open the read-only Observer DVD and run Observer.exe --guest-lab (then Start watching)."}else{"VM start requested; VMConnect opened"}.into())},
                    HV_READY=>{if install::auto_pending(&p){return Err("Interrupted automatic builder; cannot mark ready".into())}if !hv.off(&p)?||p.maintenance||p.lab{return Err("VM not safely powered off".into())}if install::pending(&p){hv.finish_setup(&mut p)?;}else{p.ready=true;p.save()?;}Ok("Profile marked ready; setup DVDs detached when present".into())},
                    HV_STOP=>{hv.stop(&p,false)?;Ok("Guest shutdown requested".into())},
                    HV_EMERGENCY|LAB_EMERGENCY=>{hv.stop(&p,true)?;Ok("Emergency power off confirmed".into())},
                    HV_RESTORE=>{hv.reset(&mut p)?;Ok("Checkpoint restore completed".into())},
                    HV_COMPACT|CLEAN_BASE=>{let before=p.used()?;hv.compact(&mut p,id==CLEAN_BASE)?;Ok(format!("Compaction {:.2} → {:.2} GiB",before as f64/GB as f64,p.used()? as f64/GB as f64))},
                    HV_REFRESH=>Ok(format!("{} • {} • {:.1} GiB / {:.1} GiB capacity",if hv.off(&p)?{"Off"}else{"Active"},if p.ready{"Ready"}else{"Setup required"},p.used()? as f64/GB as f64,p.capacity as f64/GB as f64)),
                    _=>Err("Unknown operation".into())
                }
            })();
            let _=tx.send(WorkerEvent::Done(res,id));
        });Ok(())
    }
    unsafe fn ask_choice(h:H,items:Vec<media::Choice>)->Option<u32>{
        for (n,c) in items.iter().enumerate(){let txt=format!("{} / {} • Index {}\n{}\n{:.2} GiB\n\nYes = select this edition; No = next; Cancel = cancel.",n+1,items.len(),c.index,c.name,c.bytes as f64/GB as f64);
            match MessageBoxW(h,wide(&txt).as_ptr(),wide("Windows image selection").as_ptr(),0x123){6=>return Some(c.index),7=>continue,_=>return None}
        }None
    }
    unsafe fn worker_poll(h:H){let mut events=Vec::new();let mut disconnected=false;if let Some(rx)=(*APP).worker.as_ref(){loop{match rx.try_recv(){Ok(e)=>events.push(e),Err(mpsc::TryRecvError::Empty)=>break,Err(mpsc::TryRecvError::Disconnected)=>{disconnected=true;break}}}}
        if disconnected&&!events.iter().any(|e|matches!(e,WorkerEvent::Done(..))){events.push(WorkerEvent::Done(Err("Worker stopped unexpectedly. Inspect the owned VM and preserved files in Hyper-V Manager before retrying.".into()),0));}
        for event in events{match event{
            WorkerEvent::BuilderFolder(dir)=>{if hyper::safe_dir(&dir).is_ok(){ShellExecuteW(h,wide("open").as_ptr(),wide(&dir.to_string_lossy()).as_ptr(),ptr::null(),ptr::null(),1);}},
            WorkerEvent::Progress(s)=>{if !(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false){operation_status(s);}},
            WorkerEvent::Pick(items,tx)=>{let selection=ask_choice(h,items);let _=tx.send(selection);},
            WorkerEvent::Switches(items)=>{if items.is_empty(){message(h,"No virtual switches found. Disable networking or create a switch in Hyper-V Manager.");}else{for (i,s) in items.iter().enumerate(){match MessageBoxW(h,wide(&format!("{} / {}\n{s}\nUse this switch?",i+1,items.len())).as_ptr(),wide("Hyper-V switch").as_ptr(),0x123){6=>{text(HV_SWITCH,s);break},7=>continue,_=>break}}}},
            WorkerEvent::CancelEnabled(v)=>{(*APP).cancel_enabled=v;render_operation();},
            WorkerEvent::ConfirmRetry(old,tx)=>{
                let prompt=format!("{}\n\n{}",
                    tr("Найдена незавершённая VM. Создать новую попытку в отдельной папке? Старые диски и VM останутся нетронутыми. Лаунчер выберет новую попытку; старой VM управляйте через Hyper-V Manager. Все VM должны быть выключены.","Знайдено незавершену VM. Створити нову спробу в окремій папці? Старі диски та VM залишаться недоторканими; керуйте старою VM через Hyper-V Manager. Усі VM мають бути вимкнені.","Incomplete profile found. Create a fresh attempt in a separate folder? Old disks and VMs remain untouched. WSM will select the new attempt; manage the old VM via Hyper-V Manager. All VMs must be off."),
                    old.display());
                let yes=!(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false)&&MessageBoxW(h,wide(&prompt).as_ptr(),wide("Hyper-V • Retry").as_ptr(),0x134)==6;let _=tx.send(yes);
            },
            WorkerEvent::ConfirmBasic(tx)=>{
                let yes=!(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false)&&MessageBoxW(h,wide(tr(
                    "На хосте включён расширенный сеанс Hyper-V, даже если виртуальных машин нет. Для защиты дисков, камеры, микрофона и буфера обмена требуется обычный сеанс.\n\nОтключить «Разрешить расширенный сеанс» в глобальной политике Hyper-V? Это действует на ВСЕ VM этого компьютера. Лаунчер проверит, что они выключены; другие настройки не изменятся. Позже можно включить режим вручную в диспетчере Hyper-V.\n\nДа — отключить и продолжить; Нет — отменить операцию.",
                    "На хості ввімкнено розширений сеанс Hyper-V, навіть якщо VM немає. Для захисту дисків, камери, мікрофона та буфера обміну потрібен звичайний сеанс.\n\nВимкнути дозвіл розширеного сеансу в глобальній політиці Hyper-V? Це діє на ВСІ VM комп’ютера. Лаунчер перевірить, що вони вимкнені; інші налаштування не зміняться. Режим можна ввімкнути вручну пізніше.\n\nТак — вимкнути й продовжити; Ні — скасувати.",
                    "Enhanced Session is enabled on the host even when no VM exists. Basic Session prevents local-device redirection.\n\nDisable Allow enhanced session mode in the HOST-WIDE Hyper-V policy? This affects ALL VMs on this computer. WSM will verify that they are off and leave other settings unchanged. You can re-enable it later in Hyper-V Manager.\n\nYes — disable and continue; No — cancel."
                )).as_ptr(),wide("Hyper-V • Basic Session").as_ptr(),0x134)==6;
                let _=tx.send(yes);
            },
            WorkerEvent::PublicCatalog(entry,source)=>{
                if !(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false){
                    let target=(*APP).operation_target;
                    if let Some(e)=entry{
                        
                        let s=format!("{} • {} • {:.2} GiB • SHA-256 • {}",source,if mega::is_url(&e.entry.url){"MEGA"}else{"HTTPS"},e.bytes as f64/GB as f64,tr("Образ доступен","Образ доступний","Image available"));
                        text(CAT_STATE,&s);operation_status(s);(*APP).public_entry=Some((target,e));
                    }else{
                        let s=format!("{source}: {}",tr("VHDX ещё не опубликован. Можно создать образ из ISO или импортировать свой.","VHDX ще не опубліковано. Можна створити образ з ISO або імпортувати свій.","VHDX not published yet. Create from ISO or import your own."));
                        text(CAT_STATE,&s);operation_status(s);
                    }
                }
            },
            WorkerEvent::Done(res,origin)=>{let prepare=origin==CAT_REMOTE&&res.is_ok()&&(*APP).tab==108&&(*APP).public_entry.as_ref().map(|(t,_)|*t==(*APP).selected_hv).unwrap_or(false)&&!(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false);(*APP).worker=None;(*APP).cancel=None;(*APP).cancel_enabled=false;KillTimer(h,5);set_busy(false);
                
                match res{Ok(s)=>{if !s.is_empty(){operation_status(s.clone());if matches!(origin,DBI_SCAN|DBI_BUILD|TOOL_VHDX|HV_CHECK|TOOL_PREP_VHDX|CAT_EXPORT|CAT_BUILD|CAT_RECOVER){message(h,&s);}}},Err(e)=>{(*APP).last_error=e.clone();operation_status(tr("Операция не завершена. Подробности — в настройках → диагностика.","Операцію не завершено. Подробиці — в налаштуваннях → діагностика.","Operation incomplete. See Settings → Copy diagnostics.").to_owned());message(h,&e);}}
                update_view();if prepare{if let Err(e)=start_worker(h,TOOL_PREP_VHDX){message(h,&e);}}
                if matches!(origin,GO_BACKEND|GO_LAB|HV_GET|HV_MEDIA)&&!(*APP).budget_watch{(*APP).budget_watch=true;SetTimer(h,6,4000,0);}
            },WorkerEvent::Monitor(_)=>{}
        }}
    }
    unsafe fn budget_poll(h:H){
        if let Some(rx)=(*APP).monitor.as_ref(){match rx.try_recv(){Ok(WorkerEvent::Monitor(result))=>{(*APP).monitor=None;match result{Ok((active,s))=>{if !s.is_empty(){text(HV_STATE,&s);message(h,&s);}if !active{KillTimer(h,6);(*APP).budget_watch=false;}},Err(e)=>{text(HV_STATE,&format!("Monitor: {e}"));}}},Err(mpsc::TryRecvError::Disconnected)=>{(*APP).monitor=None;},_=>{}}return}
        if (*APP).worker.is_some(){return;}let folder=match hyper::root(){Ok(p)=>p,Err(_)=>return};if !folder.exists(){KillTimer(h,6);(*APP).budget_watch=false;return;}
        let (tx,rx)=mpsc::channel();(*APP).monitor=Some(rx);
        std::thread::spawn(move||{
            let result=(||->Result<(bool,String),String>{let _lock=hyper::lock()?;let mut profiles=Vec::new();for mode in ["win10","win11","win11-21h2"]{if let Ok(p)=Profile::load(mode){if p.lab||p.budget!=0||!p.snapshot.is_empty()||install::pending(&p){profiles.push(p)}}}
                if profiles.is_empty(){return Ok((false,String::new()))}
                let _com=wmi::Apartment::init()?;let hv=Hv::new()?;let mut active=false;
                for mut p in profiles{
                    if hv.off(&p)?{
                        if !p.snapshot.is_empty()&&!p.maintenance{hv.reset(&mut p)?;return Ok((true,format!("Session reset completed: {}",p.mode)))}
                        continue
                    }
                    active=true;
                    if p.lab{if let Err(e)=hv.verify_lab(&p){hv.stop(&p,true)?;return Ok((true,format!("LAB isolation check failed; emergency power off confirmed: {e}")))}}
                    if install::pending(&p){if let Err(e)=hv.basic(){hv.stop(&p,true)?;return Ok((true,format!("Installation VM stopped: Basic Session policy no longer verified. {e}")))}}
                    if install::pending(&p)&&hyper::free(&p.folder,2*GB).is_err(){hv.stop(&p,true)?;return Ok((true,"Installation VM stopped: low host free space. Incomplete files preserved.".into()))}
                    if p.budget!=0{match p.used().and_then(|used|hyper::budget(used,p.budget)){Err(e)=>{hv.stop(&p,p.lab||install::pending(&p))?;return Ok((true,format!("Host budget/visibility threshold: shutdown requested for {}: {e}",p.mode)))},Ok(())=>{}}}
                }
                Ok((active,String::new()))
            })();let _=tx.send(WorkerEvent::Monitor(result));
        });
    }
    unsafe fn add(class:&str,label:&str,id:usize,group:u8,style:u32,x:i32,y:i32,w:i32,height:i32){
        let hwnd=(*APP).hwnd;let instance=(*APP).instance;
        let h=CreateWindowExW(0,wide(class).as_ptr(),wide(label).as_ptr(),WS_CHILD|style,x,y,w,height,hwnd,id as H,instance,ptr::null_mut());
        if h!=0{
            if class=="BUTTON"&&style&0xf==OWNER{SetWindowSubclass(h,Some(button_proc),id,0);}
            let font=if id==TITLE{(*APP).title_font}else{(*APP).font};
            SendMessageW(h,WM_SETFONT,font as W,1);
            (&mut (*APP).controls).push(Control{h,id,group,x,y,w,height});
        }
    }
    unsafe fn initialise(){
        if !(*APP).guest{for i in 0..9{add("BUTTON",name(TAB_FIRST+i),TAB_FIRST+i,ALL,WS_TABSTOP|OWNER,18,108+i as i32*45,230,39);}}
        add("STATIC","Sandbox Manager",250,ALL|GUEST,0,76,23,179,31);
        add("STATIC","v3.3.0-rc.15 • Rust",251,ALL|GUEST,0,76,55,177,27);
        add("STATIC","",HOST,ALL|GUEST,0,286,29,540,33);
        add("BUTTON","",MEM_REFRESH,ALL,WS_TABSTOP|OWNER,830,25,138,35);
        add("STATIC","",TITLE,ALL|GUEST,0,286,85,682,50);
        add("STATIC","",INFO,ALL|GUEST,0,286,146,682,64);
        add("BUTTON","F11",FULL,ALL|GUEST,WS_TABSTOP|OWNER,18,608,230,33);
        if !(*APP).guest{add("STATIC","",OP_STATUS,ALL,0,18,523,230,43);add("BUTTON","Cancel",CANCEL_WORK,ALL,WS_TABSTOP|OWNER,18,569,230,35);EnableWindow(get(CANCEL_WORK),0);}
        refresh_memory();update_view();update_snow();
    }
    unsafe fn ensure_group(group:u8){
        if (*APP).built&group!=0{return;}(*APP).built|=group;
        match group{
            NATIVE=>{        add("STATIC","",252,NATIVE,0,286,258,250,35);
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
},HYPER=>{        add("STATIC","",281,HYPER,0,286,213,115,24);add("EDIT","2048",HV_RAM,HYPER,WS_TABSTOP|WS_BORDER|0x2000,405,211,100,29);
        add("STATIC","vCPU",282,HYPER,0,526,213,60,24);add("EDIT","2",HV_CPU,HYPER,WS_TABSTOP|WS_BORDER|0x2000,589,211,65,29);
        add("STATIC","",283,HYPER,0,671,213,190,24);add("EDIT",if (*APP).selected_hv==102{"40"}else{"64"},HV_CAP,HYPER,WS_TABSTOP|WS_BORDER|0x2000,871,211,97,29);
        add("STATIC","",284,HYPER,0,286,253,195,24);add("EDIT","0",HV_BUD,HYPER,WS_TABSTOP|WS_BORDER|0x2000,485,251,100,29);
        add("BUTTON","",HV_FIXED,HYPER,WS_TABSTOP|3,605,251,360,30);
        add("BUTTON","",HV_NET,HYPER,WS_TABSTOP|3,286,292,160,30);add("EDIT","Default Switch",HV_SWITCH,HYPER,WS_TABSTOP|WS_BORDER,450,292,365,30);add("BUTTON","",HV_SWITCHES,HYPER,WS_TABSTOP|OWNER,824,292,144,30);
        add("BUTTON","",HV_CAM,HYPER,WS_TABSTOP|3,286,324,195,29);
        add("BUTTON","",HV_MIC,HYPER,WS_TABSTOP|3,491,324,195,29);add("BUTTON","",HV_CLIP,HYPER,WS_TABSTOP|3,694,324,274,29);
        add("BUTTON","",HV_RESET,HYPER,WS_TABSTOP|3,286,354,682,29);
        SendMessageW(get(HV_RESET),BM_SETCHECK,1,0);
        for id in [HV_CAM,HV_MIC,HV_CLIP]{EnableWindow(get(id),0);}
        add("STATIC","",HV_STATE,HYPER,0,286,386,682,43);
        for (id,x,y,w) in [(GO_BACKEND,286,431,330),(HV_STOP,626,431,342),(HV_GET,286,477,218),(HV_IMPORT,514,477,218),(HV_MEDIA,742,477,226),(HV_READY,286,523,218),(HV_RESTORE,514,523,218),(HV_COMPACT,742,523,226),(HV_EMERGENCY,286,569,218),(HV_MANAGER,514,569,218),(HV_REFRESH,742,569,226)]{add("BUTTON","",id,HYPER,WS_TABSTOP|OWNER,x,y,w,40);}

add("BUTTON","",HV_DOWNLOAD,HYPER,WS_TABSTOP|OWNER,286,613,682,32);
},LAB=>{
        for (id,x,y,w) in [(LAB_NATIVE,286,211,330),(GO_LAB,626,211,342),(LAB_OPEN_LOGS,286,246,218),(LAB_DISK,514,246,218),(LAB_COMMAND,742,246,226),(LAB_IMPORT,286,281,218),(LAB_LEGACY,514,281,218),(LAB_RUN_APP,742,281,226),(LAB_AUDIT,286,316,330),(LAB_EMERGENCY,626,316,342)]{add("BUTTON","",id,LAB,WS_TABSTOP|OWNER,x,y,w,31);}
        add("STATIC","",LAB_VM_STATUS,LAB,0,286,352,682,29);
},GUEST=>{        let folder=std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p|p.join("Desktop").to_string_lossy().into_owned()).unwrap_or_default();
        add("EDIT",&folder,G_FOLDER,GUEST,WS_TABSTOP|WS_BORDER,286,211,682,35);
        add("BUTTON","",G_START,GUEST,WS_TABSTOP|OWNER,286,252,220,36);
        add("BUTTON","",G_STOP,GUEST,WS_TABSTOP|OWNER,516,252,220,36);
        add("BUTTON","",G_SAVE,GUEST,WS_TABSTOP|OWNER,746,252,222,36);
        add("BUTTON","Auto-off (guest only)",G_AUTO,GUEST,WS_TABSTOP|3,286,294,682,24);
        add("STATIC","Files / 5s",313,GUEST,0,286,320,130,27);add("EDIT","100",G_FILE_LIMIT,GUEST,WS_TABSTOP|WS_BORDER|0x2000,420,318,85,28);
        add("STATIC","ACL / 5s",314,GUEST,0,520,320,130,27);add("EDIT","20",G_ACL_LIMIT,GUEST,WS_TABSTOP|WS_BORDER|0x2000,653,318,85,28);
        add("BUTTON","",G_APP,GUEST,WS_TABSTOP|OWNER,746,318,222,31);
},SETTINGS=>{        add("BUTTON","Русский",LANG_RU,SETTINGS,WS_TABSTOP|OWNER,286,238,209,42);
        add("BUTTON","Українська",LANG_UK,SETTINGS,WS_TABSTOP|OWNER,505,238,209,42);
        add("BUTTON","English",LANG_EN,SETTINGS,WS_TABSTOP|OWNER,724,238,209,42);
        add("BUTTON","",GLASS,SETTINGS,WS_TABSTOP|3,286,288,650,30);
        add("STATIC","",QUALITY,SETTINGS,0,286,322,650,24);
        for i in 0..3{add("BUTTON",quality_name(i),LIGHT+i,SETTINGS,WS_TABSTOP|OWNER,286+219*i as i32,352,209,42);}
        add("BUTTON","",ANIM,SETTINGS,WS_TABSTOP|3,286,409,315,32);
        add("BUTTON","",HOVER,SETTINGS,WS_TABSTOP|3,610,409,345,32);
        add("BUTTON","",WINTER,SETTINGS,WS_TABSTOP|3,286,449,315,32);
        add("BUTTON","",SNOW,SETTINGS,WS_TABSTOP|3,610,449,345,32);
        add("BUTTON","",PREVIEW,SETTINGS,OWNER,286,485,650,45);EnableWindow(get(PREVIEW),0);
        add("BUTTON","",REM_WINDOW,SETTINGS,WS_TABSTOP|3,286,536,335,28);add("BUTTON","",REM_SYSTEM,SETTINGS,WS_TABSTOP|3,625,536,330,28);
        add("BUTTON","",OPEN_DATA,SETTINGS,WS_TABSTOP|OWNER,286,570,218,37);add("BUTTON","",COPY_DIAG,SETTINGS,WS_TABSTOP|OWNER,514,570,218,37);add("BUTTON","GitHub",GITHUB,SETTINGS,WS_TABSTOP|OWNER,742,570,226,37);
        SendMessageW(get(REM_WINDOW),BM_SETCHECK,(*APP).remember_window as W,0);SendMessageW(get(REM_SYSTEM),BM_SETCHECK,(*APP).remember_system as W,0);
        for (id,on) in [(GLASS,(*APP).glass),(ANIM,(*APP).animated),(HOVER,(*APP).hover_anim),(WINTER,(*APP).winter),(SNOW,(*APP).snow)]{SendMessageW(get(id),BM_SETCHECK,on as W,0);}
},TOOLS=>{        add("STATIC","HTTPS / MEGA (VHDX)",315,TOOLS,0,286,209,680,23);add("EDIT","",TOOL_URL,TOOLS,WS_TABSTOP|WS_BORDER,286,234,682,32);
        add("STATIC","SHA-256",316,TOOLS,0,286,271,680,22);add("EDIT","",TOOL_HASH,TOOLS,WS_TABSTOP|WS_BORDER,286,295,682,32);
        for (id,x,w) in [(TOOL_VHDX,286,218),(TOOL_WIM,514,218),(TOOL_ESD,742,226)]{add("BUTTON","",id,TOOLS,WS_TABSTOP|OWNER,x,336,w,39);}
        add("BUTTON","",DBI_SCAN,TOOLS,WS_TABSTOP|OWNER,286,385,330,39);add("BUTTON","",DBI_BUILD,TOOLS,WS_TABSTOP|OWNER,626,385,342,39);
        add("BUTTON","",CLEAN_BASE,TOOLS,WS_TABSTOP|OWNER,286,434,330,39);add("BUTTON","",HV_CHECK,TOOLS,WS_TABSTOP|OWNER,626,434,342,39);add("BUTTON","",PROFILE_FOLDER,TOOLS,WS_TABSTOP|OWNER,286,483,330,39);
        add("BUTTON","",TOOL_PREP_VHDX,TOOLS,WS_TABSTOP|OWNER,626,483,342,39);add("BUTTON","",TOOL_AUTO,TOOLS,WS_TABSTOP|OWNER,286,532,682,37);add("BUTTON","",TOOL_ISO_SOURCE,TOOLS,WS_TABSTOP|OWNER,286,575,330,32);add("BUTTON","",TOOL_VM_SOURCE,TOOLS,WS_TABSTOP|OWNER,626,575,342,32);add("STATIC","",TOOL_STATUS,TOOLS,0,286,610,682,36);
},CATALOG|PERSONAL=>{
        (*APP).built|=CATALOG|PERSONAL;
        for (id,x,w) in [(CAT_WIN10,286,218),(CAT_WIN11,514,218),(CAT_21H2,742,226)]{add("BUTTON","",id,CATALOG|PERSONAL,WS_TABSTOP|OWNER,x,209,w,38);}
        add("STATIC","",CAT_STATE,CATALOG,0,286,260,682,53);
        add("BUTTON","",CAT_REMOTE,CATALOG,WS_TABSTOP|OWNER,286,323,682,45);
        add("BUTTON","",CAT_ISO,CATALOG,WS_TABSTOP|OWNER,286,381,330,42);
        add("BUTTON","",CAT_BUILD,CATALOG,WS_TABSTOP|OWNER,626,381,342,42);
        add("BUTTON","",CAT_RECOVER,CATALOG,WS_TABSTOP|OWNER,286,436,330,42);
        add("BUTTON","",CAT_EXPORT,CATALOG,WS_TABSTOP|OWNER,626,436,342,42);
        add("STATIC","",PERSONAL_STATE,PERSONAL,0,286,252,682,36);
        add("STATIC","HTTPS / MEGA URL",346,PERSONAL,0,286,294,682,21);
        add("EDIT","",CAT_URL,PERSONAL,WS_TABSTOP|WS_BORDER,286,317,682,30);
        add("STATIC","SHA-256",347,PERSONAL,0,286,353,682,21);
        add("EDIT","",CAT_HASH,PERSONAL,WS_TABSTOP|WS_BORDER,286,375,682,30);
        add("STATIC","",CAT_SIZE_LABEL,PERSONAL,0,286,411,340,24);
        add("EDIT","",CAT_SIZE,PERSONAL,WS_TABSTOP|WS_BORDER|0x2000,630,407,338,30);
        for (id,x,w) in [(CAT_SAVE,286,218),(CAT_CLEAR,514,218),(CAT_CONFIG,742,226)]{add("BUTTON","",id,PERSONAL,WS_TABSTOP|OWNER,x,446,w,34);}
        add("BUTTON","",CAT_FILE,PERSONAL,WS_TABSTOP|OWNER,286,490,330,38);
        add("BUTTON","",CAT_GET,PERSONAL,WS_TABSTOP|OWNER,626,490,342,38);
        add("BUTTON","",CAT_IMPORT,CATALOG|PERSONAL,WS_TABSTOP|OWNER,286,540,682,38);
        add("STATIC","",CAT_PROGRESS,CATALOG|PERSONAL,0,286,596,682,48);
},_=>{}
        }
        if matches!(group,LAB|GUEST)&&get(LAB_LIST)==0{
            add("EDIT","",LAB_FILTER,LAB|GUEST,WS_TABSTOP|WS_BORDER,286,384,682,28);
            add("STATIC","",LAB_STATUS,LAB|GUEST,0,286,415,682,27);
            add("LISTBOX","",LAB_LIST,LAB|GUEST,WS_TABSTOP|WS_BORDER|WS_VSCROLL|WS_HSCROLL|0x100,286,445,682,181);
            SendMessageW(get(LAB_LIST),LB_SETHORIZONTALEXTENT,2600,0);log_status(false);
        }
        set_busy((*APP).worker.is_some());
    }
    unsafe fn refresh_labels(){
        for i in 0..9{text(TAB_FIRST+i,name(TAB_FIRST+i));}
        for (id,label) in [
            (MEM_REFRESH,tr("Обновить","Оновити","Refresh")),(252,tr("Оперативная память, МБ","Оперативна пам’ять, МБ","Memory, MB")),
            (NET,tr("Интернет","Інтернет","Internet")),(CAM,tr("Камера","Камера","Camera")),(MIC,tr("Микрофон","Мікрофон","Microphone")),(CLIP,tr("Буфер обмена","Буфер обміну","Clipboard")),
            (GO_NATIVE,tr("Запустить Windows Sandbox","Запустити Windows Sandbox","Start Windows Sandbox")),(GO_BACKEND,tr("Запуск Hyper-V","Запуск Hyper-V","Start Hyper-V")),
            (LAB_OPEN_LOGS,tr("Журналы Windows","Журнали Windows","Windows logs")),(LAB_DISK,tr("Дисковая активность","Дискова активність","Disk activity")),(LAB_LEGACY,tr("Observer Rust","Observer Rust","Rust observer")),(LAB_AUDIT,tr("Аудит Windows (без EXE)","Аудит Windows (без EXE)","Windows audit (no EXE)")),(LAB_RUN_APP,tr("EXE в Sandbox","EXE у Sandbox","Stage guest EXE")),(G_APP,tr("Запустить EXE","Запустити EXE","Run guest EXE")),(LAB_NATIVE,tr("Sandbox LAB • C# Observer","Sandbox LAB • C# Observer","Sandbox LAB • C# observer")),(GO_LAB,tr("Защищённый Hyper-V","Захищений Hyper-V","Protected Hyper-V")),(LAB_IMPORT,tr("Импорт XML / TSV","Імпорт XML / TSV","Import XML / TSV")),
            (G_AUTO,tr("Автовыключение гостя при массовых изменениях","Автовимкнення гостя при масових змінах","Guest auto-off on mass changes")),(G_START,tr("Начать наблюдение","Почати спостереження","Start watching")),(G_STOP,tr("Остановить","Зупинити","Stop")),(G_SAVE,tr("Сохранить TSV","Зберегти TSV","Save TSV")),
            (GLASS,tr("Стиль Liquid Glass","Стиль Liquid Glass","Liquid Glass style")),(QUALITY,tr("Качество стекла","Якість скла","Glass quality")),
            (ANIM,tr("Анимации вкладок","Анімації вкладок","Tab animations")),(HOVER,tr("Плавное наведение","Плавне наведення","Hover animations")),
            (WINTER,tr("Зимняя тема","Зимова тема","Winter theme")),(SNOW,tr("Анимация снега","Анімація снігу","Falling snow")),
            (WALL,tr("Выбрать обои…","Обрати шпалери…","Choose wallpaper…")),(WALL_CLEAR,tr("Стандартные","Стандартні","Default")),(289,tr("Метка диска C:","Мітка диска C:","C: volume label")),
            (254,tr("Версия гостя зависит от хоста; CPU и диск управляются самим Sandbox.","Версія гостя залежить від хоста; CPU та диск керуються Sandbox.","Guest OS matches the host; Sandbox controls CPU and disk.")),
            (281,tr("ОЗУ, МБ","ОЗП, МБ","RAM, MB")),(283,tr("Ёмкость, ГиБ","Ємність, ГіБ","Capacity, GiB")),(284,tr("Бюджет, ГиБ (0=нет)","Бюджет, ГіБ (0=ні)","Host budget, GiB (0=off)")),
            (HV_CAM,tr("Камера","Камера","Camera")),(HV_MIC,tr("Микрофон","Мікрофон","Microphone")),(HV_CLIP,tr("Файлы / буфер","Файли / буфер","Files / clipboard")),(HV_SWITCHES,tr("Коммутаторы","Комутатори","Switches")),
            (REM_WINDOW,tr("Запоминать окно","Запам’ятати вікно","Remember window")),(REM_SYSTEM,tr("Запоминать систему","Запам’ятати систему","Remember OS")),(OPEN_DATA,tr("Папка данных","Папка даних","Data folder")),(COPY_DIAG,tr("Копировать диагностику","Копіювати діагностику","Copy diagnostics")),
            (CAT_WIN10,"Windows 10 LTSC 2019"),(CAT_WIN11,"Windows 11"),(CAT_21H2,"Windows 11 21H2"),
            (CAT_SIZE_LABEL,tr("Размер в байтах (необязательно)","Розмір у байтах (необов’язково)","Exact bytes (optional)")),(CAT_CONFIG,tr("Импорт источника","Імпорт джерела","Import source")),
            (CAT_SAVE,tr("Сохранить ссылку","Зберегти посилання","Save source")),(CAT_CLEAR,tr("Убрать ссылку","Видалити посилання","Clear source")),
            (CAT_REMOTE,tr("Получить VHDX с сайта","Отримати VHDX із сайту","Get VHDX from website")),
            (CAT_GET,tr("Скачать и подготовить VM","Завантажити й підготувати VM","Download & prepare VM")),
            (CAT_FILE,tr("Только скачать","Лише завантажити","Download only")),(CAT_IMPORT,tr("Импорт VHDX","Імпорт VHDX","Import VHDX")),(CAT_ISO,tr("Установка ISO","Встановлення ISO","Install ISO")),
            (CAT_EXPORT,tr("Экспорт VHDX + SHA-256","Експорт VHDX + SHA-256","Export VHDX + SHA-256")),
            (CAT_BUILD,tr("Создать VHDX","Створити VHDX","Build VHDX")),
            (CAT_RECOVER,tr("Восстановить сборку","Відновити збірку","Recover builder")),
            (TOOL_ISO_SOURCE,tr("ISO Microsoft • ссылка","ISO Microsoft • посилання","Microsoft ISO • link")),(TOOL_VM_SOURCE,tr("Готовые VM • источники","Готові VM • джерела","Ready-made VMs • sources")),(TOOL_AUTO,tr("Скачать Windows и установить автоматически","Завантажити Windows та встановити автоматично","Download Windows & install automatically")),(HV_DOWNLOAD,tr("Получить готовый VHDX…","Отримати готовий VHDX…","Get ready-made VHDX…")),(TOOL_PREP_VHDX,tr("Скачать и подготовить VM","Завантажити й підготувати VM","Download & prepare VM")),(TOOL_VHDX,tr("Скачать VHDX","Завантажити VHDX","Download VHDX")),(TOOL_WIM,tr("Скачать WIM","Завантажити WIM","Download WIM")),(TOOL_ESD,tr("Скачать ESD","Завантажити ESD","Download ESD")),(DBI_SCAN,tr("Dynamic Base: анализ","Dynamic Base: аналіз","Dynamic Base: analyze")),(DBI_BUILD,tr("Dynamic Base: создать ≤3 ГиБ","Dynamic Base: створити ≤3 ГіБ","Dynamic Base: build ≤3 GiB")),(CLEAN_BASE,tr("Очистить и сжать базу","Очистити й стиснути базу","Clean and compact base")),(HV_CHECK,tr("Проверить Hyper-V","Перевірити Hyper-V","Check Hyper-V")),(PROFILE_FOLDER,tr("Папка выбранной VM","Папка вибраної VM","Selected VM folder")),(LAB_COMMAND,tr("Инструкция аудита","Інструкція аудиту","Audit instructions")),
            (HV_FIXED,tr("Фиксированный VHDX","Фіксований VHDX","Fixed VHDX")),(HV_NET,tr("Интернет","Інтернет","Network")),(HV_RESET,tr("Сброс изменений при следующем запуске","Скидання змін при наступному запуску","Reset session changes on next start")),
            (HV_IMPORT,tr("Импорт VHDX","Імпорт VHDX","Import VHDX")),(HV_MEDIA,tr("Установка из ISO","Встановлення з ISO","Install from ISO")),(HV_GET,tr("Скачать и установить","Завантажити й встановити","Download & install")),(HV_READY,tr("Настройка завершена","Налаштування завершено","Setup complete")),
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
            if GetWindowLongPtrW(c.h,-16)&(WS_VISIBLE as isize)==0{continue;}
            // Queue child repaints after layout rather than synchronously painting
            // the parent/children once for each individual MoveWindow.
            MoveWindow(c.h,(c.x as f64*sx) as i32,(c.y as f64*sy) as i32,(c.w as f64*sx) as i32,(c.height as f64*sy) as i32,0);
            InvalidateRect(c.h,ptr::null(),0);
        }
        InvalidateRect(h,ptr::null(),0);
    }
    unsafe fn catalog_refresh(){
        let target=(*APP).selected_hv;
        if (*APP).catalog_mode==target{return}
        (*APP).catalog_mode=target;
        match catalog::load(mode(target)){
            Ok(Some(e))=>{text(CAT_URL,&e.url);text(CAT_HASH,&e.hash);text(CAT_SIZE,&if e.bytes==0{String::new()}else{e.bytes.to_string()});text(PERSONAL_STATE,tr("Личный источник сохранён на этом ПК.","Особисте джерело збережено на цьому ПК.","Personal source saved on this PC."));},
            Ok(None)=>{text(CAT_URL,"");text(CAT_HASH,"");text(CAT_SIZE,"");text(PERSONAL_STATE,tr("Введите ссылку и SHA-256 или импортируйте файл с сайта.","Введіть посилання та SHA-256 або імпортуйте файл із сайту.","Enter link and SHA-256 or import a source file from the site."));},
            Err(e)=>{text(CAT_URL,"");text(CAT_HASH,"");text(CAT_SIZE,"");text(PERSONAL_STATE,&format!("Catalog: {e}"));}
        }
    }

    unsafe fn update_view(){
        let tab=(*APP).tab;let group=if (*APP).guest{GUEST}else if tab==101{NATIVE}else if tab==105{LAB}else if tab==106{SETTINGS}else if tab==107{TOOLS}else if tab==108{CATALOG}else if tab==109{PERSONAL}else{HYPER};ensure_group(group);
        if group==LAB{SetTimer((*APP).hwnd,7,10000,0);SetTimer((*APP).hwnd,8,250,0);lab_status_poll();}else{KillTimer((*APP).hwnd,7);KillTimer((*APP).hwnd,8);}
        refresh_labels();render_operation();text(TITLE,if group==GUEST{"Malware LAB • Guest observer"}else{name(tab)});
        text(INFO,match group{
            NATIVE=>tr("Настройте память и устройства перед запуском оригинального Sandbox.","Налаштуйте пам’ять і пристрої перед запуском Sandbox.","Configure RAM and device redirection before launching the original Sandbox."),
            SETTINGS=>tr("Язык, стекло и анимации сохраняются. Настоящего размытия нет.","Мова, скло та анімації зберігаються. Справжнього розмиття немає.","Language, glass and animation preferences are saved. No desktop blur."),
            LAB=>tr("C# Observer внутри гостя • Rust и штатный аудит как альтернативы; импорт XML/TSV.","C# Observer у гості • Rust та штатний аудит як альтернативи; імпорт XML/TSV.","C# observer inside guest • Rust observer and Windows audit alternatives; XML/TSV import."),
            GUEST=>tr("Выберите папку в госте. Журнал не определяет вирусы. Автоотключение гостя — опционально, возможны пропуски.","Виберіть папку в гості. Журнал не визначає віруси та не вимикає VM. Можливі пропуски.","Choose a guest folder. Notifications do not detect malware. Optional guest-only shutdown is best effort."),
            CATALOG=>tr("Публичный каталог и автосборка из ISO. Для своей ссылки MEGA перейдите в «Мои образы».","Публічний каталог та автозбірка з ISO. Для власного MEGA-посилання відкрийте «Мої образи».","Public catalog and ISO builder. For your MEGA link open My images."),
            PERSONAL=>tr("Локальные источники. SHA-256 проверяется при загрузке. VM создаётся на разностном диске без монтирования на хосте.","Локальні джерела. SHA-256 перевіряється при завантаженні. VM створюється на різницевому диску без монтування на хості.","Local sources. SHA-256 checked on download. VM uses a differencing disk; no host mount."),
            TOOLS=>tr("Автоустановка Windows — без URL и хеша. Поля ниже нужны только для собственных VHDX/WIM/ESD.","Автовстановлення Windows — без URL і хешу. Поля нижче лише для власних VHDX/WIM/ESD.","Automatic Windows setup needs no URL or hash. Fields below are for custom VHDX/WIM/ESD only."),
            _=>tr("Hyper-V: установка внутри VM, VHDX не монтируется на хосте. Basic Session. Бюджет — порог, не квота.","Hyper-V: встановлення у VM, VHDX не монтується на хості. Basic Session. Бюджет — поріг, не квота.","Hyper-V: guest-only installation, no host VHDX mount. Basic Session. Budget is monitored, not a hard quota."),
        });
        if group==PERSONAL{catalog_refresh();}
        if group==CATALOG&&(*APP).public_mode!=(*APP).selected_hv{
            (*APP).public_mode=(*APP).selected_hv;(*APP).public_entry=None;
            text(CAT_STATE,tr("Автосборка доступна. Публичные VHDX проверяются отдельно.","Автозбірка доступна. Публічні VHDX перевіряються окремо.","Automatic builder available. Check public VHDX separately."));
        }
        if matches!(group,TOOLS|LAB){text(TITLE,&format!("{} • {}",name(tab),name((*APP).selected_hv)));}
        if group==HYPER&&(*APP).worker.is_none(){
            let target=(*APP).selected_hv;
            if let Ok(p)=Profile::load(mode(target)){
                if install::pending(&p)&&!p.ready{text(GO_BACKEND,tr("Продолжить установку","Продовжити встановлення","Resume Windows setup"));}
                if (*APP).operation_target!=target||(&(*APP).last_status).is_empty(){
                    text(HV_STATE,if p.maintenance{tr("Незавершённая подготовка. Проверьте Hyper-V и папку VM.","Незавершена підготовка. Перевірте Hyper-V та папку VM.","Incomplete preparation. Inspect Hyper-V and the VM folder.")}else if p.ready{tr("Профиль готов. Нажмите «Обновить статус» для проверки VM.","Профіль готовий. Натисніть «Оновити статус» для перевірки VM.","Profile ready. Refresh status to check VM state.")}else{tr("Завершите установку в госте, выключите VM и отметьте готовой.","Завершіть встановлення в гості, вимкніть VM і позначте готовою.","Complete setup in the guest, power off and mark ready.")});
                }
            }else if (*APP).operation_target!=target||(&(*APP).last_status).is_empty(){
                text(HV_STATE,tr("Выберите установку ISO или импорт VHDX. Существующие файлы защищены от перезаписи.","Оберіть встановлення ISO або імпорт VHDX. Наявні файли захищені від перезапису.","Choose ISO setup or VHDX import. Existing files are protected from overwrite."));
            }
        }
        for i in LIGHT..=BEAUTIFUL{EnableWindow(get(i),(*APP).glass as i32);}
        text(PREVIEW,&format!("{} • {}",if (*APP).glass{"Liquid Glass"}else{tr("Обычный стиль","Звичайний стиль","Classic")},if (*APP).glass{quality_name((*APP).quality)}else{tr("Выключено","Вимкнено","Off")}));
        // Hide the previous group first, then show only newly visible controls.
        // Do not flash every control or redraw hidden groups on each tab change.
        for c in &(*APP).controls{if c.group&group==0&&GetWindowLongPtrW(c.h,-16)&WS_VISIBLE as isize!=0{ShowWindow(c.h,0);}}
        for c in &(*APP).controls{if c.group&group!=0&&GetWindowLongPtrW(c.h,-16)&WS_VISIBLE as isize==0{ShowWindow(c.h,8);}}
        layout((*APP).hwnd);
    }
    fn marker_rect(r:Rect,pos:f64)->Rect{
        let sx=(r.right.max(1) as f64/1000.0).max(0.65);
        let sy=(r.bottom.max(1) as f64/650.0).max(0.65);
        let y=(pos*sy) as i32;
        Rect{left:(5.0*sx) as i32,top:y,right:(11.0*sx) as i32,bottom:y+(43.0*sy) as i32}
    }
    // The moving accent is entirely outside the child controls. Repaint only
    // the previous and next small rectangles, never the content panel.
    unsafe fn move_marker(h:H,next:f64){
        let old=(*APP).marker;
        if old==next{return}
        let mut r:Rect=mem::zeroed();GetClientRect(h,&mut r);
        let before=marker_rect(r,old);let after=marker_rect(r,next);
        (*APP).marker=next;
        InvalidateRect(h,&before,0);InvalidateRect(h,&after,0);
    }
    unsafe fn tick_marker(h:H,elapsed:f64){
        if !(*APP).animated||(*APP).guest{KillTimer(h,1);return;}
        let t=(elapsed/0.28).clamp(0.0,1.0);
        let e=1.0-(1.0-t).powi(3);
        let next=(*APP).from+((*APP).to-(*APP).from)*e;
        move_marker(h,next);
        if t>=1.0{KillTimer(h,1);}
    }
    unsafe fn marker_smoke(h:H)->bool{
        // Synthetic animation frame on a real Win32 window. Ensure the
        // update region cannot cover child controls or the content panel.
        select(h,102);
        (*APP).animated=true;(*APP).from=108.0;(*APP).to=153.0;(*APP).marker=108.0;
        KillTimer(h,1);
        let child=get(GO_BACKEND);let visible=child!=0&&IsWindowVisible(child)!=0;
        ValidateRect(h,ptr::null());if child!=0{ValidateRect(child,ptr::null());}
        tick_marker(h,0.14);
        let mut client:Rect=mem::zeroed();GetClientRect(h,&mut client);
        let before=marker_rect(client,108.0);let after=marker_rect(client,(*APP).marker);
        let mut dirty:Rect=mem::zeroed();
        let bounded=GetUpdateRect(h,&mut dirty,0)!=0&&dirty.left>=before.left&&dirty.right<=after.right&&dirty.top>=before.top&&dirty.bottom<=after.bottom;
        let child_clean=child!=0&&GetUpdateRect(child,ptr::null_mut(),0)==0;
        let clips=GetWindowLongPtrW(h,-16)&WS_CLIPCHILDREN as isize!=0;
        tick_marker(h,0.28);let final_pos=(*APP).marker==153.0;
        UpdateWindow(h);
        visible&&bounded&&child_clean&&clips&&final_pos
    }
    unsafe fn select(h:H,id:usize){
        if id==(*APP).tab{return;}if (*APP).worker.is_some()&&(102..=104).contains(&id){return;}clear_hover();
        (*APP).tab=id;if (101..=104).contains(&id){(*APP).last_system=id;}if (102..=104).contains(&id){let prev=(*APP).selected_hv;(*APP).selected_hv=id;if prev!=id{(*APP).lab_hv=0;text(HV_CAP,if id==102{"40"}else{"64"});text(HV_STATE,"");}}
        (*APP).from=(*APP).marker;(*APP).to=108.0+((id-TAB_FIRST) as f64)*45.0;(*APP).beginning=Instant::now();
        if (*APP).animated&&SetTimer(h,1,16,0)!=0{}else{move_marker(h,(*APP).to);KillTimer(h,1);}
        update_view();
    }
    fn palette(winter:bool)->(u32,u32,u32,u32){if winter{(rgb(12,25,38),rgb(13,34,40),rgb(28,49,61),rgb(96,211,178))}else{(rgb(15,23,39),rgb(12,19,32),rgb(24,36,57),rgb(100,217,244))}}
    unsafe fn theme(){
        let (bg,side,edit,accent)=palette((*APP).winter);
        let old=[(*APP).bg,(*APP).side,(*APP).edit,(*APP).accent];
        (*APP).bg=CreateSolidBrush(bg);(*APP).side=CreateSolidBrush(side);(*APP).edit=CreateSolidBrush(edit);(*APP).accent=CreateSolidBrush(accent);
        for b in old{if b!=0{DeleteObject(b);}}
        chrome((*APP).hwnd);update_view();update_snow();
    }
    unsafe fn update_snow(){
        if !(*APP).guest&&(*APP).winter&&(*APP).snow&&IsIconic((*APP).hwnd)==0{SetTimer((*APP).hwnd,4,80,0);}else{KillTimer((*APP).hwnd,4);}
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
    unsafe fn repaint_hover(ids:Vec<usize>){for id in ids{let h=get(id);if h!=0{InvalidateRect(h,ptr::null(),0);}}}
    unsafe fn clear_hover(){
        let ids=(&mut (*APP).hover).clear();
        KillTimer((*APP).hwnd,3);repaint_hover(ids);
    }
    unsafe fn hover_change(next:usize){
        let animate=(*APP).hover_anim;
        let ids=(&mut (*APP).hover).change(next,Instant::now(),animate);
        repaint_hover(ids);
        if (&(*APP).hover).active(){
            if SetTimer((*APP).hwnd,3,16,0)==0{
                // If the timer cannot start, finish all transitions at once.
                let ids=(&mut (*APP).hover).tick(Instant::now()+std::time::Duration::from_millis(210));repaint_hover(ids);
            }
        }else{KillTimer((*APP).hwnd,3);}
    }
    unsafe extern "system" fn button_proc(h:H,m:u32,w:W,l:L,id:usize,_data:usize)->L{
        if !APP.is_null(){
            if m==0x200&&(*APP).hover.current!=id{
                let mut t=TrackMouse{size:mem::size_of::<TrackMouse>() as u32,flags:2,hwnd:h,hover_time:0};
                if TrackMouseEvent(&mut t)!=0{hover_change(id);}
            }else if (m==0x2a3||(m==0x18&&w==0)||(m==0x0a&&w==0)||m==0x1f||m==0x82)&&(*APP).hover.current==id{
                hover_change(0);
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
        let id=d.id as usize;let app=&*APP;let sidebar=(101..=109).contains(&id);
        let on=(sidebar&&id==app.tab)||((CAT_WIN10..=CAT_21H2).contains(&id)&&id-CAT_WIN10+102==app.selected_hv)||((LIGHT..=BEAUTIFUL).contains(&id)&&id-LIGHT==app.quality&&app.glass)||((LANG_RU..=LANG_EN).contains(&id)&&id-LANG_RU==app.lang);
        let primary=id==GO_NATIVE||id==GO_BACKEND||id==GO_LAB||id==LAB_NATIVE||id==G_START||id==TOOL_PREP_VHDX||id==TOOL_AUTO||id==HV_GET||id==CAT_REMOTE||id==CAT_BUILD||id==CAT_RECOVER||id==CAT_GET||on;
        let pressed=d.state&1!=0;let disabled=d.state&4!=0&&id!=PREVIEW;
        let mut r=d.rect;FillRect(d.dc,&r,if sidebar{app.side}else{app.bg});r.left+=1;r.top+=1;r.right-=1;r.bottom-=1;
        let danger=matches!(id,HV_EMERGENCY|LAB_EMERGENCY|CANCEL_WORK);let mut fill=if disabled{rgb(24,36,48)}else if danger{rgb(115,39,52)}else if primary{rgb(24,94,105)}else{rgb(28,49,65)};
        let hover=if disabled{0.0}else{app.hover.level(id,Instant::now())};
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
            0x0006=>{if w&0xffff==0{clear_hover();}DefWindowProcW(h,m,w,l)}
            WM_ERASEBKGND=>1,
            WM_PAINT=>{
                let mut p:Paint=mem::zeroed();let dc=BeginPaint(h,&mut p);
                let mut r=Rect{left:0,top:0,right:0,bottom:0};GetClientRect(h,&mut r);
                FillRect(dc,&r,(*APP).bg);
                let sx=(r.right.max(1) as f64/1000.0).max(0.65);let sy=(r.bottom.max(1) as f64/650.0).max(0.65);
                FillRect(dc,&Rect{left:0,top:0,right:(266.0*sx) as i32,bottom:r.bottom},(*APP).side);
                let icon_size=(42.0*sx.min(sy)) as i32;
                if (*APP).icon!=0{DrawIconEx(dc,(22.0*sx) as i32,(27.0*sy) as i32,(*APP).icon,icon_size,icon_size,0,0,3);}
                if !(*APP).guest{FillRect(dc,&marker_rect(r,(*APP).marker),(*APP).accent);}
                if (*APP).winter&&!(*APP).guest&&(*APP).snow{
                    for i in 0..24u32{let x=(22+(i*73)%217) as f64*sx;let y=(506+(i*31+(*APP).snow_phase.wrapping_mul(1+i%3))%14) as f64*sy;let z=if i%3==0{3}else{2};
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
                let id=w&0xffff;let notification=(w>>16)&0xffff;if notification==0x300&&id==LAB_FILTER{filter_log();return 0;}if notification!=0{return 0;}
                let guest=(*APP).guest;
                if guest&&!matches!(id,G_START|G_STOP|G_SAVE|G_AUTO|G_APP|FULL){return 0;}
                if (101..=109).contains(&id){select(h,id);}
                else if id==HV_DOWNLOAD{if (*APP).worker.is_none(){select(h,108);}}
                else if (CAT_WIN10..=CAT_21H2).contains(&id){if (*APP).worker.is_none(){let t=id-CAT_WIN10+102;(*APP).selected_hv=t;(*APP).lab_hv=0;text(HV_CAP,if t==102{"40"}else{"64"});text(HV_STATE,"");update_view();}}
                else if id==CAT_SAVE{if (*APP).worker.is_none(){let url=input(CAT_URL);let hash=input(CAT_HASH);if MessageBoxW(h,wide(tr("Сохранить доверенную HTTPS или публичную MEGA-ссылку на образ, который вы вправе использовать? Ссылка хранится только локально; не вставляйте пароли или ключи аккаунта.","Зберегти довірене HTTPS або публічне MEGA-посилання? Посилання зберігається локально; не вставляйте паролі чи ключі облікового запису.","Save this authorized HTTPS or public MEGA image source locally? Do not include passwords or account keys.")).as_ptr(),wide("WSM Image Catalog").as_ptr(),0x124)==6{match catalog::personal_bytes(&input(CAT_SIZE)).and_then(|bytes|catalog::save(mode((*APP).selected_hv),url.trim(),hash.trim(),bytes)){Ok(_)=>{(*APP).catalog_mode=0;catalog_refresh();},Err(e)=>message(h,&e)}}}}
                else if id==CAT_CONFIG{if (*APP).worker.is_none(){if let Some(path)=choose_file_filter(h,false,"WSM source (*.txt)\0*.txt\0\0"){
                    let m=mode((*APP).selected_hv);
                    match catalog::read_personal(m,&path){
                        Ok(e)=>{let q=tr("Импортировать этот источник для выбранной Windows? Ссылка останется только на вашем ПК. Заменяет ранее сохранённую ссылку.","Імпортувати це джерело для вибраної Windows? Посилання залишиться тільки на вашому ПК. Замінює попереднє.","Import this source for the selected Windows? Link stays on this PC. Replaces the saved source.");
                            if MessageBoxW(h,wide(q).as_ptr(),wide("WSM My images").as_ptr(),0x124)==6{match catalog::save(m,&e.url,&e.hash,e.bytes){Ok(_)=>{(*APP).catalog_mode=0;catalog_refresh();},Err(e)=>message(h,&e)}}},
                        Err(e)=>message(h,&e)
                    }
                }}}
                else if id==CAT_CLEAR{if (*APP).worker.is_none()&&MessageBoxW(h,wide(tr("Убрать сохранённую ссылку? VHDX и VM останутся.","Видалити збережене посилання? VHDX та VM залишаться.","Clear the saved link? VHDX and VM files stay unchanged.")).as_ptr(),wide("WSM Image Catalog").as_ptr(),0x124)==6{match catalog::clear(mode((*APP).selected_hv)){Ok(())=>{(*APP).catalog_mode=0;catalog_refresh();},Err(e)=>message(h,&e)}}}
                else if id==CAT_REMOTE{if let Err(e)=start_worker(h,CAT_REMOTE){message(h,&e);}}
                else if matches!(id,CAT_GET|CAT_FILE|CAT_IMPORT|CAT_EXPORT){let op=match id{CAT_GET=>TOOL_PREP_VHDX,CAT_FILE=>TOOL_VHDX,CAT_IMPORT=>HV_IMPORT,_=>CAT_EXPORT};if let Err(e)=start_worker(h,op){message(h,&e);}}
                else if matches!(id,CAT_BUILD|CAT_RECOVER){if let Err(e)=start_worker(h,id){message(h,&e);}}
                else if id==CAT_ISO{if (*APP).worker.is_none(){let t=(*APP).selected_hv;select(h,t);if let Err(e)=start_worker(h,HV_GET){message(h,&e);}}}
                else if id==TOOL_AUTO{if (*APP).worker.is_none(){let target=(*APP).selected_hv;select(h,target);if let Err(e)=start_worker(h,HV_GET){message(h,&e);}}}
                else if id==FULL{toggle_full(h);}
                else if id==MEM_REFRESH{refresh_memory();}
                else if id==REM_WINDOW||id==REM_SYSTEM{if id==REM_WINDOW{(*APP).remember_window=checked(id);let _=store_pref("rust-remember-window.txt",if checked(id){"on"}else{"off"});}else{(*APP).remember_system=checked(id);let _=store_pref("rust-remember-system.txt",if checked(id){"on"}else{"off"});}}
                else if id==CANCEL_WORK{if (*APP).worker.is_some(){request_cancel();}else if (102..=104).contains(&(*APP).tab)&&Profile::load(mode((*APP).selected_hv)).map(|p|!p.ready&&install::pending(&p)).unwrap_or(false){if let Err(e)=start_worker(h,HV_EMERGENCY){message(h,&e);}}}
                else if (LANG_RU..=LANG_EN).contains(&id){
                    (*APP).lang=id-LANG_RU;let _=store_pref("language.txt",&(*APP).lang.to_string());refresh_memory();update_view();log_status((*APP).observer.is_some());
                }else if id==GLASS||(LIGHT..=BEAUTIFUL).contains(&id){
                    if id==GLASS{(*APP).glass=checked(GLASS);}else{(*APP).quality=id-LIGHT;}
                    if let Err(e)=store_glass((*APP).glass,(*APP).quality){message(h,&e.to_string());}update_view();
                }else if id==ANIM||id==HOVER||id==WINTER||id==SNOW{
                    if id==ANIM{(*APP).animated=checked(ANIM);let _=store_pref("rust-animation.txt",if (*APP).animated{"on"}else{"off"});if !(*APP).animated{KillTimer(h,1);move_marker(h,(*APP).to);}}
                    if id==HOVER{clear_hover();(*APP).hover_anim=checked(HOVER);let _=store_pref("hover-animation.txt",if (*APP).hover_anim{"on"}else{"off"});}
                    if id==WINTER{(*APP).winter=checked(WINTER);let _=store_pref("theme.txt",if (*APP).winter{"winter"}else{"dark"});theme();}
                    if id==SNOW{(*APP).snow=checked(SNOW);let _=store_pref("snow-animation.txt",if (*APP).snow{"on"}else{"off"});update_snow();}
                    update_view();
                }else{
                    let result=match id{
                        WALL=>{if let Some(p)=choose_file_filter(h,false,"Images\0*.jpg;*.jpeg;*.png;*.bmp\0\0"){text(WALL_NAME,&p.file_name().unwrap_or_default().to_string_lossy());(*APP).wallpaper=Some(p);}Ok(())},
                        WALL_CLEAR=>{(*APP).wallpaper=None;text(WALL_NAME,"");Ok(())},
                        GO_NATIVE=>launch_native(h),LAB_NATIVE=>launch_lab(h,true),LAB_AUDIT=>launch_windows_audit(h,None),LAB_OPEN_LOGS=>open_guest_logs(h,false),LAB_DISK=>open_guest_logs(h,true),LAB_LEGACY=>launch_lab(h,false),LAB_RUN_APP=>{if let Some(p)=choose_file_filter(h,false,"Executable (*.exe)\0*.exe\0\0"){launch_windows_audit(h,Some(p))}else{Ok(())}},G_APP=>guest_launch_app(h,false),LAB_IMPORT=>import_log(h),
                        GO_BACKEND|GO_LAB|HV_IMPORT|HV_MEDIA|HV_GET|HV_READY|HV_STOP|HV_EMERGENCY|LAB_EMERGENCY|HV_COMPACT|HV_RESTORE|HV_REFRESH|HV_SWITCHES|TOOL_VHDX|TOOL_WIM|TOOL_ESD|DBI_SCAN|DBI_BUILD|CLEAN_BASE|HV_CHECK|TOOL_PREP_VHDX=>start_worker(h,id).map_err(|e|io::Error::new(io::ErrorKind::Other,e)),
                        OPEN_DATA=>hyper::root().map_err(|e|io::Error::new(io::ErrorKind::Other,e)).and_then(|p|{let dir=p.parent().unwrap_or(&p);fs::create_dir_all(dir)?;launch(h,dir,"")}),
                        PROFILE_FOLDER=>hyper::profile_folder(mode((*APP).selected_hv)).map_err(|e|io::Error::new(io::ErrorKind::Other,e)).and_then(|dir|{hyper::safe_dir(&dir).map_err(|e|io::Error::new(io::ErrorKind::Other,e))?;launch(h,&dir,"")}),
                        COPY_DIAG=>{let diag=format!("Windows Sandbox Manager Rust 3.3.0-rc.15\n{}\nTarget: {}\nLast operation: {}\nLast error: {}",input(HOST),name((*APP).operation_target),(*APP).last_status,(*APP).last_error);copy_clip(h,&diag).map(|_|message(h,tr("Диагностика скопирована. Проверьте личные пути перед отправкой.","Діагностику скопійовано. Перевірте особисті шляхи перед надсиланням.","Diagnostics copied. Review private paths before sharing.")))},
                        LAB_COMMAND=>audit_help(h),
                        GITHUB=>launch(h,Path::new("https://github.com/massedsandbox/WindowsSandboxManager"),""),
                        TOOL_ISO_SOURCE=>download::official_iso_link(mode((*APP).selected_hv)).map_err(|e|io::Error::new(io::ErrorKind::Other,e)).and_then(|url|launch(h,Path::new(url),"")),
                        TOOL_VM_SOURCE=>{let info=tr("Microsoft больше не публикует проверенную готовую VHDX для LTSC 2019 / Windows 11 21H2 / текущей Windows 11 на прежней странице. Quick Create документирует отдельную готовую среду Windows 10 1909 для MSIX, не LTSC 2019; доступность зависит от каталога. Открыть официальную справку? Для выбранной редакции используйте официальный ISO или собственный доверенный VHDX с SHA-256 издателя.","Microsoft не публікує перевірений готовий VHDX для обраних редакцій на попередній сторінці. Quick Create документує окреме середовище Windows 10 1909 для MSIX, не LTSC 2019. Відкрити офіційну довідку? Використовуйте офіційний ISO або довірений VHDX з SHA-256 видавця.","No verified direct VHDX for these editions is available on Microsoft's former VM page. Quick Create documents a separate Windows 10 1909 MSIX environment, not LTSC 2019; gallery availability may vary. Open Microsoft guidance? Use official ISO or a trusted VHDX with publisher SHA-256 for the selected release.");if MessageBoxW(h,wide(info).as_ptr(),wide("Microsoft • VM sources").as_ptr(),0x124)==6{launch(h,Path::new("https://learn.microsoft.com/en-us/windows/msix/packaging-tool/quick-create-vm"),"")}else{Ok(())}},
                        HV_MANAGER=>hyper::sys("virtmgmt.msc").map_err(|e|io::Error::new(io::ErrorKind::Other,e)).and_then(|p|launch(h,&p,"")),
                        G_START=>guest_start(h),G_STOP=>{guest_stop(h);Ok(())},G_SAVE=>{drain_observer();if let Some(path)=choose_file(h,true){lab::save(&path,&(*APP).entries)}else{Ok(())}},_=>Ok(())
                    };
                    if let Err(e)=result{message(h,&e.to_string());}
                }0
            }
            WM_TIMER=>{
                match w{
                    1=>tick_marker(h,(*APP).beginning.elapsed().as_secs_f64()),
                    2=>drain_observer(),
                    3=>{let ids=(&mut (*APP).hover).tick(Instant::now());repaint_hover(ids);if !(&(*APP).hover).active(){KillTimer(h,3);}}
                    4=>{(*APP).snow_phase=(*APP).snow_phase.wrapping_add(1);let mut r:Rect=mem::zeroed();GetClientRect(h,&mut r);let s=r.bottom as f64/650.0;let area=Rect{left:0,top:(504.0*s)as i32,right:(r.right as f64*0.266)as i32,bottom:(521.0*s)as i32};InvalidateRect(h,&area,0);}
                    5=>worker_poll(h),6=>budget_poll(h),7=>lab_status_poll(),8=>lab_status_result(),9=>lab_attach_result(h),
                    _=>{}
                }0
            }
            WM_CLOSE=>{if (*APP).worker.is_some()||(*APP).lab_attach_rx.is_some(){
                if (*APP).worker.is_some()&&(*APP).cancel_enabled&&!(*APP).cancel.as_ref().map(|c|c.load(Ordering::Relaxed)).unwrap_or(false){
                    if MessageBoxW(h,wide(tr("Отменить текущую подготовку? Окно останется открытым до безопасной остановки.","Скасувати поточну підготовку? Вікно залишиться відкритим до безпечної зупинки.","Cancel the current preparation? Keep this window open until it stops safely.")).as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)==6{request_cancel();}
                }else{message(h,tr("Дождитесь безопасного завершения текущего этапа.","Дочекайтеся безпечного завершення поточного етапу.","Wait until the current operation reaches a safe stopping point."));}return 0;
            }if (*APP).budget_watch&&MessageBoxW(h,wide("Closing the launcher stops host budget monitoring. Close anyway?").as_ptr(),wide("Windows Sandbox Manager").as_ptr(),0x124)!=6{return 0;}if !(*APP).guest{if (*APP).remember_system{let _=store_pref("rust-system.txt",&(*APP).last_system.to_string());}if (*APP).remember_window{let mut wp:Placement=mem::zeroed();wp.length=mem::size_of::<Placement>()as u32;if GetWindowPlacement(h,&mut wp)!=0{if (*APP).full{if let Some(saved)=(*APP).placement.as_ref(){wp.normal=saved.normal;wp.show=saved.show;}}let _=store_pref("rust-window.txt",&format!("{}:{}:{}",wp.normal.right-wp.normal.left,wp.normal.bottom-wp.normal.top,if wp.show==3{1}else{0}));}}}DestroyWindow(h);0}
            WM_DESTROY=>{for i in 1..=9{KillTimer(h,i);}PostQuitMessage(0);0}
            _=>DefWindowProcW(h,m,w,l)
        }
    }
    pub unsafe fn run(guest:bool,smoke:bool,hyper_auto:bool,native_app:bool){
        let start=Instant::now();
        let instance=GetModuleHandleW(ptr::null());
        let class=wide(if guest{"WSMRustGuestObserver"}else{"WSMRustNativeWindow"});
        if guest{let previous=FindWindowW(class.as_ptr(),ptr::null());if previous!=0{ShowWindow(previous,9);SetForegroundWindow(previous);return;}}
        let icon=LoadIconW(instance,1 as *const u16);
        let wc=WndClass{style:3,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance,icon,cursor:LoadCursorW(0,32512 as *const u16),background:0,menu:ptr::null(),class:class.as_ptr()};
        if RegisterClassW(&wc)==0{message(0,"Не удалось зарегистрировать окно Win32.");return;}
        let remember_window=flag("rust-remember-window.txt",true);let remember_system=flag("rust-remember-system.txt",false);
        let mut window=(1020,690,1);if remember_window&&!guest{if let Some(p)=pref("rust-window.txt"){let v:Vec<_>=p.split(':').filter_map(|x|x.parse::<i32>().ok()).collect();if v.len()==3{window=(v[0].clamp(900,GetSystemMetrics(0).max(900)),v[1].clamp(650,GetSystemMetrics(1).max(650)),if v[2]==1{3}else{1});}}}
        let tab=if remember_system&&!guest&&!smoke{pref("rust-system.txt").and_then(|p|p.parse::<usize>().ok()).filter(|i|(101..=104).contains(i)).unwrap_or(101)}else{101};
        let hv=if tab==101{102}else{tab};
        let position=108.0+((tab-101) as f64)*45.0;
        let h=CreateWindowExW(0,class.as_ptr(),wide(if guest{"Malware LAB • Guest observer"}else{"Windows Sandbox Manager 3.3.0-rc.15 • Rust"}).as_ptr(),WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,0x80000000u32 as i32,0x80000000u32 as i32,window.0,window.1,0,0,instance,ptr::null_mut());
        if h==0{message(0,"Не удалось создать окно.");return;}
        let face=wide("Segoe UI");
        let font=CreateFontW(-17,0,0,0,400,0,0,0,1,0,0,5,0,face.as_ptr());
        let title_font=CreateFontW(-28,0,0,0,600,0,0,0,1,0,0,5,0,face.as_ptr());
        let animated=flag("rust-animation.txt",true);let (glass,quality)=load_glass();
        let lang=pref("language.txt").and_then(|s|s.parse().ok()).filter(|v:&usize|*v<=2).unwrap_or(0);
        let winter=pref("theme.txt").map(|s|s!="dark").unwrap_or(true);let snow=flag("snow-animation.txt",true);let hover_anim=flag("hover-animation.txt",true);
        let (bg,side,edit,accent)=palette(winter);
        APP=Box::into_raw(Box::new(App{hwnd:h,instance,controls:Vec::new(),tab,selected_hv:hv,catalog_mode:0,public_mode:0,public_entry:None,last_system:tab,built:0,remember_window,remember_system,bg:CreateSolidBrush(bg),side:CreateSolidBrush(side),edit:CreateSolidBrush(edit),accent:CreateSolidBrush(accent),font,title_font,glass,quality,icon,animated,marker:position,from:position,to:position,beginning:Instant::now(),lang,winter,snow,snow_phase:0,hover_anim,hover:crate::hover::Hover::default(),wallpaper:None,guest,lab_status_rx:None,lab_attach_rx:None,lab_native:None,lab_hv:0,entries:Vec::new(),log_limited:false,worker:None,monitor:None,cancel:None,cancel_enabled:false,operation_target:102,last_status:String::new(),last_error:String::new(),budget_watch:false,auto_guest:false,guest_tripped:false,file_limit:100,acl_limit:20,changes:HashMap::new(),acls:HashMap::new(),observer:None,full:false,placement:None,style:0}));
        initialise();chrome(h);ShowWindow(h,window.2);UpdateWindow(h);
        if smoke{let n=(&(*APP).controls).len();let elapsed=start.elapsed().as_millis();let cold=(*APP).built==NATIVE&&n<=32;
            for id in 101..=109{select(h,id);}let warm=(&(*APP).controls).len();
            for id in 101..=109{select(h,id);}let reuse=(&(*APP).controls).len()==warm&&get(HV_DOWNLOAD)!=0&&get(TOOL_PREP_VHDX)!=0&&get(TOOL_AUTO)!=0&&get(TOOL_ISO_SOURCE)!=0&&get(TOOL_VM_SOURCE)!=0&&get(CAT_GET)!=0&&get(CAT_REMOTE)!=0&&get(CAT_EXPORT)!=0&&get(CAT_BUILD)!=0&&get(CAT_RECOVER)!=0&&get(CAT_URL)!=0&&get(CAT_CONFIG)!=0&&get(CAT_SIZE)!=0;
            // Simulate a worker without starting any VM or touching storage.
            let (_tx,rx)=mpsc::channel();(*APP).worker=Some(rx);(*APP).cancel=Some(Arc::new(AtomicBool::new(false)));(*APP).cancel_enabled=true;
            let original=(*APP).selected_hv;set_busy(true);select(h,if original==102{103}else{102});let pinned=(*APP).selected_hv==original;
            select(h,106);request_cancel();let cancelled=(*APP).cancel.as_ref().unwrap().load(Ordering::Relaxed);
            (*APP).worker=None;(*APP).cancel=None;(*APP).cancel_enabled=false;set_busy(false);
            let hover_ok=crate::hover::self_test();let marker_ok=marker_smoke(h);let ok=cold&&reuse&&pinned&&cancelled&&hover_ok&&marker_ok;
            let _=fs::write(std::env::temp_dir().join("wsm-rust-ui-test.txt"),format!("Cold UI: {n} controls, {elapsed} ms; all tabs: {warm} controls; no duplicate controls: {reuse}; target pinned: {pinned}; cancel works: {cancelled}; rapid hover and final repaint: {hover_ok}; sidebar-only repaint and visible controls: {marker_ok}; passed: {ok}"));
            DestroyWindow(h);std::process::exit(if ok{0}else{1});}
        if guest&&(native_lab_guest()||hyper_auto||native_app){
            if let Err(e)=guest_auto_observe(h,hyper_auto){log_add(Entry::new("WARNING",&format!("Automatic observer failed: {e}"),""));log_status(false);message(h,&format!("Automatic observer failed: {e}"));}
            else if native_app&&native_lab_guest()&&Path::new(r"C:\WSMObserver\Selected.exe").is_file(){
                if let Err(e)=guest_launch_app(h,true){message(h,&format!("Guest launch failed: {e}"));}
            }
        }
        if !guest&&hyper::root().map(|p|p.is_dir()).unwrap_or(false){(*APP).budget_watch=true;SetTimer(h,6,4000,0);}
        let mut msg:Msg=mem::zeroed();
        while GetMessageW(&mut msg,0,0,0)>0{if msg.message==0x100&&(msg.wparam==0x7a||(msg.wparam==0x1b&&(*APP).full)){toggle_full(h);continue;}TranslateMessage(&msg);DispatchMessageW(&msg);}
        let app=Box::from_raw(APP);APP=ptr::null_mut();
        for g in [app.bg,app.side,app.edit,app.accent,app.font,app.title_font]{if g!=0{DeleteObject(g);}}
    }
}
#[cfg(windows)]
fn main(){let args:Vec<_>=std::env::args().collect();if args.iter().any(|a|a=="--guest-appearance"){std::process::exit(if appearance::apply().is_ok(){0}else{1});}if args.iter().any(|a|a=="--self-test"){let result=if !win::resource_self_test()||!hover::self_test()||!lab::self_test()||!sandbox::self_test()||!native_audit::self_test()||!compat_observer::self_test()||!media::self_test()||!install::self_test()||!hyper::self_test()||!hyper::builder_self_test()||!download::self_test()||!mega::self_test()||!catalog::self_test()||!appearance::self_test(){Err("Pure self-tests failed".to_owned())}else{wmi::self_test().and_then(|_|if crate::crypto::self_test(){crate::dbi::self_test()}else{Err("SHA256 self-test failed".into())})};
    if let Err(e)=&result{let _=std::fs::write(std::env::temp_dir().join("wsm-rust-self-test.txt"),e);}
    std::process::exit(if result.is_ok(){0}else{1});}unsafe{win::run(args.iter().any(|a|a=="--guest-lab"||a=="--guest-lab-auto"||a=="--guest-lab-app"),args.iter().any(|a|a=="--ui-smoke-test"),args.iter().any(|a|a=="--guest-lab-auto"),args.iter().any(|a|a=="--guest-lab-app"));}}
