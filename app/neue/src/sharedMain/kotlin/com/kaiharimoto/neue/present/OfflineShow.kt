package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import java.io.ByteArrayOutputStream
import java.util.Base64
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * An audience-only copy of the same frames the app draws. Only visible titles, sections and
 * encoded images cross this boundary. No network, guide data, speaker notes or personal files.
 */
internal class OfflineShow(private val show: CompiledShow) {
    private val out = ByteArrayOutputStream()
    private var count = 0
    private val mime = Base64.getEncoder()

    init {
        text(HEAD)
        text(quote(show.presentation.name))
        text(",\"frames\":[")
    }

    fun frame(at: Cursor, jpeg: ByteArray) {
        val slide = show.slides[at.slide]
        require(!slide.hidden)
        if (count++ > 0) text(",")
        val name = slide.title.ifBlank { "Slide " + (at.slide + 1) }
        text("[${at.slide},${at.step}," + quote(name) + "," + quote(slide.section.orEmpty()) + ",\"")
        out.write(mime.encode(jpeg))
        text("\"]")
    }

    fun finish(): ByteArray {
        require(count > 0)
        text(TAIL)
        return out.toByteArray()
    }

    private fun text(s: String) = out.write(s.encodeToByteArray())

    private fun quote(s: String) = Json.encodeToString(String.serializer(), s)
        .replace("<", "\\u003c").replace(">", "\\u003e").replace("&", "\\u0026")

