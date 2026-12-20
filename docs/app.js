"use strict";
const en={
navDownload:"Download",navCatalog:"Images",navFeatures:"Features",heroTitle:"Your Windows.\nYour sandbox.",heroLead:"Native launcher for Windows Sandbox and Hyper-V. Set resources, choose images and work in an isolated virtual environment.",getRust:"Download Rust",seeCatalog:"Image catalog ↗",platform:"Windows x64 · Portable launcher · Open source",panelTitle:"Select environment",native:"Native environment",newAnd21:"Current and 21H2",metricSpeed:"UI startup in CI",metricSize:"Rust EXE size",metricEditions:"Independent editions",metricTests:"RC9 automated tests passed",downloadKicker:"Get the app",downloadTitle:"Choose your edition",allReleases:"All releases ↗",recommended:"Recommended",rustDescription:"Native Win32 launcher, image catalog, Hyper-V controls and Malware LAB. No separate backend directory.",downloadExe:"↓ Download EXE",releaseNotes:"Release notes ↗",cDescription:"Alternative edition with classic UI and the original Malware LAB observer. Feature sets differ.",testNotice:"RC9 is a prerelease. Windows CI tested compilation and UI. Real Hyper-V installation and export still need validation. 72 ms is one CI measurement, not a guarantee on every PC.",catalogTitle:"Windows images",catalogSubtitle:"Official ISO sources for guest installation and your own verified VHDX files.",vhdxPending:"VHDX not published",officialIso:"Official ISO ↗",historical:"Historical Microsoft link; availability is not guaranteed.",currentBuild:"Current edition · x64 · Gen 2",evaluation:"Microsoft evaluation media; license terms apply.",ownTitle:"Your own ready image",ownDescription:"In RC9 install Windows inside Hyper-V, shut down the VM and mark it ready. Export a VHDX and SHA-256. Add a direct HTTPS URL from authorized storage to the local catalog. We do not host copies of Windows.",catalogDocs:"Documentation ↗",featuresKicker:"Rust capabilities",featuresTitle:"Control your environment",f1Title:"Flexible resources",f1Desc:"Configure RAM, vCPU and virtual disk capacity with host capability checks.",f2Title:"No host mounting",f2Desc:"Install Windows inside Hyper-V, without mounting its VHDX into the host file system.",f3Desc:"Guest-side observer, manual log import and emergency power off. Isolation is not absolute.",f4Title:"Personal catalog",f4Desc:"Save HTTPS sources, verify SHA-256, reuse and export VHDX images.",f5Title:"Session reset",f5Desc:"Differencing disks and checkpoints for prepared profiles without overwriting old files.",f6Title:"Lightweight UI",f6Desc:"Native Win32 controls, hover effects, themes, optional animations and fullscreen.",footer:"Independent project, not a Microsoft product. Windows is licensed by Microsoft.",reportBug:"Report a bug ↗"
};
const items=Array.from(document.querySelectorAll("[data-i]"));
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
 const toggle=document.getElementById("language");toggle.textContent=value==="en"?"RU":"EN";toggle.setAttribute("aria-label",value==="en"?"Переключить на русский":"Switch to English");
}
document.getElementById("language").addEventListener("click",()=>setLanguage(language==="ru"?"en":"ru"));
