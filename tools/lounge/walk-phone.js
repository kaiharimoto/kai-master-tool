// A friend with a phone at the Rust app's Lounge (tools/lounge/walk-phones.sh), by touch alone, against the host's own seat:
//
//   node walk-phone.js <url> <shots dir> <chromium|webkit|firefox> <iPhone 15|iPhone 7|Pixel 7> <the deck's cards, by spaces>
//
// With "+old" after the phone's name the browser is without what came after Safari 15.2, the oldest the page says it runs in: an
// iPhone 7 has no newer one. (What the engine itself lacked then, no engine of today can show.)
//
// They tap the field and are given the keyboard, come in, paste a deck, sit down, throw, say something over the keyboard, turn
// the phone, hold a finger on a card, pinch, carry a card to the field, draw, end their turn, come back to a tab whose connection
// went, again after the network was gone for half a minute, and once more after their browser forgot what the page kept. Playwright's phones have a phone's
// size, touch and name, not its keyboard or its edges: the keyboard is one it is told of, and what a phone adds is not here.
'use strict';
const playwright = require('playwright');
const [url, shots, engine, phoned, cards] = process.argv.slice(2);
const device = phoned.replace(/\+old$/, ''), old = device !== phoned;
const ids = cards.split(' ').map(Number), all = Buffer.alloc(ids.length * 4);
ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
const code = `ydke://${all.toString('base64')}!!!`;
const who = `${engine}, ${device}${old ? ', old' : ''}`, name = `${engine}-${phoned.replace(/[ +]/g, '-')}`;

// Where the page draws what they tap, on an iPhone 15 (393 by 659), a Pixel 7 (412 by 839) and an iPhone 7 (375 by 667) and on each lying down: what it is,
// by the page's own name for it, how wide the page is, and the tap from the side it stands at (from the right below 0) and the top.
// `the_phones_walk_taps_what_it_means` (rust/crates/neue-pages/tests/lounge_guest.rs) reads these lines and asks the page, so a place
// that moved fails there, and it is the one way in: nothing here is tapped by numbers anywhere else.
const PLACES = [
  // The passcode.
  ["guest:code", 393, 60, 338], ["guest:code", 412, 60, 428], ["guest:code", 375, 60, 352],
  // The Decks, the box a deck is pasted in and its Add, under three lines of words.
  ["guest:screen:1", 393, -30, 24], ["guest:screen:1", 412, -30, 24], ["guest:screen:1", 375, -44, 24],
  ["decks:code", 393, 90, 281], ["decks:code", 412, 90, 281], ["decks:code", 375, 90, 281],
  ["decks:add", 393, -48, 281], ["decks:add", 412, -48, 281], ["decks:add", 375, -48, 281],
  // A deck from a file, and the one pasted saved as one.
  ["decks:upload", 393, 66, 216], ["decks:upload", 412, 66, 216], ["decks:upload", 375, 66, 216],
  ["decks:file:0", 393, 223, 368], ["decks:file:0", 412, 223, 368], ["decks:file:0", 375, 223, 368],
  // The Lobby, a room, its empty seat, and the deck to use.
  ["guest:screen:0", 393, -101, 24], ["guest:screen:0", 412, -101, 24], ["guest:screen:0", 375, -101, 24],
  ["lounge:go:0", 393, -50, 190], ["lounge:go:0", 412, -50, 190], ["lounge:go:0", 375, -56, 190],
  ["lounge:sit:1", 393, -48, 360], ["lounge:sit:1", 412, -48, 360], ["lounge:sit:1", 375, -48, 358],
  ["lounge:ready:0", 393, -48, 446], ["lounge:ready:0", 412, -48, 446], ["lounge:ready:0", 375, -48, 444],
  // How much of the other player's moves waits for them: the last of four, on a line of its own.
  ["lounge:waits:3", 393, 294, 574], ["lounge:waits:3", 412, 294, 574], ["lounge:waits:3", 375, 80, 620],
  // The dice, on the row of the Decks.
  ["duel:dice:1", 393, 168, 503], ["duel:dice:1", 412, 176, 580], ["duel:dice:1", 375, 159, 502],
  // The log. It stands beside the screens where all of it fits, and else in a second row, which puts the table lower.
  ["guest:log", 393, 137, 68], ["guest:log", 412, 196, 24], ["guest:log", 375, 136, 68],
  // Its box: the log ends with the table or with the window, whichever is higher.
  ["duel:say", 393, 196, 635], ["duel:say", 412, 206, 600], ["duel:say", 375, 206, 640],
  // Lying down the log is a tab beside the table, and its box stands at the foot.
  ["duel:tab:1", 659, 76, 88], ["duel:tab:1", 839, 76, 88], ["duel:tab:1", 667, 76, 88],
  ["duel:say", 659, 100, 375], ["duel:say", 839, 100, 394], ["duel:say", 667, 100, 343],
  // The last card of the five in their hand, and the middle of their Monster Zones.
  ["the hand", 393, 251, 628], ["the hand", 412, 265, 806], ["the hand", 375, 238, 638],
  ["the field", 393, 160, 420], ["the field", 412, 167, 505], ["the field", 375, 152, 422],
];

