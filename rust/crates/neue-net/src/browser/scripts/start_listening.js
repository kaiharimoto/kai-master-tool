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

  const v = nmtVideo();
  if (!v) return 'no video';
  if (v.mediaKeys) return 'protected';
  window.__nmtChunks = [];
  window.__nmtError = '';
  // The film is played whether or not its sound can be had: a silent one has pictures, and one whose site keeps its sound to itself has too.
  let rec = null, why = '';
  const records = async stream => {
    if (!stream.getAudioTracks().length) await new Promise(r => setTimeout(r, 1500));
    const tracks = stream.getAudioTracks();
    if (!tracks.length) return;
    rec = new MediaRecorder(new MediaStream(tracks), {mimeType: 'audio/webm;codecs=opus'});
    rec.ondataavailable = async e => {
      if (e.data && e.data.size) {
        const b = new Uint8Array(await e.data.arrayBuffer());
        let s = '';
        for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
        window.__nmtChunks.push(btoa(s));
      }
    };
    rec.onerror = e => { window.__nmtError = String(e.error || e); };
    window.__nmtRecorder = rec;
  };
  try { await records((v.captureStream || v.mozCaptureStream).call(v)); } catch (e) { rec = null; why = String(e); }
  try {
    v.currentTime = 0;
    v.playbackRate = %rate%;
    await v.play();
  } catch (e) {
    return 'failed: ' + e;
  }
  try { if (rec) rec.start(5000); } catch (e) { rec = null; why = String(e); }
  return rec ? 'ok' : why ? 'unheard: ' + why : 'silent';
})()