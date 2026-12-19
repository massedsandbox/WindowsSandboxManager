// Windows Sandbox Manager 2.15 — native Rust front-end.
// No external crates. Native Win32 controls, GDI glass styling, short tab animation.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() { eprintln!("Windows Sandbox Manager requires Windows."); }

#[cfg(windows)]
mod win {
    use std::{fs, io, mem, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, ptr, time::Instant};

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
    const NATIVE:u8=1; const HYPER:u8=2; const LAB:u8=4; const SETTINGS:u8=8; const ALL:u8=15; const OWNER:u32=0xb;
    const TAB_FIRST:usize=101; const HOST:usize=200; const TITLE:usize=201; const INFO:usize=202;
    const RAM:usize=203; const NET:usize=204; const CAM:usize=205; const MIC:usize=206; const CLIP:usize=207;
    const GO_NATIVE:usize=208; const GO_BACKEND:usize=209; const GO_LAB:usize=210; const ANIM:usize=211; const GLASS:usize=212; const LIGHT:usize=213; const NORMAL:usize=214; const BEAUTIFUL:usize=215; const PREVIEW:usize=216; const QUALITY:usize=217;
    fn rgb(r:u32,g:u32,b:u32)->u32{r|(g<<8)|(b<<16)}
    fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
    fn wpath(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}

