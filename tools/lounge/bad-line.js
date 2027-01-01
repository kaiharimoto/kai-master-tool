// A friend at the Rust app's Lounge over a line that does what lines do (tools/lounge/bad-line.sh): it is slow, or it dies without a
// word to either end, as a phone's does that goes from the Wi-Fi to its own, and comes back as another one.
//
//   node bad-line.js <the door's port> <shots dir> <the host's deck, by spaces> [<what to walk>]...
//
// The browser speaks to a line of this file's own, which speaks to the door. `playwright`'s own ways cut a socket and say so; nothing here
// does. Each walk is a visit of its own, by a friend of its own. The clicks are where the page draws things at 1280 by 800.
'use strict';
const net = require('net'), http = require('http'), fs = require('fs');
const { Line } = require('./line.js');
const engine = process.env.ENGINE || 'chromium', browsers = require('playwright');
const [door, shots, deck, ...only] = process.argv.slice(2);
const wait = ms => new Promise(done => setTimeout(done, ms));
const holds = (is, what) => { console.log(`${is ? 'ok' : 'FAILED'}: ${what}`); if (!is) process.exitCode = 1; return is; };
const code = ids => {
  const all = Buffer.alloc(ids.length * 4);
  ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
  return `ydke://${all.toString('base64')}!!!`;
};

/** A page of another version, out of its `folder`: only what it asks the door for comes from the door, by the line at `port`. */
const serves = (folder, port) => {
  const kinds = { html: 'text/html; charset=utf-8', js: 'text/javascript', mjs: 'text/javascript', wasm: 'application/wasm' };
  const server = http.createServer((asked, answer) => {
    const { pathname } = new URL(asked.url, 'http://page'), file = `${folder}${pathname === '/' ? '/index.html' : pathname}`;
    if (!pathname.includes('..') && fs.existsSync(file)) {
      answer.writeHead(200, { 'Content-Type': kinds[file.split('.').pop()] || 'application/octet-stream' });
      return fs.createReadStream(file).pipe(answer);
    }
    const on = http.request({ port, host: '127.0.0.1', method: asked.method, path: asked.url, headers: asked.headers }, from => { answer.writeHead(from.statusCode, from.headers); from.pipe(answer); });
    on.on('error', () => answer.destroy());
    return asked.pipe(on);
  });
  server.on('upgrade', (asked, friend, first) => {
    const on = net.connect(port, '127.0.0.1');
    on.write(`GET ${asked.url} HTTP/1.1\r\n${asked.rawHeaders.map((word, i) => word + (i % 2 ? '\r\n' : ': ')).join('')}\r\n`);
    on.write(first);
    for (const [from, to] of [[friend, on], [on, friend]]) { from.on('error', () => {}); from.on('close', () => to.destroy()); from.pipe(to); }
  });
  server.unref();
  return new Promise(done => server.listen(0, '127.0.0.1', () => done(server.address().port)));
};

