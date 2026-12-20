"use strict";
const en={
navPersonal:"My images",personalTitle:"My images",personalLead:"Add your trusted VHDX from MEGA or HTTPS. Links stay in this browser; export a source file for Rust RC15.",personalEdition:"System",personalSize:"Exact file size in bytes (optional)",personalSave:"Save on this device",personalClear:"Remove source",personalExport:"Download TXT for WSM ↓",personalOpen:"Open your own link ↗",personalHow:"How to start the image",personalStep1:"Enter the link and SHA-256 of the original VHDX, then save or download TXT.",personalStep2:"In Rust RC15 choose My images, select the Windows edition, then Import source.",personalStep3:"Click Download & prepare VM. The launcher checks size and SHA-256, then creates a differencing disk. The original remains the base.",personalPrivacy:"Local only",personalWarning:"The site does not publish personal links or send them to the catalog. TXT contains your MEGA access key: keep it private. Use only images you have permission to use.",

navDownload:"Download",navCatalog:"Images",navFeatures:"Features",heroTitle:"Your Windows.\nYour sandbox.",heroLead:"Native launcher for Windows Sandbox and Hyper-V. Set resources, choose images and work in an isolated virtual environment.",getRust:"Download Rust",seeCatalog:"Image catalog ↗",platform:"Windows x64 · Portable launcher · Open source",panelTitle:"Select environment",native:"Native environment",newAnd21:"Current and 21H2",metricSpeed:"Automatic builder profiles",metricSize:"Native x64 Rust EXE",metricEditions:"Independent editions",metricTests:"Build tested in CI",downloadKicker:"Get the app",downloadTitle:"Choose your edition",allReleases:"All releases ↗",recommended:"Recommended",rustDescription:"Native Win32 launcher, automated VHDX creation from Microsoft ISO, Hyper-V and Malware LAB. No separate backend directory.",downloadExe:"↓ Download EXE",releaseNotes:"Release notes ↗",cDescription:"Alternative edition with classic UI and the original Malware LAB observer. Feature sets differ.",testNotice:"RC14 is experimental. The EXE is published after Windows CI compilation, self-tests and UI smoke tests. Full installation in real Hyper-V still needs validation. Windows 11 requires 4 GiB RAM, 2 vCPU, 64 GiB virtual disk, Secure Boot and vTPM.",catalogTitle:"Windows images",catalogSubtitle:"Automatic Microsoft ISO download in the launcher or verified VHDX from trusted HTTPS / MEGA sources.",vhdxPending:"Build from ISO in launcher",officialIso:"Official ISO ↗",historical:"Historical Microsoft link; availability is not guaranteed.",currentBuild:"Build 26300 · x64 · Gen 2",evaluation:"Microsoft Evaluation media; SHA-256 checked against KB5130867.",ownTitle:"Build a ready VHDX",ownDescription:"In Rust RC14 open WSM Image Catalog, select Windows 10 LTSC 2019, Windows 11 21H2 or 26H2 and click Build VHDX. Choose an output path. WSM downloads the Microsoft ISO, checks SHA-256, installs Windows in an isolated VM, verifies Sysprep through temporary KVP and compacts the disk without host mounting. A newly downloaded ISO is removed after success. First boot requires OOBE; some hosts require vTPM confirmation. Upload to MEGA only with distribution rights. No Windows VHDX is hosted here.",catalogDocs:"Documentation ↗",featuresKicker:"Rust capabilities",featuresTitle:"Control your environment",f1Title:"Flexible resources",f1Desc:"Configure RAM, vCPU and virtual disk capacity with host capability checks.",f2Title:"No host mounting",f2Desc:"Install Windows inside Hyper-V, without mounting its VHDX into the host file system.",f3Desc:"Guest-side observer, manual log import and emergency power off. Isolation is not absolute.",f4Title:"Personal catalog",f4Desc:"Automatic VHDX builder with SHA-256, import, and HTTPS / MEGA catalog.",f5Title:"Session reset",f5Desc:"Differencing disks and checkpoints for prepared profiles without overwriting old files.",f6Title:"Lightweight UI",f6Desc:"Native Win32 controls, hover effects, themes, optional animations and fullscreen.",footer:"Independent project, not a Microsoft product. Windows is licensed by Microsoft.",reportBug:"Report a bug ↗"
};
const items=Array.from(document.querySelectorAll("[data-i]"));
const publicImages=new Map();
const original=new Map(items.map(e=>[e,e.textContent.trim()]));
let language="ru";
function setLanguage(value){
 language=value; document.documentElement.lang=value;
 for(const e of items){
 const key=e.dataset.i, text=value==="en"?en[key]:original.get(e);
 if(text===undefined)continue;
 if(key==="heroTitle"){e.replaceChildren();const parts=text.includes("\n")?text.split("\n"):["Твой Windows.","Твоя песочница."];e.append(document.createTextNode(parts[0]),document.createElement("br"),document.createTextNode(parts[1]));}
 else if(key==="vhdxPending"){const dot=document.createElement("span");dot.className="status-dot";e.replaceChildren(dot,document.createTextNode(text));}
 else e.textContent=text;
 }
 renderImageStatus();
 const toggle=document.getElementById("language");toggle.textContent=value==="en"?"RU":"EN";toggle.setAttribute("aria-label",value==="en"?"Переключить на русский":"Switch to English");
}
document.getElementById("language").addEventListener("click",()=>setLanguage(language==="ru"?"en":"ru"));

