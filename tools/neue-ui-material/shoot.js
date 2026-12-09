// Stills of round one: each proposal on the desk (builder, 1920 × 1080) and the phone (Decks, 412 × 916) at 2x,
// the desk under a menu and under a dialog, and the page itself; then each proposal's live numbers.
// The desk stills are JPEG at quality 92: a 3840 × 2160 PNG of card art is about 8 MB.
//   node tools/neue-ui-material/shoot.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/material/round-1.html");
const OUT = path.join(ROOT, "docs/neue-ui/material/round-1");
const NAMES = ["1-strata", "2-phosphor", "3-triad", "4-tide", "5-typecase", "6-castlight"];
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const b = await chromium.launch();
  const errors = [];
  const shots = [];
  for (let p = 0; p < NAMES.length; p++) {
    shots.push(["desk", "", `${NAMES[p]}-desk.jpg`], ["phone", "", `${NAMES[p]}-phone.png`], ["desk", "&over=menu", `${NAMES[p]}-desk-menu.jpg`], ["desk", "&over=dialog", `${NAMES[p]}-desk-dialog.jpg`]);
    shots[shots.length - 4].p = shots[shots.length - 3].p = shots[shots.length - 2].p = shots[shots.length - 1].p = p;
  }
  shots.push(Object.assign(["desk", "&colour=cards", "6-castlight-desk-cardart.jpg"], { p: 5 }));
  for (const [form, w, h] of [["desk", 1920, 1080], ["phone", 412, 916]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
    pg.on("pageerror", e => errors.push(String(e)));
    for (const s of shots.filter(s => s[0] === form)) {
      await pg.goto(`${FILE}?shot=${form}&p=${s.p}&t=40${s[1]}`);
      await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 });
      const file = path.join(OUT, s[2]);
      await pg.screenshot(file.endsWith(".jpg") ? { path: file, type: "jpeg", quality: 92 } : { path: file });
    }
    await pg.close();
  }
  const pg = await b.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
  pg.on("pageerror", e => errors.push(String(e)));
  pg.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  await pg.goto(FILE); await pg.waitForTimeout(3000);
  for (let p = 0; p < NAMES.length; p++) {
    await pg.keyboard.press(String(p + 1)); await pg.waitForTimeout(12000);
    if (p === 0) await pg.screenshot({ path: path.join(OUT, "0-page.png") });
    console.log("== " + NAMES[p] + "\n" + await pg.evaluate(() => document.getElementById("nums").innerText.replace(/\n(?=[A-Z][a-z]+( [a-z]+)*\n)/g, "\n")));
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors");
  await b.close();
})();
