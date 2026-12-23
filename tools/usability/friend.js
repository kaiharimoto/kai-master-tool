// A try of what a friend is sent (docs/usability/a-friends-guide.md): put at the end of a guide the app exported as HTML, it
// changes the phone's layout in place. Only for trying it with strangers; the app's own page is BookHtml's.
(()=>{
const lay=document.querySelector('.lay.phone'),q=(s,r=lay)=>r.querySelector(s),all=(s,r=lay)=>[...r.querySelectorAll(s)]
const css=document.createElement('style');css.textContent='.ty{font:400 16px/24px "BookSans",sans-serif;margin:12px 0}.ty.q{color:rgba(0,0,0,.62)}.ty b{font-weight:500}.ty.act{font-weight:500;padding:12px 24px 12px 0;display:inline-block;cursor:pointer;margin:0}.ty li{list-style:none;padding:2px 0}.ty ul{margin:0;padding:0}.said{position:fixed;left:24px;bottom:24px;background:#fff;padding:12px;z-index:9}';document.head.append(css)
const el=(t,c,h)=>{const e=document.createElement(t);e.className='ty '+c;e.innerHTML=h||'';return e},act=(w,f)=>{const e=el('span','act',w);e.onclick=ev=>{ev.stopPropagation();f(e)};return e}
const say=w=>{document.querySelector('.said')?.remove();const e=el('div','said',w);document.body.append(e);setTimeout(()=>e.remove(),5000)}
const copy=(t,w)=>{navigator.clipboard?.writeText(t).catch(()=>0);document.title='copied';window.copied=t;say(w)}
const names=f=>all('g[aria-label],g[role]',f).map(g=>(g.getAttribute('aria-label')||g.textContent).trim()).filter(Boolean)
const words=all('article text').map(t=>t.textContent).join(' ').split(/\s+/).length,mins=Math.max(1,Math.round(words/200))
q('header.cover figure:nth-of-type(2)').after(el('p','q',`A guide to a Yu-Gi-Oh! deck, for someone learning to play it. ${all('section.chapter').length} chapters, about ${mins} minute${mins>1?'s':''}. Tap a card to read it, or any words to copy them.`))
const figs=all('article[id$="the-deck"] > figure'),count=n=>{const m=new Map;n.forEach(x=>m.set(x,(m.get(x)||0)+1));return[...m]}
const deck=names(figs[1]),main=count(deck.slice(0,40)),extra=count(deck.slice(40)),lines=l=>l.map(([n,k])=>`${k} ${n}`).join('\n'),ul=l=>'<ul>'+l.map(([n,k])=>`<li><b>${k}</b>&nbsp; ${n}</li>`).join('')+'</ul>'
figs[2].remove();figs[3].remove();const box=el('div','',`<b>Main Deck, 40</b>${ul(main)}<br><b>Extra Deck, ${deck.length-40}</b>${ul(extra)}`);figs[1].after(box);box.after(act('Copy the list',()=>copy(lines(main)+'\n\nExtra Deck\n'+lines(extra),'Copied. Paste it into a message, a shop or a deck builder')))
all('article[id*="hands"] figure').filter(f=>names(f).length==5).forEach((f,i)=>{const n=names(f),s=f.querySelector('svg'),T=all('text',f).map(t=>t.textContent.trim()).join(' ');s.style.display='none'
 const pics=document.createElement('div');const full=s.cloneNode(true);full.style.display='block';const b=s.getAttribute('viewBox').split(' ').map(Number);full.setAttribute('viewBox',`${b[0]} ${b[1]+22} ${b[2]} 94`);full.setAttribute('height','94');full.style.cssText='display:block;overflow:hidden;height:94px';all('text',full).forEach(t=>t.remove());full.setAttribute('preserveAspectRatio','xMinYMin meet');pics.append(full)
 f.append(el('p','',`<b>Hand ${i+1}</b><br>${n.join(', ')}`),pics,el('p','q','What would you do first?'));f.append(act('Show the answer',e=>{const p=el('p','',T);e.replaceWith(p)}))})
all('article > figure').forEach(f=>{const T=all('text',f).map(t=>t.textContent.trim()).join(' ').trim();if(T.length<60||names(f).length>4||f.querySelector('.ty'))return;const r=el('div','');r.hidden=true;r.append(act('Copy these words',()=>copy(T,'Copied. Paste it to whoever you want to ask')));f.after(r);f.addEventListener('click',e=>{if(!e.target.closest('g[role],a'))r.hidden=!r.hidden})})
const foot=q('footer');all('figure',foot).forEach(f=>{if(f.textContent.trim()=='Sources')f.remove()})
})()
