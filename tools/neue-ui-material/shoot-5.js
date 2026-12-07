// Stills of round five (docs/neue-ui/material/round-5/): kai's Halftone base with my pick of motion, desk (builder,
// 1920 × 1080) and phone (Decks, 412 × 916) at 2x; each pointer reaction on the ground alone round the pointer at 2x
// (the pointer still, its trail behind it, a ripple 0.6 s old); the fourteen palettes on the desk at 1x; a menu and a
// dialog; the page at desk and phone width. Motion is not in a still: the numbers are panel-5.js, frames-5.js, sim-5.js.
//   node tools/neue-ui-material/shoot-5.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/material/round-5.html");
const OUT = path.join(ROOT, "docs/neue-ui/material/round-5");
const REACTS = ["none", "swell", "part", "wake", "ripple", "light", "lean", "specks", "calm"];
const PALETTES = ["kai", "deep-dusk", "ink-blue", "deep-sea", "night-violet", "ember", "umber", "frames-st", "frames-m", "mono-violet", "band-shift", "mist", "middle-slate", "middle-mist"];
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const b = await chromium.launch(), errors = [];
  const go = async (pg, q) => { await pg.goto(`${FILE}?${q}`); await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 }); };
  // my pick, with the pointer resting mid-stage after a stroke
  for (const [form, w, h, ptr] of [["desk", 1920, 1080, "980,520"], ["phone", 412, 916, "220,480"]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 }); pg.on("pageerror", e => errors.push(String(e)));
    await go(pg, `shot=${form}`); await pg.screenshot({ path: path.join(OUT, `a-pick-${form}.jpg`), type: "jpeg", quality: 84 });
    await go(pg, `shot=${form}&ptr=${ptr}`); await pg.screenshot({ path: path.join(OUT, `a-pick-pointer-${form}.jpg`), type: "jpeg", quality: 84 });
    await pg.close();
  }
  // each reaction alone, on the ground alone, 640 × 400 pt round the pointer at 2x
  { const pg = await b.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 2 }); pg.on("pageerror", e => errors.push(String(e)));
    for (const [i, r] of REACTS.entries()) { await go(pg, `shot=desk&screen=0&ptr=960,540&ripple=1&react=${r === "none" ? "" : r}`);
      await pg.screenshot({ path: path.join(OUT, `r${i}-${r}.jpg`), type: "jpeg", quality: 86, clip: { x: 640, y: 340, width: 640, height: 400 } }); }
    await pg.close(); }
  // the palettes, on the builder at 1x
  { const pg = await b.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 }); pg.on("pageerror", e => errors.push(String(e)));
    for (const [i, p] of PALETTES.entries()) { await go(pg, `shot=desk&palette=${p}`); await pg.screenshot({ path: path.join(OUT, `p${String(i).padStart(2, "0")}-${p}.jpg`), type: "jpeg", quality: 88 }); }
    for (const o of ["menu", "dialog"]) { await go(pg, `shot=desk&over=${o}`); await pg.screenshot({ path: path.join(OUT, `m-${o}.jpg`), type: "jpeg", quality: 88 }); }
    await pg.close(); }
  for (const [w, h, dsf, name] of [[1600, 1000, 1, "0-page-desk.png"], [390, 844, 2, "0-page-phone.png"]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dsf, hasTouch: w < 700 }); pg.on("pageerror", e => errors.push(String(e)));
    await pg.goto(FILE); await pg.waitForTimeout(6000); await pg.screenshot({ path: path.join(OUT, name) }); await pg.close();
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors");
  await b.close();
})();
