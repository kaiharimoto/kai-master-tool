// Round five's motion numbers, deterministic: 40 s of real time at 15 steps a second for each ambient and reaction, the same pointer path each time.
// per step: the change of each line's average under words (max over lines), the worst pixel, and the worst contrast under words
const { chromium } = require("playwright");
const path = require("path"), fs = require("fs");
const ROOT = path.resolve(__dirname, "../..");
//   node tools/neue-ui-material/sim-5.js
(async () => {
  const b = await chromium.launch(); const pg = await b.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
  await pg.goto("file://" + path.join(ROOT, "docs/neue-ui/material/round-5.html")); await pg.waitForTimeout(2500);
  const conf = [["ambient still", "still", []], ["ambient drift", "drift", []], ["ambient current", "current", []], ["ambient wander", "wander", []], ["ambient breath", "breath", []], ["ambient weather", "weather", []],
    ...["swell", "part", "wake", "ripple", "light", "lean", "specks", "calm"].map(r => ["pointer " + r + " (wander)", "wander", [r]]),
    ["my pick: wander + part, light, wake", "wander", ["part", "light", "wake"]], ["everything, weather", "weather", ["swell", "part", "wake", "ripple", "light", "lean", "specks"]]];
  for (const [name, amb, reacts] of conf) {
    const r = await pg.evaluate(([amb, reacts]) => {
      S.frozenByHand = true; const realNow = performance.now.bind(performance); let fake = realNow(); performance.now = () => fake;
      try {
        S.ambient = amb; for (const R of REACTS) S.react[R.id] = { on: reacts.includes(R.id), s: R.s, r: R.r || 40 };
        CLK.t = 0; CLK.field = 0; CLK.off = [0, 0, 0, 0, 0, 0]; PT.trail = []; PT.ripples = []; PT.env = 0; PT.inside = false; PT.snx = PT.sny = 0;
        layout();
        const f = FORMS[S.form], d = L.tile32, nr = underRects.length - 1; let prev = null, prevPx = null, lineMax = 0, pxMax = 0, ci = 99, cq = 99, lineSum = 0, n = 0;
        const ink = INKS[L.ink], a = S.quietA;
        for (let k = 0; k < 600; k++) {
          fake += 1000 / 15;
          const ptr = reacts.length > 0; if (ptr) { const u = k / 15; const x = f.w * (0.5 + 0.38 * Math.cos(u * 0.9)), y = f.h * (0.5 + 0.34 * Math.sin(u * 1.3));
            pointerAt({ x, y, in: true, nx: x / f.w * 2 - 1, ny: y / f.h * 2 - 1 }, fake); if (reacts.includes("ripple") && k % 22 === 0) PT.ripples.push({ x, y, t: fake, age: 0 }); }
          pointerTick(1 / 15, fake);
          fullStep(S.speed / 15);
          const box = new Float32Array(nr);
          for (let q = 0; q < nr; q++) { let s = 0, c = 0; for (let i = underRects[q]; i < underRects[q + 1]; i++) { const v = d[underPx[2 * i]], gy = pxY(v); s += gy; c++;
              if (k % 15 === 0) { if (underPx[2 * i + 1]) { const cc = contrast(Y(quietY(ink.byte, v & 255, a), quietY(ink.byte, (v >>> 8) & 255, a), quietY(ink.byte, (v >>> 16) & 255, a)), gy); if (cc < cq) cq = cc; } else { const cc = contrast(ink.Y, gy); if (cc < ci) ci = cc; } } }
            box[q] = c ? s / c : 0; }
          if (prev && k > 15) { let m = 0; for (let q = 0; q < nr; q++) m = Math.max(m, Math.abs(box[q] - prev[q])); lineMax = Math.max(lineMax, m * 15); lineSum += m * 15; n++; }
          prev = box;
        }
        return { lineMax: +lineMax.toFixed(4), lineMean: +(lineSum / n).toFixed(4), ink: +ci.toFixed(1), quiet: +cq.toFixed(1) };
      } finally { performance.now = realNow; S.frozenByHand = false; }
    }, [amb, reacts]);
    console.log(name.padEnd(38), JSON.stringify(r));
  }
  await b.close();
})();
