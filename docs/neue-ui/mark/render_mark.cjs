// Draws one SVG to a PNG at an exact size, its ground left transparent unless the SVG paints one.
//   node render_mark.cjs <in.svg> <out.png> <px>
const { chromium } = require('playwright');
const fs = require('node:fs');

(async () => {
  const [src, out, px] = process.argv.slice(2);
  const size = Number(px);
  const svg = fs.readFileSync(src, 'utf8').replace(/width="[^"]*" height="[^"]*"/, `width="${size}" height="${size}"`);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 });
  await page.setContent(`<!doctype html><html><body style="margin:0;background:transparent">${svg}</body></html>`);
  await page.screenshot({ path: out, omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
  await browser.close();
})();