    companion object {
        private const val HEAD = """<!doctype html><html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>Present</title><style>
*{box-sizing:border-box}
body{margin:0;background:#101010;color:white;font:17px/1.42 "Helvetica Neue",Arial,sans-serif}
#screen{position:fixed;inset:0;touch-action:pinch-zoom;user-select:none;-webkit-user-select:none;outline:none}
#art{width:100%;height:100%;object-fit:contain;display:block;pointer-events:none}
#screen.blank #art{visibility:hidden}
body.hide{cursor:none}
nav{position:fixed;left:0;top:0;bottom:0;width:min(100vw,29rem);overflow:auto;padding:24px 26px;background:#fff;color:#101010}
section{display:flex;align-items:center;justify-content:space-between;gap:12px}
button{font:inherit;background:transparent;border:0;color:inherit;text-align:left;padding:10px 0;cursor:pointer}
button:hover,button:focus{outline:none;text-decoration:underline}
[hidden]{display:none!important}
nav{scroll-padding-top:10rem;box-shadow:1px 0 #1112}
header{position:sticky;top:-24px;background:white;padding:10px 0 12px;z-index:1}
#find{display:block;width:100%;padding:8px 0;font:inherit;letter-spacing:-.015em;border:0;border-bottom:1px solid currentColor;border-radius:0;color:inherit;background:white}
#find:focus{outline:none;border-bottom:2px solid currentColor;padding-bottom:7px}
#list button{display:grid;grid-template-columns:3rem 1fr;width:100%;border-top:1px solid #e2e2e2;overflow-wrap:anywhere}
button[aria-current=true]{font-weight:700}
h2{font-size:1rem;font-weight:600;margin:2.4em 0 .85em}
p{color:#555;font-size:.9rem;margin:.5em 0 1.3em}
b{font-size:1.25rem;letter-spacing:-.035em}
#touch{display:none}
@media(hover:none),(pointer:coarse){#touch{display:block}#keys{display:none}nav,button{touch-action:manipulation}}
</style></head><body>
<main id="screen" tabindex="0" aria-label="Slideshow. Arrows to move, F for full screen, G for contents."><img id="art" draggable="false" alt=""></main>
<nav hidden aria-label="Contents"><header><section><b>Contents</b><button id="close">Close</button></section>
<input type="search" id="find" placeholder="Slide number, chapter or title" aria-label="Find a slide" autocomplete="off"></header>
<p id="touch">Tap right or left to move. Swipe up for contents.</p>
<p id="keys">← → &nbsp; Navigate &nbsp;&nbsp; F &nbsp; Full screen &nbsp;&nbsp; G &nbsp; Contents<br>B / W &nbsp; Blank screen &nbsp;&nbsp; Home / End &nbsp; First / Last</p>
<p id="empty" hidden>No matching slides.</p><div id="list"></div></nav>
<script type="application/json" id="show">{"title":"""
        private const val TAIL = """]}</script><script>
'use strict';
const data=JSON.parse(document.getElementById('show').textContent),frames=data.frames;
document.getElementById('show').remove();
document.title=data.title;
const screenEl=document.querySelector('main'),menu=document.querySelector('nav'),list=document.getElementById('list');
let art=document.getElementById('art'),i=0,serial=0,pointer=null,idle=0,cache=new Map();
const buttons=new Map(),finder=document.getElementById('find'),rows=[];
function filter(){
 const q=finder.value.trim().toLowerCase(),number=/^[0-9]+$/.test(q)?Number(q):null;
 const headings=new Set();let matches=0;
 rows.forEach(r=>{
    const hit=number===null?r.words.includes(q):number===r.number;
    r.button.hidden=!hit;
    if(hit){matches++;if(r.heading)headings.add(r.heading)}
 });
 list.querySelectorAll('h2').forEach(h=>h.hidden=!headings.has(h));
 document.getElementById('empty').hidden=!!matches
}
finder.oninput=()=>{filter();menu.scrollTop=0};
function hidePointer(){clearTimeout(idle);document.body.classList.remove('hide');idle=setTimeout(()=>{if(menu.hidden)document.body.classList.add('hide')},1400)}
function load(n){
 if(!frames[n])return null;
 if(cache.has(n))return cache.get(n);
 const pic=new Image();pic.alt=frames[n][2];pic.draggable=false;
 pic.src='data:image/jpeg;base64,'+frames[n][4];cache.set(n,pic);return pic
}
function blank(color){
 const same=screenEl.dataset.color===color;
 const value=same?'':color;screenEl.dataset.color=value;
 screenEl.classList.toggle('blank',!!value);screenEl.style.background=value
}
function go(n){
 if(screenEl.dataset.color){blank('');return}
 i=Math.min(frames.length-1,Math.max(0,n));const ticket=++serial;
 const pic=load(i);
 function paint(){
  if(serial!==ticket)return;
  if(pic!==art){art.removeAttribute('id');pic.id='art';art.replaceWith(pic);art=pic}
  for(const k of cache.keys())if(Math.abs(k-i)>1)cache.delete(k);
  load(i+1);load(i-1)
 }
 if(pic.complete)paint();else pic.onload=paint
}
function contents(open,search=false){
 menu.hidden=!open;hidePointer();
 if(open){
   finder.value='';filter();
   buttons.forEach((b,k)=>b.setAttribute('aria-current',String(k===frames[i][0])));
   if(search){menu.scrollTop=0;finder.focus()}
   else{const b=buttons.get(frames[i][0]);if(b){b.focus();b.scrollIntoView({block:'center'})}}
 }else screenEl.focus()
}
let heading=null;
frames.forEach((frame,n)=>{
 if(buttons.has(frame[0]))return;
 if(frame[3]){heading=document.createElement('h2');heading.textContent=frame[3];list.appendChild(heading)}
 const b=document.createElement('button'),num=document.createElement('span'),label=document.createElement('span');
 num.textContent=String(frame[0]+1).padStart(2,'0');label.textContent=frame[2];
 rows.push({number:frame[0]+1,heading,button:b,words:((heading?heading.textContent:'')+' '+frame[2]).toLowerCase()});
 b.append(num,label);b.onclick=()=>{contents(false);blank('');go(n)};list.appendChild(b);buttons.set(frame[0],b)
});
document.getElementById('close').onclick=()=>contents(false);
// A touch browser can suppress the first synthetic click immediately after a swipe.
// Handle a stationary tap only. Leave pan, zoom and keyboard activation to the browser.
let tap=null;
menu.onpointerdown=e=>{
 const b=e.target.closest('button');
 tap=b&&e.isPrimary&&e.pointerType==='touch'?[e.pointerId,e.clientX,e.clientY,b,menu.scrollTop]:null
};
menu.onpointercancel=()=>{tap=null};
menu.onpointerup=e=>{
 const t=tap;tap=null;
 if(!t||t[0]!==e.pointerId||Math.hypot(e.clientX-t[1],e.clientY-t[2])>11||Math.abs(t[4]-menu.scrollTop)>4)return;
 e.preventDefault();t[3].click()
};
function full(){
 if(document.fullscreenElement)document.exitFullscreen().catch(()=>{});
 else if(document.documentElement.requestFullscreen)document.documentElement.requestFullscreen().catch(()=>{})
}
window.addEventListener('keydown',e=>{
 if(e.altKey||e.ctrlKey||e.metaKey)return;
 const k=e.key.toLowerCase();
 if(e.target===finder){
  if(e.isComposing)return;
  if(k==='escape')contents(false);
  else if(k==='arrowdown'||k==='enter'){
   const first=rows.find(r=>!r.button.hidden);
   if(first){if(k==='enter')first.button.click();else first.button.focus()}
  }else return;
  e.preventDefault();return
 }
 if(k==='/')contents(true,true);
 else if(k==='g'||k==='?'||k==='escape'&&!menu.hidden)contents(menu.hidden);
 else if(!menu.hidden){
  if(!['arrowup','arrowdown'].includes(k))return;
  const shown=rows.filter(r=>!r.button.hidden).map(r=>r.button),j=shown.indexOf(document.activeElement);
  if(k==='arrowup'&&j<=0)finder.focus();
  else if(shown.length)shown[Math.max(0,Math.min(shown.length-1,j+(k==='arrowup'?-1:1)))].focus()
 }
 else if(['arrowright','arrowdown','pagedown',' ','enter'].includes(k))go(i+(e.shiftKey?-1:1));
 else if(['arrowleft','arrowup','pageup','backspace'].includes(k))go(i-1);
 else if(k==='home')go(0);else if(k==='end')go(frames.length-1);
 else if(k==='b')blank('black');else if(k==='w')blank('white');
 else if(k==='f')full();else if(k==='escape')blank('');else return;
 e.preventDefault()
});
screenEl.onpointerdown=e=>{if(e.isPrimary&&e.button===0)pointer=[e.clientX,e.clientY,e.pointerId]};
screenEl.onpointercancel=()=>{pointer=null};
screenEl.onpointerup=e=>{
 if(!pointer||e.pointerId!==pointer[2])return;
 const dx=e.clientX-pointer[0],dy=e.clientY-pointer[1];pointer=null;
 if(!menu.hidden){contents(false);return}
 if(Math.abs(dy)>55&&Math.abs(dx)<40){contents(true);return}
 go(i+((Math.abs(dx)>38?dx>0:e.clientX<innerWidth*.22)?-1:1))
};
screenEl.oncontextmenu=e=>{e.preventDefault();contents(menu.hidden)};
window.addEventListener('pointermove',hidePointer);hidePointer();go(0);
</script></body></html>"""
    }
}
