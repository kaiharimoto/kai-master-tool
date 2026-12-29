// A friend with a phone at the Rust app's Lounge (tools/lounge/walk-phones.sh), by touch alone, against the host's own seat:
//
//   node walk-phone.js <url> <shots dir> <chromium|webkit> <iPhone 15|Pixel 7> <the deck's cards, by spaces>
//
// They tap the field and are given the keyboard, come in, paste a deck, sit down, throw, say something over the keyboard, turn
// the phone, hold a finger on a card, pinch, and come back to a tab whose connection went. Playwright's phones have a phone's
// size, touch and name, not its keyboard or its edges: the keyboard is one it is told of, and what a phone adds is not here.
// The taps are where the page draws things at 393 by 659 and 412 by 839: from the top, and from the side they stand at. Concede and
// the log stand beside the screens where all of it fits, as with this name on the wider phone and on either lying down, and else in
// a second row, which puts the table lower.
'use strict';
const playwright = require('playwright');
const [url, shots, engine, device, cards] = process.argv.slice(2);
const ids = cards.split(' ').map(Number), all = Buffer.alloc(ids.length * 4);
ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
const code = `ydke://${all.toString('base64')}!!!`;
const who = `${engine}, ${device}`, name = `${engine}-${device.replace(/ /g, '-')}`;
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
  const tap = async (x, y) => { await page.touchscreen.tap(x < 0 ? x + width : x, y); await wait(900); };
  const shot = what => page.screenshot({ path: `${shots}/${name}-${what}.png` });

  // The passcode's field has the keys as the page opens, and a phone shows no keyboard for that: the tap has to ask again.
  await page.evaluate(() => { window.raised = []; });
  await tap(60, height / 2 + 9);
  holds((await page.evaluate(() => window.raised)).includes(true), 'a tap on the passcode asks for the keyboard');
  holds(await page.evaluate(() => document.getElementById('typed').type) === 'password', 'and the keyboard is told to learn nothing');
  await page.keyboard.type('made-up-night');
  await page.keyboard.press('Enter');
  await wait(2500);
  await page.keyboard.type('Rin');
  await page.keyboard.press('Enter');
  await wait(1500);
  holds(told.some(text => /welcome/i.test(text)), 'they are let in');
  await tap(-30, 24);
  // The words over it take three lines on the narrower phone and two on the wider.
  const pastes = width < 400 ? 281 : 261;
  await tap(90, pastes);
  await page.keyboard.type(code);
  await tap(-48, pastes);
  await shot('0-deck');
  await tap(-101, 24);
  await tap(-50, 190);
  await tap(-48, 360);
  await shot('1-seated');
  await tap(-48, 446);
  await wait(4000);
  await shot('2-table');
  const before = said.length;
  const log = width < 400 ? [137, 68] : [196, 24];
  // The dice lie on the row of the Decks: a tap throws them. walk-phones.sh asks the host whether it saw them.
  await tap(width * 0.427, width < 400 ? 503 : 580);
  await wait(4000);
  await shot('3-thrown');
  holds(said.length > before, 'a tap throws the dice');

  // The log's box over the keyboard, which leaves less than half of the window.
  await tap(...log);
  await shot('4-log');
  await page.evaluate(() => { window.raised = []; });
  // The log ends with the table or with the window, whichever is higher.
  await tap(width / 2, width < 400 ? height - 24 : 600);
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
  // The log is a tab beside the table there, and its box stands at the foot, or over the keyboard while that is up.
  await page.touchscreen.tap(76, 88);
  await wait(700);
  await page.touchscreen.tap(100, width - 18);
  await wait(700);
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
  await tap(...log);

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
