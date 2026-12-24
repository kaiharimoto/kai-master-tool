(async () => {
  
  function nmtVideos(root, out) {
    root.querySelectorAll('*').forEach(e => { if (e.tagName === 'VIDEO') out.push(e); if (e.shadowRoot) nmtVideos(e.shadowRoot, out); });
    return out;
  }
  function nmtVideo() {
    const all = nmtVideos(document, []);
    const area = v => { const r = v.getBoundingClientRect(); return r.width * r.height; };
    const real = all.filter(v => !v.loop && area(v) >= 160 * 90);
    const pick = (real.length ? real : all).sort((a, b) => area(b) - area(a))[0] || null;
    if (pick) window.__nmtVideo = pick;
    return pick;
  }

  const v = (window.__nmtVideo && window.__nmtVideo.isConnected) ? window.__nmtVideo : nmtVideo();
  if (!v) return '[]';
  const out = [];
  // Captions and subtitles only: a metadata track (thumbnails, one address a cue) or a chapters track is not what
  // was said (the red team, 1.1.52: it passed for captions, and the sound was never listened to).
  const pick = Array.from(v.textTracks || []).filter(t => t.kind === 'subtitles' || t.kind === 'captions');
  const english = pick.filter(t => !t.language || t.language.startsWith('en'));
  const use = (english.length ? english : pick).slice(0, 1);
  for (const t of use) if (t.mode === 'disabled') t.mode = 'hidden';
  await new Promise(r => setTimeout(r, 2500));
  for (const t of use) {
    for (const c of Array.from(t.cues || [])) {
      const words = String(c.text || '');
      if (!/^\s*(https?:)?\/\//.test(words)) out.push([c.startTime, words]);
    }
  }
  if (out.length) return JSON.stringify(out);
  for (const el of Array.from(v.querySelectorAll('track[src]:not([kind]), track[src][kind=subtitles], track[src][kind=captions]')).slice(0, 1)) {
    try {
      const r = await fetch(el.src, {credentials: 'include'});
      if (r.ok) return JSON.stringify([[-1, await r.text()]]);
    } catch (e) {}
  }
  return '[]';
})()