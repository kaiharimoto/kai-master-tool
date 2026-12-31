// A friend who hears the Rust app's Lounge and does not see it (tools/lounge/by-ear.sh): in through the passcode and a name, a deck, a seat, the
// dice and a hand of moves, at a desk and on a phone, by what the browser tells a screen reader alone. Nothing here knows where anything is drawn.
//
//   node by-ear.js <url> <shots dir> <the host's deck, by spaces> <desk|phone>
//
// It asks the browser's own tree of roles and names, and presses as a reader does: a click on the element, with no pointer. That a reader
// says it well is another matter, which needs one.
'use strict';
const engine = process.env.ENGINE || 'chromium', playwright = require('playwright'), fs = require('fs');
const [url, shots, deck, shape] = process.argv.slice(2);
const wait = ms => new Promise(done => setTimeout(done, ms));
const holds = (is, what) => { console.log(`${is ? 'ok' : 'FAILED'}: ${shape}: ${what}`); if (!is) process.exitCode = 1; return is; };

const code = ids => {
  const all = Buffer.alloc(ids.length * 4);
  ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
  return `ydke://${all.toString('base64')}!!!`;
};

(async () => {
  const browser = await playwright[engine].launch();
  const { defaultBrowserType, ...phone } = playwright.devices['Pixel 7'];
  if (engine === 'firefox') delete phone.isMobile;
  const context = await browser.newContext({ ...(shape === 'phone' ? phone : { viewport: { width: 1280, height: 800 } }), locale: 'en-US' });
  const page = await context.newPage();
  page.on('pageerror', e => holds(false, `the page is whole: ${e.message}`));
  // Everything said by itself, as a reader hears it come.
  await page.addInitScript(() => {
    window.news = [];
    addEventListener('DOMContentLoaded', () => new MutationObserver(all => { for (const one of all) if (one.target.id === 'notes') for (const node of one.addedNodes) window.news.push(node.textContent); })
      .observe(document.body, { childList: true, subtree: true }));
  });
  const tree = async name => { const words = await page.locator('body').ariaSnapshot(); fs.writeFileSync(`${shots}/${shape}-${name}.txt`, words); await page.screenshot({ path: `${shots}/${shape}-${name}.png` }); return words; };
  const news = () => page.evaluate(() => window.news);
  const finds = (role, name) => page.getByRole(role, { name });
  const press = async (role, name) => {
    const one = finds(role, name).first();
    if (!await one.waitFor({ state: 'attached', timeout: 10000 }).then(() => true, () => false)) { await tree('stopped'); console.log('FAILED: no', role, name); process.exit(1); }
    await one.evaluate(e => e.click());
    await wait(700);
  };
  const writes = async (name, words) => { await press('textbox', name); await page.keyboard.type(words); await wait(400); };
  const on = () => page.evaluate(() => { const e = document.activeElement; return `${e.getAttribute('role') || e.tagName.toLowerCase()} ${e.getAttribute('aria-label') || e.textContent}`; });

  const ready = () => page.evaluate(() => document.getElementById('ready').textContent);
  if (shape === 'desk') {
    // Whoever comes while it loads can turn it on then, and hears that it is there; and a key pressed before it could answer takes nobody's
    // first Tab (B1623).
    const slow = async route => { await wait(2500); await route.continue(); };
    const has = id => page.evaluate(id => document.activeElement.id === id, id);
    await page.route('**/guest.wasm', slow);
    await page.goto(url, { waitUntil: 'domcontentloaded' });
    await page.keyboard.press('Tab');
    holds(await has('hears') && await ready() === '', 'while it loads the first Tab comes to the button');
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
    await wait(1000);
    holds(await finds('textbox', /passcode/i).count() === 1 && await ready() === '', 'and pressed then, the page is read once it is there');
    await page.evaluate(() => localStorage.clear());
    await page.goto(url, { waitUntil: 'domcontentloaded' });
    for (const key of ['Enter', 'a', 'Tab']) await page.keyboard.press(key);
    await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
    holds(/^The Lounge is ready\. Press F2/.test(await ready()), `that it is there is said: ${await ready()}`);
    await page.keyboard.press('Tab');
    holds(await has('hears'), 'and the first Tab from then on comes to the button');
    await page.unroute('**/guest.wasm', slow);
  }
  await page.goto(url);
  await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
  await wait(1500);
  // Off as the page opens, and the first Tab of all comes to what turns it on, which is seen then and says itself.
  holds(await page.locator('#heard').count() === 0, 'nobody is told the page who did not ask for it');
  const button = () => page.evaluate(() => { const e = document.getElementById('hears'), r = e.getBoundingClientRect(); return [document.activeElement === e, r.width > 100 && getComputedStyle(e).clipPath === 'none', e.textContent]; });
  if (shape === 'desk') {
    holds(!(await button())[1], 'and the button is not in the way of who sees');
    await page.keyboard.press('Tab');
    const [has, seen, words] = await button();
    await page.screenshot({ path: `${shots}/${shape}-0-first-tab.png` });
    holds(has && seen && /screen reader/.test(words), `the first Tab comes to it: ${words}`);
    // Passed by, it is gone, and the page has the keys as before.
    await page.keyboard.press('Tab');
    holds(!(await button())[0] && !(await button())[1], 'and the next goes on');
    await page.reload();
    await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
    await wait(1500);
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
  } else await page.evaluate(() => document.getElementById('hears').click());
  await wait(500);
  holds(await page.locator('#heard').count() === 1, 'it is turned on');
  await tree('1-passcode');
  await writes(/passcode/i, 'not it');
  await press('button', 'Come in');
  await wait(1500);
  holds((await news()).some(said => said.includes('not the passcode')), `a wrong passcode is said: ${JSON.stringify(await news())}`);
  if (shape === 'desk') {
    // Dictated, or by an input method: it comes as the field's words and no keys, over the dots that stand for the ones before.
    const comes = change => page.evaluate(([name, change]) => {
      const e = document.querySelector(`#heard input[aria-label="${name}"]`);
      e.value = change === '-' ? e.value.slice(0, -1) : e.value + change;
      e.dispatchEvent(new Event('input', { bubbles: true }));
    }, ['Passcode', change]).then(() => wait(300));
    for (let i = 0; i < 8; i++) await page.keyboard.press('Backspace');
    for (const change of ['made-up-', 'nighx', '-', 't']) await comes(change);
  } else await writes(/passcode/i, 'made-up-night');
  // A phone's own field is a password's, which no reader reads out.
  holds(!(await page.locator('#heard').ariaSnapshot()).includes('made-up') && (shape === 'desk' || await page.evaluate(() => document.getElementById('typed').type) === 'password'), 'the passcode is told to nobody');
  await press('button', 'Come in');
  await wait(2500);
  await writes(/name/i, 'Rin');
  await press('button', 'Join');
  await wait(1500);
  holds((await news()).some(said => said.includes('in the Lounge')), 'and that they are in');
  await tree('2-lobby');
  if (shape === 'desk') {
    // By keys alone a reader is where the page's own keys are.
    await page.keyboard.press('Tab');
    await wait(500);
    const first = await on();
    await page.keyboard.press('Tab');
    await wait(500);
    holds(/^(radio|button)/.test(first) && await on() !== first, `Tab goes from ${first} to ${await on()}`);
    for (let i = 0; i < 12 && await on() !== 'button Your decks'; i++) { await page.keyboard.press('Tab'); await wait(300); }
    await page.keyboard.press('Enter');
    await wait(900);
    holds(await finds('heading', 'Your decks').count() === 1, 'and Enter presses what it is on, once');
    await press('radio', 'Lobby');
  }
  await press('radio', 'Decks');
  await writes(/ydke/, code(deck.split(' ').map(Number)));
  await press('button', 'Add');
  await wait(1200);
  await tree('3-decks');
  await press('radio', 'Lobby');
  await press('button', /Go in/);
  await tree('4-room');
  await press('button', /Sit/);
  await tree('5-seated');
  await press('button', /^Use/);
  await wait(4000);
  await tree('6-table');
  holds((await news()).some(said => /Rin draws 5 cards/.test(said)), 'the cards that were dealt are said');
  // The dice, and the first turn, which the host gives them: a tie is thrown again.
  // A phone's log stands over its table: opened to be written in, and shut again.
  const log = async () => { if (shape === 'phone') await press(await finds('button', 'Close').count() ? 'button' : 'switch', /^(Close|Log)$/); };
  const says = async words => {
    await log();
    await writes(/Say something/, words); await page.keyboard.press('Enter'); await wait(1500);
    await log();
  };
  const heard = async words => { for (let i = 0; i < 30; i++) { if ((await news()).some(said => words.test(said))) return true; await wait(200); } return false; };
  for (let i = 0; i < 8 && !(await news()).some(said => /wins the roll/.test(said)); i++) { await says('/roll'); await wait(2500); }
  if (!await heard(/goes (first|second)/)) await says('/go first');
  holds(await heard(/goes (first|second)/), `the dice and who goes first are said: ${(await news()).slice(-1)}`);
  const hand = finds('button', /^(?!A hidden card|Target)[^:]*, in hand, \d of 5$/);
  await hand.first().waitFor({ state: 'attached', timeout: 5000 }).catch(() => {});
  const cards = await hand.evaluateAll(all => all.map(e => e.getAttribute('aria-label')));
  holds(cards.length === 5, `their hand is told by its names: ${cards.join('; ')}`);
  await press('button', cards[0]);
  await tree('7-card');
  await press('button', /^Set/);
  await wait(1200);
  await tree('8-set');
  const left = await hand.count() + await finds('button', /^(?!A hidden card|Target)[^:]*, in hand, \d of 4$/).count();
  holds(left === 4 && await finds('button', /, Set, .*Zone/).count() > 0, 'a card is set by pressing it and what it can do');
  const before = (await news()).length;
  await says('/d');
  holds((await news()).slice(before).some(said => /draws/.test(said)), 'and one is drawn by a word');
  // What the page's reader costs whoever hears nothing: the table told, read and laid again, on a processor four times slower.
  const slower = engine === 'chromium' ? await context.newCDPSession(page) : null;
  if (slower) await slower.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  await page.evaluate(() => {
    const frame = window.Module._frame, asks = window.Module._asks; window.cost = [];
    let at = 0;
    window.Module._frame = now => { const drew = frame(now); at = performance.now(); return drew; };
    window.Module._asks = () => { const from = at; at = 0; if (from) queueMicrotask(() => window.cost.push(Math.round(performance.now() - from))); return asks(); };
  });
  for (let i = 0; i < 6; i++) await says('/d');
  const cost = await page.evaluate(() => window.cost);
  console.log(`${shape}: the table told again on a slower processor, in ms: ${cost.join(' ')}`);
  // And off again, by the last thing on the page: a phone has no F2.
  await page.evaluate(() => document.getElementById('unhears').click());
  await wait(500);
  holds(await page.locator('#heard').count() === 0 && await page.evaluate(() => localStorage.getItem('lounge.hears')) === null, 'it is turned off, and kept so');
  await browser.close();
})().catch(e => { console.log(`FAILED: ${e.message}`); process.exit(1); });
