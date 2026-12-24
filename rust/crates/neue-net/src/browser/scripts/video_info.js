(() => {
  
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
  if (v) {
    const r = v.getBoundingClientRect();
    return JSON.stringify({frame: '', duration: isFinite(v.duration) ? v.duration : 0, time: v.currentTime,
      ended: v.ended, paused: v.paused, x: r.left, y: r.top, w: r.width, h: r.height,
      tracks: v.textTracks ? v.textTracks.length : 0, drm: !!v.mediaKeys});
  }
  const f = document.querySelector('iframe[src*="player"], iframe[src*="vimeo"], iframe[src*="youtube"], iframe[src*="mux"], iframe[src*="wistia"], iframe[src*="video"]');
  return f ? JSON.stringify({frame: String(f.src)}) : 'null';
})()