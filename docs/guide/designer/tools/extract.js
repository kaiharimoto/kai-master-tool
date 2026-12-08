// The app's own formula drawings, out of the built page: each formula's and each worked step's `math` group with its box.
const { chromium } = require('playwright');
const fs = require('fs');
const [page, out] = process.argv.slice(2);
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1920, height: 1200 } });
  await p.goto('file://' + page);
  await p.waitForTimeout(300);
  const res = await p.evaluate(() => {
    const base = 'the-mathematics-of-the-deck/a-hand-is-drawn-without-replacement/';
    const grab = (fig) => {
      const g = fig && fig.querySelector('g.math');
      if (!g) return null;
      const bb = g.getBBox();
      return { html: g.outerHTML, x: bb.x, y: bb.y, w: bb.width, h: bb.height };
    };
    const out = {};
    // The wide desk sets a formula's words beside it: its figure is the formula alone.
    out.f3 = grab(document.getElementById('w-' + base + '3'));
    out.f4 = grab(document.getElementById('w-' + base + '4'));
    let el = document.getElementById('w-' + base + '5');
    for (let i = 0; i < 5 && el; i++) { out['s' + (i + 1)] = grab(el); el = el.nextElementSibling; }
    return out;
  });
  fs.writeFileSync(out, JSON.stringify(res, null, 1));
  console.log(Object.entries(res).map(([k, v]) => k + ' ' + (v ? `${v.w.toFixed(0)}x${v.h.toFixed(0)}` : 'none')).join('\n'));
  await b.close();
})();
