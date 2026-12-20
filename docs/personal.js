"use strict";
// Browser-local source metadata only. Never fetch or publish the URL.
(function(){
 const modes=new Set(["win10","win11","win11-21h2"]);
 const key="wsm-personal-source-v2:";
 const meg=/^https:\/\/mega(?:\.nz|\.co\.nz)\/file\/[A-Za-z0-9_-]{8}#[A-Za-z0-9_-]{42}[AEIMQUYcgkosw048]$/;
 function normalize(mode,url,hash,size){
  url=String(url).trim();hash=String(hash).trim().toLowerCase();size=String(size??"").trim();
  if(!modes.has(mode))throw Error("edition");
  if(url.length>4096||!(meg.test(url)||(/^https:\/\/[a-z0-9.-]+\/[^?#\s\\]+$/i.test(url)&&!/^https:\/\/mega(?:\.nz|\.co\.nz)\//i.test(url))))throw Error("url");
  if(!/^[a-f0-9]{64}$/.test(hash))throw Error("hash");
  if(size&&!/^\d{1,12}$/.test(size))throw Error("size");
  const bytes=Number(size||0);if(!Number.isSafeInteger(bytes)||(bytes!==0&&(bytes<1048576||bytes>137438953472)))throw Error("size");
  return {mode,url,hash,bytes};
 }
 function encode(e){return ["WSM-IMAGE-CATALOG-2",e.mode,e.url,e.hash,String(e.bytes),""].join("\n");}
 if(typeof module!=="undefined"&&module.exports){module.exports={normalize,encode};return;}
 const form=document.getElementById("personal-form");if(!form)return;
 const edition=document.getElementById("personal-edition"),url=document.getElementById("personal-url"),hash=document.getElementById("personal-hash"),size=document.getElementById("personal-size"),status=document.getElementById("personal-status");
 const strings={
  ru:{edition:"Выбери редакцию Windows.",url:"Нужна прямая HTTPS-ссылка или ссылка MEGA на один файл с ключом.",hash:"SHA-256 должен содержать ровно 64 шестнадцатеричных символа.",size:"Введите точный размер от 1 МиБ до 128 ГиБ или оставьте пустым.",storage:"Хранилище браузера недоступно. Можно скачать TXT без сохранения.",saved:"Источник сохранён только в этом браузере.",loaded:"Источник восстановлен из локального хранилища.",empty:"Нет сохранённого источника для этой редакции.",cleared:"Локальный источник удалён.",exported:"TXT создан. Импортируй его в разделе «Мои образы» лаунчера RC15.",opening:"Открывается твоя ссылка. Сайт не проверяет содержимое VHDX."},
  en:{edition:"Select a Windows edition.",url:"Use a direct HTTPS URL or a MEGA single-file link with its key.",hash:"SHA-256 must contain exactly 64 hexadecimal characters.",size:"Enter exact bytes from 1 MiB to 128 GiB or leave blank.",storage:"Browser storage unavailable. You can still export TXT.",saved:"Source saved only in this browser.",loaded:"Source restored from local storage.",empty:"No saved source for this edition.",cleared:"Local source removed.",exported:"TXT created. Import it in RC15 My images.",opening:"Opening your own link. The site does not verify VHDX content."}
 };
 let last="empty",bad=false;
 function show(msg,error=false){last=msg;bad=error;const l=document.documentElement.lang==="en"?"en":"ru";status.textContent=strings[l][msg]||strings[l].storage;status.dataset.error=String(error);}
 function entry(){return normalize(edition.value,url.value,hash.value,size.value);}
 function load(){
  url.value="";hash.value="";size.value="";
  try{const raw=localStorage.getItem(key+edition.value);if(!raw){show("empty");return;}
   const e=JSON.parse(raw),v=normalize(edition.value,e.url,e.hash,e.bytes);url.value=v.url;hash.value=v.hash;size.value=v.bytes||"";show("loaded");
  }catch{show("storage",true);}
 }
 function attempt(fn){try{fn(entry());}catch(e){show(e.message in strings.ru?e.message:"storage",true);}}
 form.addEventListener("submit",e=>{e.preventDefault();attempt(v=>{localStorage.setItem(key+v.mode,JSON.stringify(v));show("saved");});});
 edition.addEventListener("change",load);
 document.getElementById("personal-clear").addEventListener("click",()=>{try{localStorage.removeItem(key+edition.value);url.value="";hash.value="";size.value="";show("cleared");}catch{show("storage",true);}});
 document.getElementById("personal-export").addEventListener("click",()=>attempt(v=>{const file=new Blob([encode(v)],{type:"text/plain;charset=utf-8"});const object=URL.createObjectURL(file);const a=document.createElement("a");a.href=object;a.download="wsm-personal-"+v.mode+".txt";document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(object),1000);show("exported");}));
 document.getElementById("personal-open").addEventListener("click",()=>attempt(v=>{window.open(v.url,"_blank","noopener,noreferrer");show("opening");}));
 document.getElementById("language").addEventListener("click",()=>show(last,bad));
 load();
})();
