// A friend with a phone at the Rust app's Lounge (tools/lounge/walk-phones.sh), by touch alone, against the host's own seat:
//
//   node walk-phone.js <url> <shots dir> <chromium|webkit> <iPhone 15|Pixel 7> <the deck's cards, by spaces>
//
// They tap the field and are given the keyboard, come in, paste a deck, sit down, throw, say something over the keyboard, turn
// the phone, hold a finger on a card, pinch, and come back to a tab whose connection went. Playwright's phones have a phone's
// size, touch and name, not its keyboard or its edges: the keyboard is one it is told of, and what a phone adds is not here.
'use strict';
const playwright = require('playwright');
const [url, shots, engine, device, cards] = process.argv.slice(2);
const ids = cards.split(' ').map(Number), all = Buffer.alloc(ids.length * 4);
ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
const code = `ydke://${all.toString('base64')}!!!`;
const who = `${engine}, ${device}`, name = `${engine}-${device.replace(/ /g, '-')}`;

// Where the page draws what they tap, on an iPhone 15 (393 by 659) and a Pixel 7 (412 by 839) and on either lying down: what it is,
// by the page's own name for it, how wide the page is, and the tap from the side it stands at (from the right below 0) and the top.
// `the_phones_walk_taps_what_it_means` (rust/crates/neue-pages/tests/lounge_guest.rs) reads these lines and asks the page, so a place
// that moved fails there, and it is the one way in: nothing here is tapped by numbers anywhere else.
const PLACES = [
  // The passcode.
  ["guest:code", 393, 60, 338], ["guest:code", 412, 60, 428],
  // The Decks, the box a deck is pasted in and its Add, under three lines of words.
  ["guest:screen:1", 393, -30, 24], ["guest:screen:1", 412, -30, 24],
  ["decks:code", 393, 90, 281], ["decks:code", 412, 90, 281],
  ["decks:add", 393, -48, 281], ["decks:add", 412, -48, 281],
  // The Lobby, a room, its empty seat, and the deck to use.
  ["guest:screen:0", 393, -101, 24], ["guest:screen:0", 412, -101, 24],
  ["lounge:go:0", 393, -50, 190], ["lounge:go:0", 412, -50, 190],
  ["lounge:sit:1", 393, -48, 360], ["lounge:sit:1", 412, -48, 360],
  ["lounge:ready:0", 393, -48, 446], ["lounge:ready:0", 412, -48, 446],
  // The dice, on the row of the Decks.
  ["duel:dice:1", 393, 168, 503], ["duel:dice:1", 412, 176, 580],
  // The log. It stands beside the screens where all of it fits, and else in a second row, which puts the table lower.
  ["guest:log", 393, 137, 68], ["guest:log", 412, 196, 24],
  // Its box: the log ends with the table or with the window, whichever is higher.
  ["duel:say", 393, 196, 635], ["duel:say", 412, 206, 600],
  // Lying down the log is a tab beside the table, and its box stands at the foot.
  ["duel:tab:1", 659, 76, 88], ["duel:tab:1", 839, 76, 88],
  ["duel:say", 659, 100, 375], ["duel:say", 839, 100, 394],
];

const holds = (is, what) => { console.log(`${is ? 'ok' : 'FAILED'}: ${who}: ${what}`); if (!is) process.exitCode = 1; };

