// Shoots and measures the three stretches of today's page and of the mocks A and B at 1920, 1366 and 400 wide.
//   node shoot.js <textbook.html> <A.html> <B.html> <out_dir>
// Writes <variant>-<width>-<stretch>.png and measures.json: each stretch's height, the median characters per body line
// (lines of 30 characters or more), and today's whole page height at each width.
const { chromium } = require('playwright');
const fs = require('fs');

const [current, a, b, out] = process.argv.slice(2);
const WIDTHS = [1920, 1366, 400];
const STRETCHES = {
  prose: ['where-it-breaks'],
  cards: ['how-it-works/starters-14-cards', 'how-it-works/engine-6-cards'],
  maths: ['simultaneous-equation-cannons-from-zero/two-sums-so-two-equations', 'simultaneous-equation-cannons-from-zero/the-table-for-this-extra-deck'],
};

(async () => {
  const browser = await chromium.launch();
  const result = {};
  for (const [variant, file] of [['current', current], ['A', a], ['B', b]]) {
    for (const w of WIDTHS) {
      const page = await browser.newPage({ viewport: { width: w, height: 900 }, deviceScaleFactor: 1 });
      await page.goto('file://' + file);
      await page.waitForTimeout(400);
      const m = await page.evaluate(({ variant, STRETCHES }) => {
        const visible = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
        const region = (key) => {
          let els;
          if (variant === 'current') {
            els = [...document.querySelectorAll('[id]')].filter((e) => STRETCHES[key].some((p) => [p, 'd-' + p].some((q) => e.id === q || e.id.startsWith(q + '/'))) && visible(e));
          } else {
            els = [document.getElementById('stretch-' + key)];
          }
          const rs = els.map((e) => e.getBoundingClientRect());
          const top = Math.min(...rs.map((r) => r.top)) + scrollY;
          const bottom = Math.max(...rs.map((r) => r.bottom)) + scrollY;
          return { top, bottom, els };
        };
        const lines = (els) => {
          const counts = [];
          if (variant === 'current') {
            const byLine = new Map();
            const seen = new Set();
            els.forEach((e) => e.querySelectorAll('text').forEach((t) => {
              if (seen.has(t)) return; seen.add(t);
              if (t.getAttribute('font-size') !== '16' || !visible(t)) return;
              const svg = t.ownerSVGElement; const key = (svg ? [...document.querySelectorAll('svg')].indexOf(svg) : 0) + ':' + t.getAttribute('y');
              byLine.set(key, (byLine.get(key) || '') + t.textContent);
            }));
            byLine.forEach((s) => counts.push(s.length));
          } else {
            els.forEach((e) => e.querySelectorAll('p').forEach((p) => {
              if (!visible(p)) return;
              const walker = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
              const tops = new Map();
              let n;
              while ((n = walker.nextNode())) {
                for (let i = 0; i < n.length; i++) {
                  const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 1);
                  const rect = r.getBoundingClientRect(); if (!rect.height) continue;
                  const k = Math.round(rect.top);
                  tops.set(k, (tops.get(k) || 0) + 1);
                }
              }
              tops.forEach((c) => counts.push(c));
            }));
          }
          const long = counts.filter((c) => c >= 30).sort((x, y) => x - y);
          return long.length ? long[Math.floor(long.length / 2)] : null;
        };
        const res = { page: document.documentElement.scrollHeight, stretches: {} };
        for (const key of Object.keys(STRETCHES)) {
          const { top, bottom, els } = region(key);
          res.stretches[key] = { top: Math.round(top), height: Math.round(bottom - top), chars: lines(els) };
        }
        return res;
      }, { variant, STRETCHES });
      // Today's page: its sticky head hidden for the crop. Each stretch shot as the reader sees it scrolled there: the window
      // as tall as the stretch, so the sticky contents rail stands beside it as it does on the live page.
      await page.addStyleTag({ content: '.head{display:none!important}' });
      for (const [key, s] of Object.entries(m.stretches)) {
        const pad = 24;
        await page.setViewportSize({ width: w, height: s.height + 2 * pad });
        await page.evaluate((y) => window.scrollTo(0, y), Math.max(0, s.top - pad));
        await page.waitForTimeout(150);
        await page.screenshot({ path: `${out}/${variant}-${w}-${key}.png` });
      }
      result[`${variant}-${w}`] = m;
      await page.close();
    }
  }
  fs.writeFileSync(`${out}/measures.json`, JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 1));
  await browser.close();
})();
