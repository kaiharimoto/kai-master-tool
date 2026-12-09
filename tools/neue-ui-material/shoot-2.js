// Stills and numbers of round two (docs/neue-ui/material/round-2/):
//   each structure in Harbour on the desk (builder, 1920 × 1080) and the phone (Decks, 412 × 916) at 2x, the band mid-window;
//   each tuning on Mosaic on the desk; 7 : 1 beside 4.5 : 1; Mosaic under a menu and a dialog; the page at desk and phone width.
// Then each structure's live numbers and its cost at 1920 × 1080 in headless Chromium's software canvas.
//   node tools/neue-ui-material/shoot-2.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/material/round-2.html");
const OUT = path.join(ROOT, "docs/neue-ui/material/round-2");
const S = ["0-roundone", "1-mosaic", "2-drift", "3-grain", "4-dither", "5-screens", "6-loom"], T = ["harbour", "night", "aurora", "hearth", "graphite", "fog"];
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const b = await chromium.launch(), errors = [];
  const shots = [];
  S.forEach((n, s) => shots.push(["desk", 2, `s=${s}&tu=0`, `${n}-desk.jpg`], ["phone", 2, `s=${s}&tu=0`, `${n}-phone.jpg`]));
  T.forEach((n, tu) => shots.push(["desk", 1, `s=1&tu=${tu}`, `t${tu + 1}-${n}.jpg`]));
  shots.push(["desk", 2, "s=1&tu=0&rule=split", "c-harbour-7-beside-4.5.jpg"], ["desk", 2, "s=1&tu=5&rule=split", "c-fog-7-beside-4.5.jpg"],
    ["desk", 1, "s=1&tu=0&over=menu", "m-mosaic-menu.jpg"], ["desk", 1, "s=1&tu=0&over=dialog", "m-mosaic-dialog.jpg"]);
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
  // live numbers: each structure in Harbour on the desk, eight seconds running, then the cost (median of five)
  const pg = await b.newPage({ viewport: { width: 1600, height: 1000 } });
  pg.on("pageerror", e => errors.push(String(e))); pg.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  await pg.goto(FILE); await pg.waitForTimeout(2000);
  for (let s = 0; s < S.length; s++) {
    await pg.evaluate(s => materialState.set({ structure: ["lattice", "mosaic", "drift", "grain", "dither", "screens", "loom"][s], tuning: "harbour", rule: "7" }), s);
    await pg.waitForTimeout(10000);
    const nums = await pg.evaluate(() => document.getElementById("nums").innerText);
    const cost = await pg.evaluate(() => { const o = []; S.frozenByHand = true; for (let i = 0; i < 5; i++) { runBench(); o.push(window.__bench); } S.frozenByHand = false;
      const med = k => o.map(x => x[k]).sort((a, b) => a - b)[2]; return `cost at 1920 × 1080, median of five: field ${med("field").toFixed(2)} ms, structure ${med("shade").toFixed(2)} ms, drawing ${med("draw").toFixed(2)} ms`; });
    console.log("== " + S[s] + "\n" + nums.replace(/\n(?=[^\n]+\n)/g, (m) => m) + "\n" + cost);
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors");
  await b.close();
})();
