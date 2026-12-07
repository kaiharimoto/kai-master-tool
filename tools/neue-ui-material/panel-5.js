// Round five's panel test: every slider dragged end to end and back by the mouse, as a person would; the panel, every
// control in it and the stage must keep their boxes the whole time (kai: "it keeps shifting the slider panel").
//   node tools/neue-ui-material/panel-5.js [width height]      (412 900 for the phone layout, where only the page scrolls)
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
(async () => {
  const [w = 1600, h = 1000] = process.argv.slice(2).map(Number);
  const b = await chromium.launch(); const errors = [];
  const pg = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1, hasTouch: w < 700 });
  pg.on("pageerror", e => errors.push(String(e)));
  await pg.goto("file://" + path.join(ROOT, "docs/neue-ui/material/round-5.html")); await pg.waitForTimeout(2500);
  // turn every reaction on so its sliders can move
  await pg.evaluate(() => { for (const bt of document.querySelectorAll(".react .toggle")) if (!bt.classList.contains("on")) bt.click(); });
  await pg.waitForTimeout(300);
  const boxes = () => pg.evaluate(() => {
    const a = document.querySelector("aside"), st = a.scrollTop, o = a.getBoundingClientRect();
    const all = [...a.querySelectorAll(".ctl, .react, .ctl > *, .react > *, .swatch, section, #line, #copy")];
    const r = e => { const q = e.getBoundingClientRect(); return [Math.round((q.left - o.left) * 10) / 10, Math.round((q.top - o.top + st) * 10) / 10, Math.round(q.width * 10) / 10, Math.round(q.height * 10) / 10]; };
    const s = document.getElementById("stage").getBoundingClientRect(), c = document.getElementById("ground");
    return { aside: [o.left, o.top, o.width, o.height, a.scrollHeight], stage: [s.left, s.top, s.width, s.height, c.width, c.height], els: all.map(r) };
  });
  const base = await boxes();
  const n = await pg.evaluate(() => document.querySelectorAll("aside input[type=range]").length);
  let moved = [], drags = 0;
  for (let k = 0; k < n; k++) {
    const info = await pg.evaluate(k => { const i = document.querySelectorAll("aside input[type=range]")[k]; i.scrollIntoView({ block: "center" }); const r = i.getBoundingClientRect();
      return { x: r.left, y: r.top + r.height / 2, w: r.width, label: i.getAttribute("aria-label"), dis: i.disabled }; }, k);
    if (info.dis) { moved.push(`${info.label}: disabled, not dragged`); continue; }
    await pg.waitForTimeout(50);
    const b0 = await boxes();
    await pg.mouse.move(info.x + 3, info.y); await pg.mouse.down();
    const path = []; for (let i = 0; i <= 24; i++) path.push(i / 24); for (let i = 23; i >= 0; i--) path.push(i / 24);
    let worst = null;
    for (const f of path) { await pg.mouse.move(info.x + 3 + (info.w - 6) * f, info.y); await pg.waitForTimeout(16);
      if (path.indexOf(f) % 6 === 0) { const bb = await boxes(); const diff = JSON.stringify(bb.els) !== JSON.stringify(b0.els) || JSON.stringify(bb.aside) !== JSON.stringify(b0.aside) || JSON.stringify(bb.stage) !== JSON.stringify(b0.stage);
        if (diff && !worst) { const i = bb.els.findIndex((e, j) => JSON.stringify(e) !== JSON.stringify(b0.els[j])); worst = { at: f, el: i, before: b0.els[i], after: bb.els[i], aside: [b0.aside, bb.aside], stage: [b0.stage, bb.stage] }; } } }
    await pg.mouse.up(); drags++;
    if (worst) moved.push(`${info.label}: MOVED ${JSON.stringify(worst)}`);
  }
  await pg.waitForTimeout(400);
  const end = await boxes();
  console.log(`${drags} sliders dragged end to end and back at ${w}×${h}`);
  console.log(moved.length ? moved.join("\n") : "no box moved during any drag");
  console.log("stage unchanged:", JSON.stringify(end.stage) === JSON.stringify(base.stage), JSON.stringify(base.stage), JSON.stringify(end.stage));
  console.log("aside unchanged:", JSON.stringify(end.aside) === JSON.stringify(base.aside), JSON.stringify(base.aside), JSON.stringify(end.aside));
  const diffs = end.els.map((e, i) => JSON.stringify(e) !== JSON.stringify(base.els[i]) ? i : -1).filter(i => i >= 0);
  console.log("controls changed between start and end:", diffs.length);
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no page errors");
  await b.close();
})();
