// Stills of round one: each proposal at desk and phone size, at 2x, and the whole page once.
//   node tools/neue-ui-material/shoot.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/material/round-1.html");
const OUT = path.join(ROOT, "docs/neue-ui/material/round-1");
const NAMES = ["1-strata", "2-phosphor", "3-triad", "4-tide", "5-typecase", "6-castlight"];
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const b = await chromium.launch();
  const errors = [];
  for (const [form, w, h] of [["desk", 1440, 900], ["phone", 390, 844]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
    pg.on("pageerror", e => errors.push(String(e)));
    for (let p = 0; p < NAMES.length; p++) {
      await pg.goto(`${FILE}?shot=${form}&p=${p}&t=40`);
      await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 });
      await pg.screenshot({ path: path.join(OUT, `${NAMES[p]}-${form}.png`) });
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
    console.log("== " + NAMES[p] + "\n" + await pg.evaluate(() => document.getElementById("nums").innerText.replace(/\n(?=[A-Z][a-z]+( [a-z]+)?\n)/g, "\n")));
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors");
  await b.close();
})();
