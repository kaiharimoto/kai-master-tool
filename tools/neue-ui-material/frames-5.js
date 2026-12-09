// Round five's frame test: frame gaps, the steps' cadence and the ground's clock, at rest, while a slider is dragged,
// around the publisher's saved-settings script (a stand-in db that answers after a second), with the pointer moving and
// after a resize. IFRAME=1 loads the page in a sandboxed iframe that never has focus, as claude.ai shows an artifact.
//   node tools/neue-ui-material/frames-5.js ;  IFRAME=1 node tools/neue-ui-material/frames-5.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs"), os = require("os");
const ROOT = path.resolve(__dirname, "../.."), PAGE = path.join(ROOT, "docs/neue-ui/material/round-5.html"), TMP = fs.mkdtempSync(path.join(os.tmpdir(), "material-"));
(async () => {
  const b = await chromium.launch(); const pg = await b.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: +(process.env.DSF || 2) });
  const errors = []; pg.on("pageerror", e => errors.push(String(e)));
  const url = "file://" + PAGE;
  let fr = pg;
  // the publisher's block, as the coordinator described it: await the db, read settings/latest, set once if untouched, then save on change
  const publisher = `(async () => { const db = await window.claude.use("db"); const saved = await db.get("settings/latest");
      if (saved && saved.state && !window.__touched) window.materialState.set(saved.state);
      let t = 0; window.materialState.onChange(s => { clearTimeout(t); t = setTimeout(() => db.set("settings/latest", { state: s, line: "", at: Date.now() }), 1200); }); })();`;
  const fake = `window.claude = { use: async () => { await new Promise(r => setTimeout(r, 1000)); return { get: async () => ({ state: { round: 5, ambient: "wander", palette: "kai", intensity: 0.66, speed: 2, inkA: { hue: 321, chroma: 0.016 } } }), set: async () => {} }; } };`;
  if (process.env.IFRAME) {
    const html = fs.readFileSync(PAGE, "utf8").replace("</body>", `<script>${fake}${publisher}</script></body>`);
    fs.writeFileSync(path.join(TMP, "r5pub.html"), html);
    fs.writeFileSync(path.join(TMP, "host.html"), `<!doctype html><body style="margin:0;background:#222"><input id="outside" style="position:absolute;left:0;top:0"><iframe sandbox="allow-scripts allow-popups" src="r5pub.html" style="position:absolute;left:0;top:30px;width:1600px;height:960px;border:0"></iframe></body>`);
    await pg.goto("file://" + path.join(TMP, "host.html")); await pg.focus("#outside");
    await pg.waitForTimeout(500); fr = pg.frames().find(f => f !== pg.mainFrame());
  } else { await pg.addInitScript(fake); await pg.goto(url); await pg.evaluate(publisher); }
  await fr.evaluate(() => {
    window.__g = []; let last = performance.now(); const f = t => { window.__g.push(t - last); last = t; requestAnimationFrame(f); }; requestAnimationFrame(f);
    window.__steps = []; window.__clk = [];
    const of = finish; window.finish = function () { window.__steps.push(performance.now()); window.__clk.push([performance.now(), CLK.t, CLK.off[0], CLK.off[1], CLK.off[4], CLK.off[5]]); return of.apply(this, arguments); };
  });
  const report = async label => { const g = await fr.evaluate(() => { const g = window.__g.slice(1), s = window.__steps, c = window.__clk; window.__g = []; window.__steps = []; window.__clk = [];
      const gs = g.slice().sort((a, b) => a - b), iv = s.slice(1).map((t, i) => t - s[i]).sort((a, b) => a - b);
      let jump = 0; for (let i = 1; i < c.length; i++) { const dt = (c[i][0] - c[i - 1][0]) / 1000, dc = c[i][1] - c[i - 1][1]; if (dc < 0) jump = Infinity; const v = Math.hypot(c[i][4] - c[i - 1][4], c[i][5] - c[i - 1][5]) / Math.max(dt, 1e-3); jump = Math.max(jump, v); }
      return { frames: g.length, p50: +gs[gs.length >> 1]?.toFixed(1), p95: +gs[Math.floor(gs.length * 0.95)]?.toFixed(1), max: +gs[gs.length - 1]?.toFixed(1), over33: g.filter(x => x > 33).length,
        steps: s.length, stepGapMedian: +(iv[iv.length >> 1] || 0).toFixed(1), stepGapMax: +(iv[iv.length - 1] || 0).toFixed(1), nearLayerMaxPtPerS: +jump.toFixed(1) }; });
    console.log(label.padEnd(36), JSON.stringify(g)); };
  await fr.waitForTimeout(4000); await report("first 4 s (load, publisher set at ~1 s)");
  await fr.waitForTimeout(4000); await report("at rest, 4 s");
  const box = await fr.evaluate(() => { const i = [...document.querySelectorAll("aside input[type=range]")].find(x => x.getAttribute("aria-label") === "Intensity"); i.scrollIntoView({ block: "center" }); const r = i.getBoundingClientRect(); return { x: r.left, y: r.top + r.height / 2, w: r.width }; });
  const oy = process.env.IFRAME ? 30 : 0;
  await pg.mouse.move(box.x + 2, box.y + oy); await pg.mouse.down();
  for (let i = 0; i <= 60; i++) { await pg.mouse.move(box.x + 2 + (box.w - 4) * i / 60, box.y + oy); await pg.waitForTimeout(40); }
  await pg.mouse.up(); await report("dragging intensity, 2.4 s");
  await fr.waitForTimeout(3000); await report("3 s after the drag");
  await fr.evaluate(() => materialState.set({ intensity: 0.5, palette: "ink-blue" })); await fr.waitForTimeout(3000); await report("3 s after materialState.set");
  for (let i = 0; i < 90; i++) { await pg.mouse.move(200 + i * 9, 300 + 120 * Math.sin(i / 9) + oy); await pg.waitForTimeout(33); }
  await report("pointer across the stage, 3 s");
  await pg.setViewportSize({ width: 1400, height: 900 }); await fr.waitForTimeout(3000); await report("3 s after a resize");
  console.log(await fr.evaluate(() => `step work ~${costMs.toFixed(1)} ms spread over frames, largest slice ${sliceMax.toFixed(1)} ms, tile ${L.cols}×${L.rows}, dpr ${dpr}, clock t ${CLK.t.toFixed(1)} s, hasFocus ${document.hasFocus()}, hidden ${document.hidden}`));
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no page errors"); await b.close();
})();