function renderImageStatus(){
 for(const e of document.querySelectorAll("[data-edition]")){
  const status=publicImages.get(e.dataset.edition);if(!status)continue;
  const dot=document.createElement("span");dot.className="status-dot";
  const label=status.ready?(language==="en"?"VHDX available":"VHDX доступен")+" • "+(status.bytes/1073741824).toFixed(2)+" GiB":(language==="en"?"Build from ISO in launcher":"Сборка из ISO в лаунчере");
  e.replaceChildren(dot,document.createTextNode(label+(status.ready?" • "+status.provider:"")));e.classList.toggle("available",status.ready);
  const card=e.closest(".image-card");let dl=card.querySelector(".vhdx-download");
  if(!status.ready){if(dl)dl.remove();continue;}
  if(!dl){dl=document.createElement("a");dl.className="primary wide vhdx-download";dl.rel="noopener noreferrer";e.after(dl);}
  dl.href=status.url;
  dl.textContent=status.provider==="MEGA"?(language==="en"?"Open VHDX on MEGA ↗":"Открыть VHDX в MEGA ↗"):(language==="en"?"Download VHDX ↓":"Скачать VHDX ↓");
  dl.title="SHA-256: "+status.sha;
 }
}
async function readImage(mode){
 try{
  const r=await fetch("catalog/"+mode+".txt",{cache:"no-store"});
  if(!r.ok)return;
  const data=await r.text();if(data.length>8192)return;
  const f=data.trimEnd().split(/\r?\n/);
  if(f[0]!=="WSM-PUBLIC-CATALOG-1"||f[1]!==mode||f[2]!=="x64"||f[3]!=="2")return;
  if(f.length===5&&f[4]==="unavailable"){publicImages.set(mode,{ready:false});}
  else if(f.length===8&&f[4]==="ready"&&/^\d+$/.test(f[5])&&Number(f[5])>=1048576&&Number(f[5])<=137438953472&&/^[a-f0-9]{64}$/i.test(f[7])){
   const mega=/^https:\/\/mega(?:\.nz|\.co\.nz)\/file\/[A-Za-z0-9_-]{8}#[A-Za-z0-9_-]{42}[AEIMQUYcgkosw048]$/.test(f[6]);
   const https=/^https:\/\/[a-z0-9.-]+\/[^?#\s\\]+$/i.test(f[6])&&!/^https:\/\/mega(?:\.nz|\.co\.nz)\//i.test(f[6]);
   if(mega||https)publicImages.set(mode,{ready:true,bytes:Number(f[5]),provider:mega?"MEGA":"HTTPS",url:f[6],sha:f[7]});
  }
  renderImageStatus();
 }catch{/* Offline or unpublished is not evidence of availability. */}
}
for(const m of ["win10","win11","win11-21h2"])readImage(m);
