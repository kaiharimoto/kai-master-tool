const { chromium } = require('playwright');
const [dir, out] = process.argv.slice(2);
(async () => {
  const b = await chromium.launch();
  for (const [f, w] of [['section-desk.html', 1366], ['section-phone.html', 400]]) {
    const p = await b.newPage({ viewport: { width: w, height: 900 } });
    await p.goto('file://' + dir + '/' + f);
    await p.waitForTimeout(200);
    await (await p.$('#v')).screenshot({ path: `${out}/${f.replace('.html', '.png')}` });
    await p.close();
  }
  await b.close();
})();
