// Stills of the builder's layout round one (docs/neue-ui/layout/round-1/): each layout on the desk (1920 × 1080) and the
// laptop (1366 × 768) at 1x, and on the phone upright (412 × 916) at 2x, groups on, the pool and inspector shown, Light;
// my pick on Dark and Material too; the page at desk and phone width.
//   node tools/neue-ui-layout/shoot-1.js
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/layout/round-1.html");
const OUT = path.join(ROOT, "docs/neue-ui/layout/round-1");
const LAYOUTS = ["columns", "column", "deck", "shelf", "dock"];
const WIN = { desk: [1920, 1080, 1], laptop: [1366, 768, 1], phone: [412, 916, 2] };
(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const b = await chromium.launch(), errors = [];
  for (const [w, [W, H, dsf]] of Object.entries(WIN)) {
    const pg = await b.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: dsf }); pg.on("pageerror", e => errors.push(String(e)));
    const shots = LAYOUTS.map((l, i) => [`${i + 1}-${l}-${w}.jpg`, `layout=${l}`]);
    if (w !== "laptop") shots.push([`2-column-${w}-dark.jpg`, "layout=column&ground=dark"], [`2-column-${w}-material.jpg`, "layout=column&ground=material"]);
    shots.push([`0-today-${w}.jpg`, "layout=today"]);
    for (const [name, q] of shots) {
      await pg.goto(`${FILE}?shot=1&window=${w}&${q}`); await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 }); await pg.waitForTimeout(200);
      await pg.screenshot({ path: path.join(OUT, name), type: "jpeg", quality: 86 });
    }
    await pg.close();
  }
  for (const [w, h, dsf, name] of [[1600, 1000, 1, "0-page-desk.png"], [390, 844, 2, "0-page-phone.png"]]) {
    const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dsf }); pg.on("pageerror", e => errors.push(String(e)));
    await pg.goto(FILE); await pg.waitForFunction(() => window.__ready === true); await pg.waitForTimeout(300); await pg.screenshot({ path: path.join(OUT, name) }); await pg.close();
  }
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors"); await b.close();
})();