(async () => {
  const browser = await playwright[engine].launch();
  const { defaultBrowserType, ...phone } = playwright.devices[device];
  const context = await browser.newContext({ ...phone, locale: 'en-US' });
  const page = await context.newPage(), wait = ms => page.waitForTimeout(ms);
  page.on('pageerror', e => holds(false, `the page is whole: ${e.message}`));
  // When the hidden field was given the keys, and whether it had them already: a phone opens no keyboard for one that has.
  await page.addInitScript(() => {
    window.raised = [];
    // The keyboard: a phone's stands over the page, which only the browser's `visualViewport` tells of.
    window.keyboard = tall => {
      Object.defineProperty(visualViewport, 'height', { configurable: true, get: () => innerHeight - tall });
      visualViewport.dispatchEvent(new Event('resize'));
    };
    const focus = HTMLElement.prototype.focus;
    HTMLElement.prototype.focus = function (how) {
      if (this.id === 'typed') window.raised.push(document.activeElement !== this);
      return focus.call(this, how);
    };
  });
  const said = [], told = [], sockets = [];
  await page.routeWebSocket(/\/ws(\?|$)/, ws => {
    const door = ws.connectToServer();
    ws.onMessage(text => { said.push([Date.now(), String(text)]); door.send(text); });
    door.onMessage(text => { told.push(String(text)); ws.send(text); });
    sockets.push([ws, door]);
  });
  await page.goto(url);
  await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
  await wait(1000);
  const { width, height } = page.viewportSize();
  const tap = async what => {
    const wide = page.viewportSize().width, place = PLACES.find(([is, at]) => is === what && at === wide);
    if (!place) throw new Error(`PLACES does not say where ${what} is at ${wide}`);
    const [, , x, y] = place;
    await page.touchscreen.tap(x < 0 ? x + wide : x, y);
    await wait(900);
  };
  const shot = what => page.screenshot({ path: `${shots}/${name}-${what}.png` });

  // The passcode's field has the keys as the page opens, and a phone shows no keyboard for that: the tap has to ask again.
  await page.evaluate(() => { window.raised = []; });
  await tap('guest:code');
  holds((await page.evaluate(() => window.raised)).includes(true), 'a tap on the passcode asks for the keyboard');
  holds(await page.evaluate(() => document.getElementById('typed').type) === 'password', 'and the keyboard is told to learn nothing');
  await page.keyboard.type('made-up-night');
  await page.keyboard.press('Enter');
  await wait(2500);
  await page.keyboard.type('Rin');
  await page.keyboard.press('Enter');
  await wait(1500);
  holds(told.some(text => /welcome/i.test(text)), 'they are let in');
  await tap('guest:screen:1');
  await tap('decks:code');
  await page.keyboard.type(code);
  await tap('decks:add');
  await shot('0-deck');
  await tap('guest:screen:0');
  await tap('lounge:go:0');
  await tap('lounge:sit:1');
  await shot('1-seated');
  await tap('lounge:ready:0');
  await wait(4000);
  await shot('2-table');
  const before = said.length;
  // A tap throws the dice. walk-phones.sh asks the host whether it saw them.
  await tap('duel:dice:1');
  await wait(4000);
  await shot('3-thrown');
  holds(said.length > before, 'a tap throws the dice');

  // The log's box over the keyboard, which leaves less than half of the window.
  await tap('guest:log');
  await shot('4-log');
  await page.evaluate(() => { window.raised = []; });
  await tap('duel:say');
  holds((await page.evaluate(() => window.raised)).includes(true), "a tap on the log's box asks for the keyboard");
  await page.evaluate(() => window.keyboard(336));
  await wait(700);
  await page.keyboard.type('hello from a phone');
  await wait(300);
  await shot('5-keyboard');
  await page.keyboard.press('Enter');
  await wait(700);
  holds(said.some(([, text]) => text.includes('hello from a phone')), 'what is typed over the keyboard is said');
  await page.evaluate(() => window.keyboard(0));
  await page.setViewportSize({ width: height, height: width });
  await wait(1000);
  await shot('6-on-its-side');
  // The log's box stands over the keyboard while that is up.
  await tap('duel:tab:1');
  await tap('duel:say');
  await page.evaluate(() => window.keyboard(200));
  await page.keyboard.type('and on its side');
  await wait(400);
  await shot('6-on-its-side-keyboard');
  await page.keyboard.press('Enter');
  await wait(700);
  holds(said.some(([, text]) => text.includes('and on its side')), 'and is said with the phone on its side');
  await page.evaluate(() => window.keyboard(0));
  const canvas = () => page.evaluate(() => { const r = document.getElementById('page').getBoundingClientRect(); return [r.width, r.height, innerWidth, innerHeight, scrollX, scrollY]; });
  const [w, h, iw, ih, sx, sy] = await canvas();
  holds(w === iw && h === ih && !sx && !sy, `on its side the page fills the window: ${w} by ${h} of ${iw} by ${ih}`);
  await page.setViewportSize({ width, height });
  await wait(700);
  await tap('guest:log');

  // Fingers as the page hears them: Playwright has one finger and no hold.
  const finger = (is, id, x, y) => page.evaluate(([is, id, x, y]) => {
    const event = new PointerEvent(is, { pointerId: id, pointerType: 'touch', isPrimary: id === 7, clientX: x, clientY: y, bubbles: true, cancelable: true });
    return document.getElementById('page').dispatchEvent(event);
  }, [is, id, x, y]);
  const kept = !(await page.evaluate(() => document.getElementById('page').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }))));
  const styles = await page.evaluate(() => { const s = getComputedStyle(document.body); return s.webkitUserSelect || s.userSelect; });
  holds(kept && styles === 'none', "a finger held on a card opens no menu of the phone's and chooses no words");
  await finger('pointerdown', 7, width / 2 - 20, height / 2);
  await finger('pointerdown', 8, width / 2 + 20, height / 2);
  for (let i = 1; i <= 8; i++) {
    await finger('pointermove', 7, width / 2 - 20 - 10 * i, height / 2);
    await finger('pointermove', 8, width / 2 + 20 + 10 * i, height / 2);
  }
  await finger('pointerup', 7, width / 2 - 100, height / 2);
  await finger('pointerup', 8, width / 2 + 100, height / 2);
  await wait(500);
  const zoom = await page.evaluate(() => (window.visualViewport ? visualViewport.scale : 1));
  holds(zoom === 1, `a pinch leaves the page its size: ${zoom}`);
  await shot('7-pinched');
  await finger('pointerdown', 7, width / 2, height - 30);
  await wait(900);
  await shot('8-held');
  await finger('pointerup', 7, width / 2, height - 30);
  await wait(500);

  // The tab put away, its connection gone meanwhile and the door out of reach for the first tries: looked at again, it tries at once.
  let times = said.filter(([, text]) => /"nick"/.test(text)).length;
  for (const [ws, door] of sockets.splice(0)) { await door.close(); await ws.close({ code: 1006 }).catch(() => ws.close()); }
  await wait(200);
  const looked = Date.now();
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await wait(3000);
  const back = said.filter(([, text]) => /"nick"/.test(text)).slice(times).map(([at]) => at - looked);
  // Not looked at, the first try is a second after the connection went.
  holds(back.length === 1 && back[0] < 700, `looked at again, the page is back at once: ${back} ms`);
  await shot('9-back');

  if (engine === 'chromium') {
    // An old phone: the processor four times slower than this one, while the table is drawn anew.
    const line = await context.newCDPSession(page);
    await line.send('Emulation.setCPUThrottlingRate', { rate: 4 });
    const took = await page.evaluate(async () => {
      const frame = window.Module._frame, took = [];
      window.Module._frame = now => { const at = performance.now(), drawn = frame(now); if (drawn) took.push(performance.now() - at); return drawn; };
      for (let i = 0; i < 12; i++) { dispatchEvent(new Event('resize')); await new Promise(done => setTimeout(done, 150)); }
      window.Module._frame = frame;
      return took.map(Math.round);
    });
    console.log(`${who}: the table drawn anew with a processor four times slower, in ms: ${took.join(' ')}`);
  }
  await browser.close();
})().catch(e => holds(false, `the walk went to its end: ${e.message.split('\n')[0]}`));