/** A friend in a browser of their own, over a line of their own. */
class Friend {
  static async comes(browser, nick, older) {
    const one = new Friend();
    one.nick = nick;
    one.line = new Line(door);
    const port = await one.line.opens();
    one.url = `http://127.0.0.1:${older ? await serves(older, port) : port}/`;
    one.context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'en-US' });
    one.page = await one.context.newPage();
    [one.told, one.said, one.wrong] = [[], [], []];
    one.page.on('pageerror', e => one.wrong.push(e.message));
    // When the door last answered to a passcode, and when the cards were had or given up: the field for the name stands after that.
    one.page.on('response', r => { if (r.url().endsWith('/api/enter')) one.entered = Date.now(); });
    for (const ended of ['requestfinished', 'requestfailed']) one.page.on(ended, r => { if (r.url().endsWith('/cards.json')) one.cards = Date.now(); });
    one.page.on('websocket', ws => {
      ws.on('framereceived', f => one.told.push([Date.now(), String(f.payload)]));
      ws.on('framesent', f => one.said.push([Date.now(), String(f.payload)]));
    });
    return one;
  }
  async opens() {
    this.known = false;
    this.page.on('response', r => { this.known = this.known || r.url().endsWith('/api/me'); });
    await this.page.goto(this.url);
    await this.page.waitForFunction(() => { const loading = document.getElementById('loading'); return !loading || loading.hidden || getComputedStyle(loading).display === 'none'; }, null, { timeout: 180000 });
    // The field for the passcode, or what comes in its place, stands once the door has said who this is.
    if (!this.known) await this.page.waitForResponse(r => r.url().endsWith('/api/me'), { timeout: 60000 });
    await wait(800 + 4 * this.line.late);
  }
  async types(words) { await this.page.keyboard.type(words); await this.page.keyboard.press('Enter'); }
  /** Where the name is asked for; null where it is not within a minute and a half. */
  async isAsked() {
    for (const until = Date.now() + 90000; !this.cards; await wait(50)) if (Date.now() > until) return null;
    await wait(800);
    return this.cards;
  }
  async clicks(x, y, ms = 800) { await this.page.mouse.click(x, y); await wait(ms + 3 * this.line.late); }
  shot(name) { return this.page.screenshot({ path: `${shots}/${name}.png` }); }
  /** The first message with `words` since `at`, waited for; how long it took, or null. */
  async hears(words, at, most) {
    for (const until = Date.now() + most; Date.now() < until; await wait(50)) {
      const one = this.told.find(([when, text]) => when >= at && text.includes(words));
      if (one) return one[0] - at;
    }
    return null;
  }
  async comesIn() {
    await this.opens();
    await this.types('made-up-night');
    await this.isAsked();
    await this.types(this.nick);
    return this.hears('"welcome"', 0, 20000);
  }
  /** With a deck of their own at the room's other seat, ready: the duel is dealt. */
  async sits() {
    await this.clicks(1240, 24);
    await this.clicks(88, 204);
    await this.page.keyboard.type(code(deck.split(' ').map(Number)), { delay: this.slow ? 40 : 0 });
    if (this.slow) await wait(2000);
    await this.clicks(473, 204);
    await this.clicks(1178, 24);
    await this.clicks(1222, 162);
    await this.clicks(1238, 298);
    await this.clicks(1235, 380, 3000);
  }
  async leaves() { await this.context.close(); this.line.server.close(); }
}

