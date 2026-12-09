// Stills and numbers of round three (docs/neue-ui/material/round-3/): Drift in kai's Graphite, the five far layers and
// round two's Drift for reference, on the desk (builder, 1920 × 1080) and the phone (Decks, 412 × 916) at 2x, the band
// mid-window; the pick at pixel 1 too; the pick under a menu and a dialog; the page at desk and phone width. Then each
// structure's live numbers and its cost at 1920 × 1080 in headless Chromium's software canvas, at pixel 1, 2 and 4.
//   node tools/neue-ui-material/shoot-3.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/material/round-3.html");
const OUT = path.join(ROOT, "docs/neue-ui/material/round-3");
const S = ["0-drift-round-two", "1-stipple", "2-lattice", "3-scan", "4-constellation", "5-ordered"], IDS = ["drift2", "stipple", "lattices", "scan", "constellation", "ordered"];
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const b = await chromium.launch(), errors = [];
  const shots = [];
  S.forEach((n, s) => shots.push(["desk", 2, `s=${s}`, `${n}-desk.jpg`], ["phone", 2, `s=${s}`, `${n}-phone.jpg`]));
  shots.push(["desk", 2, "s=1&px=1", "1-stipple-pixel-1-desk.jpg"], ["phone", 2, "s=1&px=1", "1-stipple-pixel-1-phone.jpg"],
    ["desk", 1, "s=1&over=menu", "m-stipple-menu.jpg"], ["desk", 1, "s=1&over=dialog", "m-stipple-dialog.jpg"]);
  for (const [form, w, h] of [["desk", 1920, 1080], ["phone", 412, 916]]) for (const dsf of [1, 2]) {
    const todo = shots.filter(s => s[0] === form && s[1] === dsf); if (!todo.length) continue;
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dsf });
    pg.on("pageerror", e => errors.push(String(e)));
    for (const s of todo) {
      await pg.goto(`${FILE}?shot=${form}&${s[2]}`);
      await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 });
      await pg.screenshot({ path: path.join(OUT, s[3]), type: "jpeg", quality: dsf === 2 ? 84 : 90 });
    }
    await pg.close();
  }
  for (const [w, h, dsf, name] of [[1600, 1000, 1, "0-page-desk.png"], [390, 844, 2, "0-page-phone.png"]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dsf }); pg.on("pageerror", e => errors.push(String(e)));
    await pg.goto(FILE); await pg.waitForTimeout(6000); await pg.screenshot({ path: path.join(OUT, name) }); await pg.close();
  }
  const pg = await b.newPage({ viewport: { width: 1600, height: 1000 } });
  pg.on("pageerror", e => errors.push(String(e))); pg.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  await pg.goto(FILE); await pg.waitForTimeout(2000);
  for (const id of IDS) {
    await pg.evaluate(id => materialState.set({ structure: id }), id); await pg.waitForTimeout(10000);
    console.log(await pg.evaluate(() => {
      const costs = [];
      for (const px of (st().pixels ? [1, 2, 4] : [null])) { const keep = S.pixel; if (px) S.pixel = px; const o = []; for (let i = 0; i < 5; i++) { runBench(); o.push(window.__bench); } S.pixel = keep;
        const med = k => o.map(x => x[k]).sort((a, b) => a - b)[2]; costs.push(`${px ? "pixel " + px : "cell 4"}: field ${med("field").toFixed(2)} ms, structure ${med("shade").toFixed(2)} ms, drawing ${med("draw").toFixed(2)} ms`); }
      const light = sweep ? Math.max(...sweep.s7.light.filter(v => v < 0.6)).toFixed(2) : "?";
      return `== ${st().name}\nink ${minInk[0].toFixed(1)} : 1, quiet ${minQuiet[0].toFixed(1)} : 1, fastest change ${dYmax.toFixed(3)}, chroma ${cmax.toFixed(3)}, readable up to L ${light}\n${costs.join("\n")}`; }));
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors");
  await b.close();
})();
