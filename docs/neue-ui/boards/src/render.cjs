// Photograph every board page in out/ into the boards folder, at 2x (people look at them).
//   node docs/neue-ui/boards/src/render.cjs [filter]
const { chromium } = require('playwright');
const fs = require('node:fs');
const path = require('node:path');

(async () => {
  const out = path.join(__dirname, 'out');
  const dest = path.join(__dirname, '..');
  const filter = process.argv[2] || '';
  const browser = await chromium.launch();
  for (const f of fs.readdirSync(out).filter(f => f.endsWith('.html') && f.includes(filter)).sort()) {
    const file = path.join(out, f);
    const m = fs.readFileSync(file, 'utf8').match(/body\{width:(\d+)px;height:(\d+)px\}/);
    const page = await browser.newPage({ viewport: { width: Number(m[1]), height: Number(m[2]) }, deviceScaleFactor: 2 });
    await page.goto('file://' + file);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForLoadState('networkidle');
    await page.screenshot({ path: path.join(dest, f.replace('.html', '.png')) });
    await page.close();
    console.log(f);
  }
  await browser.close();
})();