    #[repr(C)] #[derive(Clone,Copy)]
    struct Rect { left:i32, top:i32, right:i32, bottom:i32 }
    #[repr(C)] struct Point {x:i32,y:i32}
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
    struct App {
        hwnd:H, instance:H, controls:Vec<Control>, tab:usize, selected_hv:usize,
        bg:H, side:H, edit:H, accent:H, font:H, title_font:H,
        glass:bool, quality:usize, icon:H, animated:bool, marker:f64, from:f64, to:f64, beginning:Instant,
    }
    // The pointer is accessed only on the single window/message-loop thread.
    static mut APP:*mut App=ptr::null_mut();
    fn mode(id:usize)->&'static str{match id{102=>"win10",103=>"win11",104=>"win11-21h2",_=>"native"}}
    fn name(id:usize)->&'static str{match id{102=>"Windows 10 LTSC 2019",103=>"Windows 11",104=>"Windows 11 21H2",105=>"Malware LAB",106=>"Настройки",_=>"Оригинальный Windows Sandbox"}}
    fn prefs_dir()->io::Result<PathBuf>{std::env::var_os("LOCALAPPDATA").map(|p|PathBuf::from(p).join("WindowsSandboxManagerCS")).ok_or_else(||io::Error::new(io::ErrorKind::NotFound,"LOCALAPPDATA"))}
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
    fn quality_name(n:usize)->&'static str{match n{0=>"Лёгкий",2=>"Красивый",_=>"Нормальный"}}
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
    unsafe fn launch_native(h:H)->io::Result<()>{
        let mut val=[0u16;32];let n=GetWindowTextW(get(RAM),val.as_mut_ptr(),val.len() as i32);
        let ram:u64=String::from_utf16_lossy(&val[..n.max(0) as usize]).trim().parse().map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,"Введите ОЗУ в МБ"))?;
        let mem=memory()?;let total=mem.total/1048576;let free=mem.free/1048576;
        if ram<2048 || ram>total.saturating_sub(1024) || ram>free.saturating_sub(512) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput,"Недостаточно доступной ОЗУ; оставьте резерв хосту."));
        }
        let config=format!("<Configuration><MemoryInMB>{ram}</MemoryInMB><Networking>{}</Networking><VideoInput>{}</VideoInput><AudioInput>{}</AudioInput><ClipboardRedirection>{}</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection></Configuration>",
            if checked(NET){"Default"}else{"Disable"},if checked(CAM){"Enable"}else{"Disable"},if checked(MIC){"Enable"}else{"Disable"},if checked(CLIP){"Enable"}else{"Disable"});
        let dir=prefs_dir()?;fs::create_dir_all(&dir)?;let file=dir.join("RustOriginalSandbox.wsb");fs::write(&file,config)?;
        launch(h,&file,"")
    }
    unsafe fn backend(h:H,lab:bool)->io::Result<()>{
        let current=std::env::current_exe()?;
        let mut exe=current.with_file_name("backend").join("WindowsSandboxManager.exe");
        if !exe.is_file(){exe=current.with_file_name("WindowsSandboxManager.exe");}
        if !exe.is_file(){return Err(io::Error::new(io::ErrorKind::NotFound,"Сначала запустите BUILD.cmd для сборки backend."));}
        let selected=if lab{(*APP).selected_hv}else{(*APP).tab};
        let args=format!("{} {}",if lab{"--open-lab"}else{"--open-profile"},mode(selected));
        launch(h,&exe,&args)?;
        // Do not keep a second UI process resident while the original backend is open.
        PostMessageW(h,WM_CLOSE,0,0);Ok(())
    }
    unsafe fn add(class:&str,label:&str,id:usize,group:u8,style:u32,x:i32,y:i32,w:i32,height:i32){
        let hwnd=(*APP).hwnd;let instance=(*APP).instance;
        let h=CreateWindowExW(0,wide(class).as_ptr(),wide(label).as_ptr(),WS_CHILD|WS_VISIBLE|style,x,y,w,height,hwnd,id as H,instance,ptr::null_mut());
        if h!=0{
            let font=if id==TITLE{(*APP).title_font}else{(*APP).font};
            SendMessageW(h,WM_SETFONT,font as W,1);
            (&mut (*APP).controls).push(Control{h,id,group,x,y,w,height});
        }
    }
    unsafe fn initialise(){
        for i in 0..6{
            add("BUTTON",name(TAB_FIRST+i),TAB_FIRST+i,ALL,WS_TABSTOP|OWNER,18,110+i as i32*65,230,52);
        }
        add("STATIC","Sandbox Manager",250,ALL,0,76,23,179,31);
        add("STATIC","v2.15 • Rust",251,ALL,0,76,55,177,27);
        add("BUTTON","Анимации вкладок",ANIM,SETTINGS,WS_TABSTOP|3,286,514,650,35);
        SendMessageW(get(ANIM),BM_SETCHECK,(*APP).animated as W,0);
        add("STATIC","",HOST,ALL,0,286,29,682,33);
        add("STATIC","",TITLE,ALL,0,286,89,682,50);
        add("STATIC","",INFO,ALL,0,286,150,682,112);
        add("STATIC","Оперативная память (МБ)",252,NATIVE,0,286,279,260,35);
        add("EDIT","2048",RAM,NATIVE,WS_TABSTOP|WS_BORDER|0x2000,560,277,170,34);
        add("BUTTON","Интернет",NET,NATIVE,3|WS_TABSTOP,286,335,250,35);
        add("BUTTON","Камера",CAM,NATIVE,3|WS_TABSTOP,555,335,250,35);
        add("BUTTON","Микрофон",MIC,NATIVE,3|WS_TABSTOP,286,385,250,35);
        add("BUTTON","Буфер обмена",CLIP,NATIVE,3|WS_TABSTOP,555,385,250,35);
        SendMessageW(get(NET),BM_SETCHECK,1,0);
        add("BUTTON","Запустить Windows Sandbox",GO_NATIVE,NATIVE,WS_TABSTOP|OWNER,286,455,460,53);
        add("BUTTON","Открыть настройки и запуск Hyper-V",GO_BACKEND,HYPER,WS_TABSTOP|OWNER,286,300,460,53);
        add("BUTTON","Открыть Malware LAB",GO_LAB,LAB,WS_TABSTOP|OWNER,286,300,460,53);
        add("STATIC","Hyper-V и LAB используют C#-backend. Rust-окно завершится после его запуска.",253,HYPER|LAB,0,286,375,682,65);
        add("STATIC","Настройки оригинального Sandbox выполняются напрямую, без запуска C#.",254,NATIVE,0,286,540,682,60);
        add("BUTTON","Стиль Liquid Glass",GLASS,SETTINGS,WS_TABSTOP|3,286,251,654,32);
        SendMessageW(get(GLASS),BM_SETCHECK,(*APP).glass as W,0);
        add("STATIC","Качество стекла",QUALITY,SETTINGS,0,286,301,650,27);
        for i in 0..3{add("BUTTON",quality_name(i),LIGHT+i,SETTINGS,WS_TABSTOP|OWNER,286+210*i as i32,337,200,46);}
        add("BUTTON","",PREVIEW,SETTINGS,OWNER,286,409,620,70);
        EnableWindow(get(PREVIEW),0);
        if let Ok(m)=memory(){text(HOST,&format!("Хост: {:.1} ГиБ ОЗУ • свободно {:.1} ГиБ • {} лог. CPU",m.total as f64/1073741824.0,m.free as f64/1073741824.0,std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1)));}
        update_view();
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
        let tab=(*APP).tab;let group=if tab==101{NATIVE}else if tab==105{LAB}else if tab==106{SETTINGS}else{HYPER};
        text(TITLE,name(tab));
        text(INFO,match group{
            NATIVE=>"Версия гостя совпадает с хостом. Настройте память и перенаправление устройств перед запуском.",
            SETTINGS=>"Настройте стиль интерфейса и анимацию. Стекло рисуется статически, без размытия рабочего стола.",
            LAB=>"Защищённый запуск, журналы и аварийное отключение доступны в основном backend. Выберите Windows слева перед открытием LAB.",
            _=>"Создание и выбор VHDX, ресурсы, диск и бюджет, подготовка ISO и запуск виртуальной машины доступны в основном backend.",
        });
        if tab==105{text(TITLE,&format!("Malware LAB • {}",name((*APP).selected_hv)));}
        for i in LIGHT..=BEAUTIFUL{EnableWindow(get(i),(*APP).glass as i32);}
        text(PREVIEW,&format!("{}  •  {}",if (*APP).glass{"Liquid Glass"}else{"Обычный стиль"},if (*APP).glass{quality_name((*APP).quality)}else{"Выключено"}));
        for c in &(*APP).controls{ShowWindow(c.h,if c.group&group!=0{5}else{0});InvalidateRect(c.h,ptr::null(),0);}
        layout((*APP).hwnd);
    }
    unsafe fn select(h:H,id:usize){
        if id==(*APP).tab{return;}
        (*APP).tab=id;if (102..=104).contains(&id){(*APP).selected_hv=id;}
        (*APP).from=(*APP).marker;(*APP).to=110.0+((id-TAB_FIRST) as f64)*65.0;(*APP).beginning=Instant::now();
        if (*APP).animated{SetTimer(h,1,16,0);}else{(*APP).marker=(*APP).to;KillTimer(h,1);}
        update_view();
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
        let on=(sidebar&&id==app.tab)||((LIGHT..=BEAUTIFUL).contains(&id)&&id-LIGHT==app.quality&&app.glass);
        let primary=id==GO_NATIVE||id==GO_BACKEND||id==GO_LAB||on;
        let pressed=d.state&1!=0;let disabled=d.state&4!=0&&id!=PREVIEW;
        let mut r=d.rect;FillRect(d.dc,&r,if sidebar{app.side}else{app.bg});r.left+=1;r.top+=1;r.right-=1;r.bottom-=1;
        let mut fill=if disabled{rgb(24,36,48)}else if primary{rgb(24,94,105)}else{rgb(28,49,65)};
        if pressed{fill=blend(fill,rgb(0,0,0),20);}
        let edge=if on{rgb(101,222,199)}else{rgb(62,89,108)};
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
            WM_SIZE=>{layout(h);0}
            WM_ERASEBKGND=>1,
            WM_PAINT=>{
                let mut p:Paint=mem::zeroed();let dc=BeginPaint(h,&mut p);
                let mut r=Rect{left:0,top:0,right:0,bottom:0};GetClientRect(h,&mut r);
                FillRect(dc,&r,(*APP).bg);
                let sx=(r.right.max(1) as f64/1000.0).max(0.65);let sy=(r.bottom.max(1) as f64/650.0).max(0.65);
                FillRect(dc,&Rect{left:0,top:0,right:(266.0*sx) as i32,bottom:r.bottom},(*APP).side);
                let icon_size=(42.0*sx.min(sy)) as i32;
                if (*APP).icon!=0{DrawIconEx(dc,(22.0*sx) as i32,(27.0*sy) as i32,(*APP).icon,icon_size,icon_size,0,0,3);}
                let y=((*APP).marker*sy) as i32;
                FillRect(dc,&Rect{left:(5.0*sx) as i32,top:y,right:(11.0*sx) as i32,bottom:y+(52.0*sy) as i32},(*APP).accent);
                EndPaint(h,&p);0
            }
            WM_CTLCOLORSTATIC|WM_CTLCOLORBTN|WM_CTLCOLOREDIT=>{
                let side=(&(*APP).controls).iter().find(|c|c.h==l).map(|c|c.x<266).unwrap_or(false);
                let color=if m==WM_CTLCOLOREDIT{rgb(28,49,61)}else if side{rgb(13,34,40)}else{rgb(12,25,38)};
                SetTextColor(w as H,rgb(235,248,248));SetBkColor(w as H,color);
                if m==WM_CTLCOLOREDIT{(*APP).edit}else if side{(*APP).side}else{(*APP).bg}
            }
            WM_COMMAND=>{
                let id=w&0xffff;let notification=(w>>16)&0xffff;
                if notification!=0{return 0;}
                if (101..=106).contains(&id){select(h,id);}
                else if id==GLASS||(LIGHT..=BEAUTIFUL).contains(&id){
                    if id==GLASS{(*APP).glass=checked(GLASS);}else{(*APP).quality=id-LIGHT;}
                    if let Err(e)=store_glass((*APP).glass,(*APP).quality){message(h,&format!("Не удалось сохранить стиль: {e}"));}
                    update_view();
                }
                else if id==ANIM{
                    (*APP).animated=checked(ANIM);if !(*APP).animated{KillTimer(h,1);(*APP).marker=(*APP).to;InvalidateRect(h,ptr::null(),0);}
                    if let Ok(d)=prefs_dir(){let _=fs::create_dir_all(&d);let _=fs::write(d.join("rust-animation.txt"),if (*APP).animated{"on"}else{"off"});}
                }else if [GO_NATIVE,GO_BACKEND,GO_LAB].contains(&id){
                    let result=if id==GO_NATIVE{launch_native(h)}else{backend(h,id==GO_LAB)};
                    if let Err(e)=result{message(h,&e.to_string());}
                }0
            }
            WM_TIMER=>{
                let t=((*APP).beginning.elapsed().as_secs_f64()/0.18).min(1.0);
                let e=1.0-(1.0-t).powi(3);(*APP).marker=(*APP).from+((*APP).to-(*APP).from)*e;
                if t>=1.0{KillTimer(h,1);}InvalidateRect(h,ptr::null(),0);0
            }
            WM_CLOSE=>{DestroyWindow(h);0}
            WM_DESTROY=>{KillTimer(h,1);PostQuitMessage(0);0}
            _=>DefWindowProcW(h,m,w,l)
        }
    }
    pub unsafe fn run(){
        let instance=GetModuleHandleW(ptr::null());
        let class=wide("WSMRustNativeWindow");
        let icon=LoadIconW(instance,1 as *const u16);
        let wc=WndClass{style:3,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance,icon,cursor:LoadCursorW(0,32512 as *const u16),background:0,menu:ptr::null(),class:class.as_ptr()};
        if RegisterClassW(&wc)==0{message(0,"Не удалось зарегистрировать окно Win32.");return;}
        let h=CreateWindowExW(0,class.as_ptr(),wide("Windows Sandbox Manager 2.15 • Rust").as_ptr(),WS_OVERLAPPEDWINDOW,0x80000000u32 as i32,0x80000000u32 as i32,1020,690,0,0,instance,ptr::null_mut());
        if h==0{message(0,"Не удалось создать окно.");return;}
        let face=wide("Segoe UI");
        let font=CreateFontW(-17,0,0,0,400,0,0,0,1,0,0,5,0,face.as_ptr());
        let title_font=CreateFontW(-28,0,0,0,600,0,0,0,1,0,0,5,0,face.as_ptr());
        let animated=prefs_dir().ok().and_then(|p|fs::read_to_string(p.join("rust-animation.txt")).ok()).map(|s|s.trim()!="off").unwrap_or(true);
        let (glass,quality)=load_glass();
        APP=Box::into_raw(Box::new(App{hwnd:h,instance,controls:Vec::new(),tab:101,selected_hv:102,bg:CreateSolidBrush(rgb(12,25,38)),side:CreateSolidBrush(rgb(13,34,40)),edit:CreateSolidBrush(rgb(28,49,61)),accent:CreateSolidBrush(rgb(96,211,178)),font,title_font,glass,quality,icon,animated,marker:110.0,from:110.0,to:110.0,beginning:Instant::now()}));
        initialise();ShowWindow(h,1);UpdateWindow(h);
        let mut msg:Msg=mem::zeroed();
        while GetMessageW(&mut msg,0,0,0)>0{TranslateMessage(&msg);DispatchMessageW(&msg);}
        let app=Box::from_raw(APP);APP=ptr::null_mut();
        for g in [app.bg,app.side,app.edit,app.accent,app.font,app.title_font]{if g!=0{DeleteObject(g);}}
    }
}
#[cfg(windows)]
fn main(){unsafe{win::run();}}
