// Shoots each sample page at its window width: a desktop composition at 1366, a phone one at 400.
const { chromium } = require('playwright');
const fs = require('fs');
const [dir, out] = process.argv.slice(2);
(async () => {
  const b = await chromium.launch();
  for (const f of fs.readdirSync(dir).filter((f) => f.endsWith('.html'))) {
    const w = f.includes('-phone-') ? 400 : 1366;
    const p = await b.newPage({ viewport: { width: w, height: 900 }, deviceScaleFactor: 1 });
    await p.goto('file://' + dir + '/' + f);
    await p.waitForTimeout(200);
    const el = await p.$('#v');
    await el.screenshot({ path: `${out}/${f.replace('.html', '.png')}` });
    await p.close();
  }
  await b.close();
})();
