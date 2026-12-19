// Guest-native filesystem audit using Windows' own signed administrators' tools.
// These commands are only placed in a NEW disposable Sandbox configuration.
// They are never executed on the host and never adjust code-integrity policies.
use crate::lab::{self,Entry};
use std::{fs,io::{self,Read},path::Path};
pub const FILE_AUDIT_GUID:&str="{0CCE921D-69AE-11D9-BED3-505054503030}";
// Write data, append/create subdirectory, write EA/attributes, delete child,
// DELETE, WRITE_DAC, WRITE_OWNER. No read or execute auditing.
pub const MASK:&str="0xD0156";
pub const EVENT_VIEWER:&str=r"C:\Windows\System32\eventvwr.exe";
pub const RESOURCE_MONITOR:&str=r"C:\Windows\System32\resmon.exe";
pub fn audit_commands()->[String;3]{
    [
        r"C:\Windows\System32\wevtutil.exe sl Security /ms:67108864 /rt:false /ab:false".into(),
        format!(r"C:\Windows\System32\auditpol.exe /resourceSACL /set /type:File /user:{{S-1-1-0}} /success /access:{MASK}"),
        format!(r"C:\Windows\System32\auditpol.exe /set /subcategory:{FILE_AUDIT_GUID} /success:enable")
    ]
}
pub fn config(memory:u64,app_share:Option<&Path>)->String{
    let commands=audit_commands().join(" && ");
    // The interactive console remains open to show auditpol/wevtutil failure or
    // success. No external script, custom executable, or policy bypass.
    let cmd=format!(r#"C:\Windows\System32\cmd.exe /d /k "{commands} && echo WSM: Windows audit configured && start "" {EVENT_VIEWER}""#);
    let share=match app_share{Some(p)=>format!("<MappedFolders><MappedFolder><HostFolder>{}</HostFolder><SandboxFolder>C:\\WSMApp</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder></MappedFolders>",lab::escape(&p.to_string_lossy())),None=>String::new()};
    format!("<Configuration><MemoryInMB>{memory}</MemoryInMB><Networking>Disable</Networking><VGpu>Disable</VGpu><VideoInput>Disable</VideoInput><AudioInput>Disable</AudioInput><ClipboardRedirection>Disable</ClipboardRedirection><PrinterRedirection>Disable</PrinterRedirection>{share}<LogonCommand><Command>{}</Command></LogonCommand></Configuration>",lab::escape(&cmd))
}
// Export with the guest's wevtutil, as plain XML. Bound ingestion; no XML parser,
// DTD, external entities, network access, native EVTX loading, or commands.
pub const EXPORT:&str=r#"wevtutil qe Security /q:"*[System[(EventID=4663 or EventID=4670 or EventID=4660)]]" /rd:true /c:3000 /f:xml /e:Events > "%USERPROFILE%\Desktop\WSM-audit.xml""#;
const MAX_XML:usize=32*1024*1024;
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn safe(s:&str)->String{s.chars().take(4096).map(|c|if c.is_control(){' '}else{c}).collect()}
fn xml_unescape(s:&str)->String{
    // Entity decoding performs just one pass, never resolves external resources.
    let mut out=String::new();let mut rest=s;
    while let Some(pos)=rest.find('&'){
        out.push_str(&rest[..pos]);let tail=&rest[pos+1..];
        if let Some(end)=tail.find(';').filter(|&i|i<=16){
            let e=&tail[..end];
            let c=match e{"amp"=>Some('&'),"lt"=>Some('<'),"gt"=>Some('>'),"quot"=>Some('"'),"apos"=>Some('\''),_=>if let Some(n)=e.strip_prefix("#x"){u32::from_str_radix(n,16).ok().and_then(char::from_u32)}else{e.strip_prefix('#').and_then(|n|n.parse::<u32>().ok()).and_then(char::from_u32)}};
            if let Some(c)=c{out.push(c);rest=&tail[end+1..];continue}
        }
        out.push('&');rest=tail;
    }
    out.push_str(rest);safe(&out)
}
fn tag_value<'a>(s:&'a str,tag:&str)->Option<&'a str>{
    let needle=format!("<{tag}");let start=s.find(needle.as_str())?+needle.len();
    let tail=&s[start..];if !tail.starts_with('>')&&!tail.starts_with(' '){return None}
    let body=tail.split_once('>')?.1;let close=format!("</{tag}>");Some(body.split_once(close.as_str())?.0)
}
fn attr<'a>(tag:&'a str,key:&str)->Option<&'a str>{
    for quote in ['"', '\'']{let key=format!("{key}={quote}");if let Some((_,tail))=tag.split_once(key.as_str()){return tail.split_once(quote).map(|p|p.0)}}None
}
fn data(s:&str,key:&str)->Option<String>{
    let mut rem=s;
    while let Some((_,tail))=rem.split_once("<Data "){
        let (head,body)=tail.split_once('>')?;if head.trim_end().ends_with('/'){if attr(head,"Name")==Some(key){return Some(String::new())}rem=body;continue}let (value,after)=body.split_once("</Data>")?;
        if attr(head,"Name")==Some(key){return Some(xml_unescape(value))}
        rem=after;
    }
    None
}
fn parse_event(s:&str)->Option<Entry>{
    let sys=tag_value(s,"System")?;
    let provider=sys.split_once("<Provider ")?.1.split_once('>')?.0;
    if attr(provider,"Name")!=Some("Microsoft-Windows-Security-Auditing"){return None}
    let id=tag_value(sys,"EventID")?.trim().parse::<u32>().ok()?;
    if !matches!(id,4660|4663|4670){return None}
    let time=attr(sys.split_once("<TimeCreated ")?.1.split_once('>')?.0,"SystemTime")?;
    let d=tag_value(s,"EventData")?;
    let obj=data(d,"ObjectName").unwrap_or_default();
    let ty=data(d,"ObjectType").unwrap_or_default();
    let proc=data(d,"ProcessName").unwrap_or_default();
    let access=data(d,"AccessMask").unwrap_or_default();
    // 4660 records deletion, but Windows does not include the deleted filename.
    let (kind,path)=if id==4660{
        ("AUDIT_DELETED",format!("Object name unavailable; handle {}",data(d,"HandleId").unwrap_or_default()))
    }else{
        if !ty.eq_ignore_ascii_case("File")||obj.is_empty(){return None}
        let mask=access.strip_prefix("0x").or_else(||access.strip_prefix("0X")).and_then(|s|u32::from_str_radix(s,16).ok()).unwrap_or(0);
        let kind=if id==4670{"AUDIT_ACL"}else if mask&0x10000!=0||mask&0x40!=0{"AUDIT_DELETE_ACCESS"}else if mask&0xc0000!=0{"AUDIT_ACL_ACCESS"}else if mask&0x116!=0{"AUDIT_WRITE"}else{"AUDIT_ACCESS"};
        (kind,obj)
    };
    let details=format!("{path} | Event {id} | Process {proc}{}",if access.is_empty(){String::new()}else{format!(" | Mask {access}")});
    Some(Entry{time:safe(time).chars().take(64).collect(),kind:kind.into(),path:safe(&details),old:String::new()})
}
fn parse_xml(s:&str)->io::Result<Vec<Entry>>{
    if s.contains("<!DOCTYPE")||s.contains("<!ENTITY"){return Err(invalid("DTD/entity declarations are not accepted"))}
    let mut rem=s;let mut rows=Vec::new();let mut count=0usize;
    // Only Event records (not Events containers or EventID tags).
    while let Some(pos)=rem.find("<Event"){
        let t=&rem[pos+6..];
        if !t.starts_with(' ')&&!t.starts_with('>')&&!t.starts_with('\n')&&!t.starts_with('\r'){rem=t;continue}
        let (_,body)=t.split_once('>').ok_or_else(||invalid("Malformed Event tag"))?;
        let (event,after)=body.split_once("</Event>").ok_or_else(||invalid("Incomplete Event XML"))?;
        count+=1;if count>20000{return Err(invalid("Too many XML events; export at most 3000"))}
        if let Some(row)=parse_event(event){if rows.len()==lab::MAX_ROWS{return Err(invalid("More than 5000 matching events; filter the export"))}rows.push(row);}
        rem=after;
    }
    if count==0||rows.is_empty(){return Err(invalid("No matching Windows filesystem audit events (4660, 4663, 4670)"))}
    Ok(rows)
}
pub fn load_xml(path:&Path)->io::Result<Vec<Entry>>{
    let mut bytes=Vec::new();fs::File::open(path)?.take((MAX_XML+1)as u64).read_to_end(&mut bytes)?;
    if bytes.len()>MAX_XML{return Err(invalid("XML export exceeds 32 MiB"))}
    let s=if bytes.starts_with(&[0xff,0xfe])||bytes.starts_with(&[0xfe,0xff])||bytes.starts_with(&[b'<',0])||bytes.starts_with(&[0,b'<']){
        let le=bytes.starts_with(&[0xff,0xfe])||bytes.starts_with(&[b'<',0]);let off=if bytes.starts_with(&[0xff,0xfe])||bytes.starts_with(&[0xfe,0xff]){2}else{0};
        let b=&bytes[off..];if b.len()%2!=0{return Err(invalid("Incomplete UTF-16 XML"))}
        let utf:Vec<u16>=b.chunks_exact(2).map(|x|if le{u16::from_le_bytes([x[0],x[1]])}else{u16::from_be_bytes([x[0],x[1]])}).collect();
        String::from_utf16(&utf).map_err(|_|invalid("Invalid UTF-16 XML"))?
    }else{String::from_utf8(bytes).map_err(|_|invalid("Expected UTF-8 or UTF-16 XML export"))?};
    parse_xml(&s)
}
pub fn self_test()->bool{
    let cfg=config(2048,None);let app=config(2048,Some(Path::new(r"C:\A&B")));
    let test=r#"<Events><Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event"><System><Provider Name="Microsoft-Windows-Security-Auditing"/><EventID>4663</EventID><TimeCreated SystemTime="2026-12-20T01:00:00.0000000Z"/></System><EventData><Data Name="ObjectType">File</Data><Data Name="ObjectName">C:\Users\Test\A&amp;B</Data><Data Name="ProcessName">C:\Windows\explorer.exe</Data><Data Name="AccessMask">0x4</Data></EventData></Event></Events>"#;
    !cfg.contains("<MappedFolders>")&&!cfg.contains("Observer.exe")&&cfg.contains("<Networking>Disable</Networking>")&&cfg.contains("<ClipboardRedirection>Disable</ClipboardRedirection>")&&cfg.contains("&amp;&amp;")&&cfg.contains(MASK)&&cfg.contains("67108864")&&app.contains("<ReadOnly>true</ReadOnly>")&&app.contains("A&amp;B")&&parse_xml(test).map(|r|r.len()==1&&r[0].kind=="AUDIT_WRITE"&&r[0].path.contains(r"C:\Users\Test\A&B")&&r[0].path.contains("explorer.exe")).unwrap_or(false)&&parse_xml("<!DOCTYPE Events><Events/>").is_err()&&parse_xml("<Event>").is_err()
}
