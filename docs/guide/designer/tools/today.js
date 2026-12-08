// Today's standard layout of the section, cropped to its words' column: at 1366 the desk's, at 400 the phone's.
const { chromium } = require('playwright');
const [page, out] = process.argv.slice(2);
const id = 'the-mathematics-of-the-deck/a-hand-is-drawn-without-replacement';
(async () => {
  const b = await chromium.launch();
  for (const [w, pre] of [[1366, 'd-'], [400, '']]) {
    const p = await b.newPage({ viewport: { width: w, height: 900 } });
    await p.goto('file://' + page);
    await p.waitForTimeout(300);
    await p.addStyleTag({ content: '.head{display:none!important}' });
    const r = await p.evaluate((i) => { const e = document.getElementById(i); const b = e.getBoundingClientRect(); const fig = e.querySelector('figure'); const fb = fig.getBoundingClientRect(); return { top: b.top + scrollY, h: b.height, left: fb.left, w: fb.width }; }, pre + id);
    await p.setViewportSize({ width: w, height: Math.round(r.h) + 80 });
    await p.evaluate((y) => window.scrollTo(0, y), r.top - 24);
    await p.waitForTimeout(150);
    await p.screenshot({ path: `${out}/today-${w}.png`, clip: { x: Math.max(0, r.left - 24), y: 0, width: Math.min(w, r.w + 48), height: Math.round(r.h) + 72 } });
    console.log(w, Math.round(r.h));
    await p.close();
  }
  await b.close();
})();