const walks = {
  /** Ten thousand bytes a tenth of a second, and a second each way: everything comes, only late. */
  async slow(browser) {
    const rin = await Friend.comes(browser, 'Sol');
    [rin.line.late, rin.line.rate] = [1000, 100_000];
    const at = Date.now(), came = await rin.comesIn();
    holds(came !== null, `slow: they are in, after ${Math.round((Date.now() - at) / 1000)} s`);
    await rin.shot('slow');
    await rin.leaves();
    // Over one that takes six seconds to answer the passcode is given once all the same: a wrong one counts at the door.
    const pat = await Friend.comes(browser, 'Pat');
    await pat.opens();
    pat.line.late = 3000;
    const given = Date.now();
    await pat.types('made-up-night');
    await pat.isAsked();
    holds(pat.entered - given > 6000 && pat.line.since(given, '/api/enter') === 1, `slow: a passcode answered after ${pat.entered - given} ms was given ${pat.line.since(given, '/api/enter')} times`);
    await pat.leaves();
  },
  /** Dead for half a minute in the middle of a duel, then another line. */
  async lost(browser) {
    const rin = await Friend.comes(browser, 'Rin');
    await rin.comesIn();
    await rin.sits();
    holds(await rin.hears('"seat":1', 0, 5000) !== null, 'lost: they sit at the table');
    rin.line.dies();
    await wait(45000);
    await rin.shot('lost-1-away');
    const at = Date.now();
    rin.line.lives();
    const back = await rin.hears('"welcome"', at, 180000);
    holds(back !== null && back <= 20000, `lost: a line that is back is found after ${back} ms`);
    // And back on a line whose every answer takes five seconds: one socket is enough.
    await wait(3000);
    rin.line.dies();
    await wait(30000);
    rin.line.late = 2500;
    const again = Date.now();
    rin.line.lives();
    const late = await rin.hears('"welcome"', again, 120000);
    await wait(20000);
    const sockets = rin.line.since(again, '/ws');
    holds(late !== null && sockets <= 1, `lost: over a very slow line they are back after ${late} ms, by ${sockets} sockets`);
    await rin.shot('lost-2-back');
    await rin.leaves();
  },
  /** The page's own bytes stop half way, and the line is another one a while later. */
  async loads(browser) {
    const ida = await Friend.comes(browser, 'Ida');
    ida.line.rate = 1_000_000;
    const opens = ida.page.goto(ida.url).then(() => ida.page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 120000 })).catch(e => e);
    await ida.page.waitForFunction(() => /[2-9]\d %/.test(document.getElementById('loading').textContent), null, { timeout: 60000 });
    ida.line.dies();
    await wait(40000);
    const says = await ida.page.evaluate(() => document.getElementById('loading').textContent);
    const box = await ida.page.evaluate(() => { const { width, height } = document.getElementById('page').getBoundingClientRect(); return width * height; });
    holds(box === 0, `loads: nothing but those words is seen before there is a page: a canvas of ${box}`);
    ida.line.lives();
    const at = Date.now(), failed = await opens;
    holds(!(failed instanceof Error), `loads: "${says}", and it is open ${Date.now() - at} ms after the line is back`);
    await ida.leaves();
  },
  /** What is no line's fault is not said to be: a browser that cannot read the page as it comes, and a door that has none to give. */
  async faults(browser) {
    for (const [nick, what] of [['Gus', 'a browser that cannot read it as it comes'], ['Hal', 'a door that has none']]) {
      const gus = await Friend.comes(browser, nick), says = [];
      await gus.page.exposeFunction('says', words => says.push(words));
      await gus.page.addInitScript(() => addEventListener('DOMContentLoaded', () => new MutationObserver(() => window.says(document.getElementById('loading').textContent))
        .observe(document.getElementById('loading'), { childList: true, characterData: true, subtree: true })));
      if (nick === 'Gus') await gus.page.addInitScript(() => { WebAssembly.instantiateStreaming = () => Promise.reject(new TypeError('no such answer')); });
      let asked = 0;
      await gus.page.route('**/guest.wasm', route => { asked++; return nick === 'Hal' ? route.fulfill({ status: 503 }) : route.continue(); });
      const at = Date.now();
      await gus.page.goto(gus.url);
      if (nick === 'Gus') await gus.page.waitForFunction(() => window.opened, null, { timeout: 60000 });
      else await gus.page.waitForFunction(() => window.stopped, null, { timeout: 60000 });
      await wait(200);
      holds(asked === 2 && !says.some(words => /was lost/.test(words)), `faults: ${what}: asked for ${asked} times in ${Date.now() - at} ms, and last said "${says.pop()}"`);
      await gus.leaves();
    }
  },
  /** Two tabs of one browser: the older one still tries as the line comes back, and leaves the Lounge to the newer. */
  async tabs(browser) {
    const uma = await Friend.comes(browser, 'Uma');
    await uma.comesIn();
    // The older one's line alone goes, as a tab put away finds it.
    const older = uma.page, page = uma.page = await uma.context.newPage(), told = [];
    page.on('websocket', ws => ws.on('framereceived', f => told.push(String(f.payload))));
    await older.evaluate(() => { const real = WebSocket; window.WebSocket = class extends real { constructor(to) { super(to.replace('/ws', '/nowhere')); } }; });
    for (const pair of uma.line.pairs) pair.friend.destroy();
    await wait(2000);
    await uma.opens();
    await wait(3000);
    // Its own line is back too.
    await older.evaluate(() => { window.WebSocket = Object.getPrototypeOf(window.WebSocket); });
    const at = Date.now();
    await wait(25000);
    holds(told.some(text => text.includes('"welcome"')), 'tabs: the newer one is in');
    holds(!told.some(text => text.includes('elsewhere')) && uma.line.since(at, '/ws') === 0, 'tabs: and the older one leaves it so');
    await older.screenshot({ path: `${shots}/tabs-older.png` });
    await uma.leaves();
  },
  /** A friend whose tab is of an older version: they come in, play, lose the line and are back. `OLDER` names that page's folder. */
  async older(browser) {
    if (!process.env.OLDER) return;
    const eve = await Friend.comes(browser, 'Eve', process.env.OLDER);
    // Kotlin's page is drawn too slowly here for keys that come all at once.
    eve.slow = true;
    holds(await eve.comesIn() !== null, 'older: they are in');
    await eve.sits();
    await eve.shot('older-1-table');
    holds(await eve.hears('"seat":1', 0, 5000) !== null, 'older: they sit at the table');
    let at = Date.now();
    await eve.page.keyboard.press('Shift+R');
    holds(await eve.hears('"table"', at, 8000) !== null, 'older: their dice are thrown');
    await wait(4000);
    at = Date.now();
    for (const pair of eve.line.pairs) pair.friend.destroy();
    holds(await eve.hears('"seat":1', at, 20000) !== null, 'older: they are back at their seat by themselves');
    await wait(2000);
    await eve.shot('older-2-back');
    holds(eve.wrong.length === 0, `older: the page is whole ${eve.wrong.join('; ')}`);
    await eve.leaves();
  },
  /** The line dies in each of the steps on the way in, and is another one half a minute later. */
  async dies(browser) {
    // As it asks who they are, before anything can be typed. On the connections that died with the line nothing is answered any more.
    const ned = await Friend.comes(browser, 'Ned');
    await ned.page.route('**/api/me', async r => { if (!ned.line.dead && !ned.died) { ned.died = true; ned.line.dies(); } await r.continue(); });
    await ned.page.goto(ned.url);
    await wait(5000);
    const lives = Date.now(), says = ned.page.waitForResponse(r => r.url().endsWith('/api/me'), { timeout: 90000 }).then(() => Date.now() - lives, () => null);
    ned.line.lives();
    const known = await says;
    await wait(800);
    await ned.shot('dies-as-who-they-are-is-asked');
    holds(known !== null && known <= 22000, `dies as who they are is asked: they are asked for the passcode ${known} ms after the line is back`);
    await ned.leaves();
    // A wrong one, given on a connection that died, comes to the door once: it is one try, and the right one is let in after it.
    const pam = await Friend.comes(browser, 'Pam'), reached = at => pam.line.asked.filter(([path, when, lost]) => path === '/api/enter' && when >= at && !lost).length;
    await pam.opens();
    await pam.page.evaluate(() => Promise.all(Array.from({ length: 5 }, () => fetch('/api/me'))));
    pam.line.dies();
    await wait(1000);
    pam.line.lives();
    const tried = Date.now();
    await pam.types('made-up-dawn');
    for (const until = tried + 30000; !pam.entered && Date.now() < until;) await wait(50);
    await wait(500);
    await pam.shot('dies-wrong');
    holds(pam.entered && reached(tried) === 1, `dies with a wrong passcode given: answered after ${pam.entered - tried} ms, and come to the door ${reached(tried)} times`);
    await pam.types('made-up-night');
    holds(await pam.isAsked() !== null, 'dies with a wrong passcode given: and the right one is let in after it');
    await pam.leaves();
    for (const [step, nick] of [['before the passcode is given', 'Kim'], ['as the cards are asked for', 'Lou'], ['as they join', 'Max']]) {
      const kim = await Friend.comes(browser, nick);
      await kim.opens();
      if (step.startsWith('before')) {
        // A browser keeps the connections it loaded the page by, and asks on them: every one of them dies with the line.
        await kim.page.evaluate(() => Promise.all(Array.from({ length: 5 }, () => fetch('/api/me'))));
        kim.line.dies();
      }
      if (step.startsWith('as the cards')) await kim.page.route('**/api/enter', async r => { const answer = await r.fetch(); kim.line.dies(); await r.fulfill({ response: answer }); });
      await kim.types('made-up-night');
      if (step === 'as they join') { await kim.isAsked(); kim.line.dies(); await kim.types(nick); }
      await wait(30000);
      kim.line.lives();
      const at = Date.now();
      // The passcode stays in its field, and is given again by its button; everything after it the page does by itself.
      if (step.startsWith('before')) {
        await kim.types('');
        await kim.isAsked();
        holds(kim.entered >= at, `dies ${step}: the passcode is answered ${kim.entered - at} ms after the line is back`);
        await kim.types(nick);
      }
      if (step.startsWith('as the cards')) { await kim.isAsked(); await kim.types(nick); }
      const came = await kim.hears('"welcome"', at, 30000);
      await kim.shot(`dies-${step.replace(/ /g, '-')}`);
      holds(came !== null, `dies ${step}: they are in ${came} ms after the line is back`);
      await kim.leaves();
    }
  },
};

(async () => {
  const browser = await browsers[engine].launch();
  fs.mkdirSync(shots, { recursive: true });
  for (const name of only.length ? only : Object.keys(walks)) await walks[name](browser);
  await browser.close();
})();