const holds = (is, what) => { console.log(`${is ? 'ok' : 'FAILED'}: ${who}: ${what}`); if (!is) process.exitCode = 1; };

(async () => {
  const browser = await playwright[engine].launch(engine === 'firefox' ? { firefoxUserPrefs: { 'ui.primaryPointerCapabilities': 1, 'ui.allPointerCapabilities': 1 } } : {});
  const { defaultBrowserType, ...phone } = playwright.devices[device];
  // Playwright's Firefox has no phones: a page of a phone's size, whose first pointer is a finger.
  if (engine === 'firefox') delete phone.isMobile;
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
  if (old) await page.addInitScript(() => {
    for (const [of, names] of [[AbortSignal, ['timeout', 'any']], [Object, ['hasOwn', 'groupBy']], [Promise, ['withResolvers', 'try']],
      [Array.prototype, ['at', 'findLast', 'findLastIndex', 'toSorted', 'toReversed', 'toSpliced', 'with']], [String.prototype, ['at', 'isWellFormed']],
      [Object.getPrototypeOf(Uint8Array.prototype), ['at', 'findLast', 'toSorted']], [HTMLElement.prototype, ['showPopover']], [Response, ['json']],
      [window, ['structuredClone', 'OffscreenCanvas', 'requestIdleCallback', 'CompressionStream', 'DecompressionStream']]]) {
      for (const name of names) delete of[name];
    }
    // Whether it read an answer counted on its way is not known: here it does not.
    WebAssembly.instantiateStreaming = () => Promise.reject(new TypeError('no such answer'));
  });
  const said = [], told = [], sockets = [];
  // While the network is gone no line is laid, and nothing is asked of the door.
  let gone = false;
  await page.route('**/api/**', route => gone ? route.abort() : route.continue());
  await page.routeWebSocket(/\/ws(\?|$)/, ws => {
    if (gone) { ws.close({ code: 1006 }).catch(() => ws.close()); return; }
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
  // What is typed in the log's box, a move where it begins with a slash.
  const says = async words => { await page.keyboard.type(words); await page.keyboard.press('Enter'); await wait(700); };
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
  // A chooser and a file are given for a tap alone, and what a browser takes for one is its own matter.
  const offers = (event, what) => Promise.all([page.waitForEvent(event, { timeout: 8000 }).catch(() => null), tap(what)]).then(([came]) => came);
  holds(await offers('filechooser', 'decks:upload'), 'a tap opens the chooser for a deck of theirs');
  const saved = await offers('download', 'decks:file:0');
  const text = saved ? require('fs').readFileSync(await saved.path(), 'utf8') : '';
  holds(/\.ydk$/.test(saved ? saved.suggestedFilename() : '') && text.includes('#main'), 'and one saves their deck as a file');
  await tap('guest:screen:0');
  await tap('lounge:go:0');
  await tap('lounge:sit:1');
  await shot('1-seated');
  await tap('lounge:waits:3');
  await tap('lounge:ready:0');
  await wait(4000);
  await shot('2-table');
  holds(said.some(([, text]) => text.includes('"windows":"always"')), 'and every move of the other player waits for them, as they chose');
  const before = said.length;
  // A tap throws the dice. walk-phones.sh asks the host whether it saw them.
  await tap('duel:dice:1');
  await wait(4000);
  await shot('3-thrown');
  holds(said.length > before, 'a tap throws the dice');
  // What the table says of its opening, as it was told last. The host gives the friend the first turn; a tie is thrown again.
  const inside = (of, key) => {
    if (!of || typeof of !== 'object') return undefined;
    if (key in of) return of[key];
    for (const one of Object.values(of)) { const found = inside(one, key); if (found !== undefined) return found; }
    return undefined;
  };
  const opening = () => { for (let i = told.length - 1; i >= 0; i--) { const found = inside(JSON.parse(told[i]), 'opening'); if (found) return found; } return {}; };
  for (let i = 0; i < 10 && opening().winner == null; i++) { await tap('duel:dice:1'); await wait(4000); }

  // The log's box over the keyboard, which leaves less than half of the window.
  await tap('guest:log');
  await shot('4-log');
  await page.evaluate(() => { window.raised = []; });
  await tap('duel:say');
  holds((await page.evaluate(() => window.raised)).includes(true), "a tap on the log's box asks for the keyboard");
  if (opening().winner === 1 && opening().first == null) await says('/go first');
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

  // A hand of moves: a card carried to the field by a finger, and the rest typed.
  const place = what => { const [, , x, y] = PLACES.find(([is, at]) => is === what && at === width); return [x, y]; };
  // As the host has it, told back: the turn, how many cards are in their hand, and how many monsters on their side.
  const table = () => {
    for (let i = told.length - 1; i >= 0; i--) {
      const view = inside(JSON.parse(told[i]), 'view');
      if (view) return { turn: view.turn, hand: view.seats[1].hand.length, field: (view.seats[1].monsters || []).filter(Boolean).length };
    }
    return {};
  };
  holds(opening().first === 1, 'the dice have fallen and they go first');
  const dealt = table();
  const [fx, fy] = place('the hand'), [tx, ty] = place('the field');
  await finger('pointerdown', 7, fx, fy);
  for (let i = 1; i <= 8; i++) { await finger('pointermove', 7, fx + (tx - fx) * i / 8, fy + (ty - fy) * i / 8); await wait(16); }
  await finger('pointerup', 7, tx, ty);
  await wait(900);
  await shot('8-played');
  holds(table().hand === dealt.hand - 1 && table().field === 1, 'a finger carries a card from the hand to the field');
  await tap('guest:log');
  await tap('duel:say');
  await says('/d');
  holds(table().hand === dealt.hand, 'a card is drawn by a word');
  await says('/end');
  holds(table().turn === dealt.turn + 1, 'and the turn is ended');
  await tap('guest:log');
  await shot('8-ended');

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

  // The network gone for half a minute, as in a lift: it tries by itself, and is back at its seat once there is one.
  gone = true;
  for (const [ws, door] of sockets.splice(0)) { await door.close(); await ws.close({ code: 1006 }).catch(() => ws.close()); }
  await wait(30000);
  await shot('9-gone');
  gone = false;
  const lit = Date.now(), heard = told.length;
  while (Date.now() - lit < 30000 && !told.slice(heard).some(text => text.includes('"update"'))) await wait(200);
  holds(told.slice(heard).some(text => text.includes('"update"')), `after half a minute without a network the table is back by itself: ${Date.now() - lit} ms`);
  await wait(900);
  await shot('9-back-again');

  // What Safari does after a week without a visit: everything the page kept is gone, and the door's own cookies are not.
  const youOf = text => { try { const w = JSON.parse(text); return w.t === 'welcome' ? w.you : null; } catch { return null; } };
  const were = told.map(youOf).filter(Boolean).pop(), found = [];
  await page.evaluate(() => localStorage.clear());
  const again = await context.newPage();
  again.on('websocket', ws => ws.on('framereceived', ({ payload }) => found.push(youOf(String(payload)))));
  await again.goto(url);
  for (let i = 0; i < 100 && !found.some(Boolean); i++) await wait(200);
  await again.waitForTimeout(1500);
  await again.screenshot({ path: `${shots}/${name}-9-forgotten.png` });
  holds(were && found.filter(Boolean)[0] === were, 'forgotten by their browser, they are who they were, with no name to type');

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
