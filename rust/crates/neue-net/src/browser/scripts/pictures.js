(async () => {
  document.querySelectorAll('img[loading=lazy]').forEach(i => { try { i.loading = 'eager'; } catch (e) {} });
  const h = Math.max(document.body ? document.body.scrollHeight : 0, document.documentElement.scrollHeight);
  for (let y = 0; y < h && y < 60000; y += Math.max(400, innerHeight * 0.8)) { scrollTo(0, y); await new Promise(r => setTimeout(r, 120)); }
  scrollTo(0, document.body ? document.body.scrollHeight : 0);
  await new Promise(r => setTimeout(r, 600));
  scrollTo(0, 0);
  await Promise.all(Array.from(document.images).filter(i => !i.complete).map(i => new Promise(r => { i.onload = i.onerror = r; setTimeout(r, 4000); })));
  document.querySelectorAll('[data-nmt-pic]').forEach(e => e.removeAttribute('data-nmt-pic'));
  const out = [];
  let n = 0;
  for (const i of document.images) {
    const st = getComputedStyle(i);
    if (st.display === 'none' || st.visibility === 'hidden') continue;
    const w = i.naturalWidth || 0, h2 = i.naturalHeight || 0;
    if (w < 120 || h2 < 120) continue;
    n++;
    i.setAttribute('data-nmt-pic', String(n));
    let near = '';
    let e = i;
    for (let k = 0; k < 6 && e && near.length < 20; k++) {
      e = e.previousElementSibling || e.parentElement;
      if (e) near = (e.innerText || '').replace(/\s+/g, ' ').trim();
    }
    out.push({n, src: String(i.currentSrc || i.src || ''), alt: (i.alt || i.title || '').replace(/\s+/g, ' ').trim(), near: near.slice(-160), w, h: h2});
  }
  return JSON.stringify(out);
})()