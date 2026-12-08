// Stills and numbers of LAYOUT.md (docs/neue-ui/layout/layout-2/): layout 2 at every window LAYOUT.md names, with Ai off
// and docked, groups on (and off at 1920 × 1080), a pane hidden by hand, the phone's dock on each tab; then prints, as
// Markdown, every state's panes, deck and card widths for LAYOUT.md §6.
//   node tools/neue-ui-layout/shoot-2.js            (NUMBERS=1 prints the table only)
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
const FILE = "file://" + path.join(ROOT, "docs/neue-ui/layout/layout-2.html");
const OUT = path.join(ROOT, "docs/neue-ui/layout/layout-2");
const WIN = { d1920: [1920, 1080, 1], d1600: [1600, 900, 1], d1440: [1440, 900, 1], d1366: [1366, 768, 1], d1280: [1280, 720, 1], t1280: [1280, 800, 1], t800: [800, 1280, 1], phone: [412, 916, 2] };
(async () => {
  const b = await chromium.launch(), errors = [];
  if (!process.env.NUMBERS) {
    fs.mkdirSync(OUT, { recursive: true });
    for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
    for (const [w, [W, H, dsf]] of Object.entries(WIN)) {
      const pg = await b.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: dsf }); pg.on("pageerror", e => errors.push(String(e)));
      const shots = w === "phone" ? [["", "ai=0&inspector=0"], ["-card", "ai=0&inspector=1"], ["-groups", "ai=0&inspector=0&pool=0"]] : [["", "ai=0"], ["-ai", "ai=1"]];
      if (w === "d1920") shots.push(["-groups-off", "ai=0&groups=0"], ["-pool-hidden", "ai=0&pool=0"], ["-dark", "ai=1&ground=dark"], ["-material", "ai=1&ground=material"]);
      for (const [suffix, q] of shots) {
        await pg.goto(`${FILE}?shot=1&window=${w}&${q}`); await pg.waitForFunction(() => window.__ready === true, null, { timeout: 60000 }); await pg.waitForTimeout(200);
        await pg.screenshot({ path: path.join(OUT, `${w}${suffix}.jpg`), type: "jpeg", quality: 84 });
      }
      await pg.close();
    }
    for (const [w, h, dsf, name] of [[1600, 1000, 1, "0-page-desk.png"], [390, 844, 2, "0-page-phone.png"]]) {
      const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dsf }); pg.on("pageerror", e => errors.push(String(e)));
      await pg.goto(FILE); await pg.waitForFunction(() => window.__ready === true); await pg.waitForTimeout(300); await pg.screenshot({ path: path.join(OUT, name) }); await pg.close();
    }
  }
  const pg = await b.newPage(); await pg.goto(FILE); await pg.waitForFunction(() => window.__ready === true);
  console.log(await pg.evaluate(() => {
    const out = ["| Window | Pool | Column | Deck (w × h) | Groups on | Groups on, Ai docked | Groups off | Groups off, Ai docked |", "|---|---|---|---|---|---|---|---|"];
    for (const [wk, win] of Object.entries(WINDOWS)) {
      const base = { ...S, pool: true, inspector: true, ground: "light" }, cell = o => { const P = plan("spec", wk, { ...base, ...o }), f = P.deck.fit;
        return `${f.cm.toFixed(1)} / ${f.ce.toFixed(1)}` + (P.ladder && P.ladder.steps.length ? ` (${P.ladder.steps.join(",")})` : ""); };
      const P = plan("spec", wk, { ...base, groups: true, ai: false }), L = P.ladder;
      out.push(`| ${win.name.split(",")[0]} | ${L ? (L.pool || "layer") : "dock"} | ${L ? (L.col || "layer") : "dock"} | ${Math.round(P.deck.w)} × ${Math.round(P.deck.h)} | ${cell({ groups: true, ai: false })} | ${cell({ groups: true, ai: true })} | ${cell({ groups: false, ai: false })} | ${cell({ groups: false, ai: true })} |`);
    }
    return out.join("\n"); }));
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no errors"); await b.close();
})();
