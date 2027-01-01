// Friends at the Lounge for an evening, each a real page in a real browser, told what to do a line at a time by `evening.py`:
//
//   node friends.js <url> <how many times as fast the hours go> <the cards' first number>
//
// Each line is a JSON array: what to do, who does it, and the rest. Each is answered by one line. A page's own clock runs as fast as
// the host's, so its waits are its own ones and only shorter.
//
// A phone's line is a phone's: 400 ms each way, and one message in ten a second late or more, with what follows it held up behind it, as
// TCP does with a packet that was lost; all of it as many times shorter as the hours are.
//
// Of every page is kept what it was sent, what pictures it asked for, and what lies in its memory: which cards have come into it
// since it had the whole pool and no duel. Cards are known by their numbers, which no page of another's may hold until they are shown.
'use strict';
const playwright = require('playwright');
const readline = require('readline');
const [url, faster, first] = [process.argv[2], +process.argv[3], +process.argv[4]];
// In the page: it draws itself now. Kotlin's takes its first word away, ours hides it.
const drawn = () => { const word = document.getElementById('loading'); return !word || word.hidden; };
const wait = ms => new Promise(done => setTimeout(done, ms));
const PASSCODE = 'made-up-night', MANY = 1000;
const began = Date.now();
const browsers = {}, friends = {};

// In the page, before its own script: the hours go faster, and a phone put to sleep runs nothing.
const hurries = faster => {
  const real = performance.now.bind(performance), day = Date.now(), at = real(), wait = window.setTimeout.bind(window);
  const now = () => at + (real() - at) * faster;
  performance.now = now;
  const Own = Date;
  window.Date = class extends Own { constructor(...of) { if (of.length) super(...of); else super(day + (now() - at)); } static now() { return day + (now() - at); } };
  const slept = [];
  window.asleep = false;
  const runs = does => () => { if (window.asleep) slept.push(does); else does(); };
  window.setTimeout = (does, ms) => wait(runs(does), (ms || 0) / faster);
  window.setInterval = (does, ms) => { const again = () => wait(() => { if (!window.asleep) does(); again(); }, Math.max(4, ms / faster)); again(); return 0; };
  const frames = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = does => frames(t => (window.asleep ? slept.push(() => does(t)) : does(t)));
  window.wakes = () => { window.asleep = false; for (const does of slept.splice(0)) does(); document.dispatchEvent(new Event('visibilitychange')); };
};

// Where each made-up card's number stands in the page's memory, as the machine keeps a number and as a message writes one, and at how
// many places it did not stand at rest. Counted alone it would not do: what the pool left lying as it was read goes with time, and a
// card that came once more would be lost among it. `rests` are the cards whose places now are those at rest, all of them for null;
// `lays` are numbers written once into the memory for as long as this look takes, as a hand that leaked would lie there.
const looks = ([first, many, rests, lays]) => {
  if (!(window.Module && window.Module.HEAPU8)) return null;
  const room = 4 * (lays.length + 1), laid = lays.length ? window.Module._room(room) : 0, heap = window.Module.HEAPU8;
  const words = new Int32Array(heap.buffer, 0, heap.length >> 2), at = Array.from({ length: many }, () => []);
  if (laid) words.set(lays, (laid + 3) >> 2);
  for (let k = 0; k < words.length; k++) { const i = words[k] - first; if (i >= 0 && i < many) at[i].push(4 * k); }
  const head = String(first).slice(0, -String(many - 1).length), [a, b, c] = [...head].map(d => d.charCodeAt(0));
  const long = String(first).length;
  for (let k = 0; k < heap.length - long; k++) {
    if (heap[k] !== a || heap[k + 1] !== b || heap[k + 2] !== c) continue;
    let n = 0, d = 0;
    for (; d < long; d++) { const digit = heap[k + d] - 48; if (digit < 0 || digit > 9) break; n = n * 10 + digit; }
    if (d === long && n >= first && n < first + many) at[n - first].push(k);
  }
  if (laid) heap.fill(0, laid, laid + room);
  const rest = window.atRest = window.atRest || at.map(() => new Set());
  const found = at.map((places, i) => places.filter(k => !rest[i].has(k)).length);
  for (const i of rests === null ? at.keys() : rests.map(n => n - first)) rest[i] = new Set(at[i]);
  return { found, long: heap.length, script: performance.memory ? performance.memory.usedJSHeapSize : 0 };
};

// Where one number stands in it, and what stands beside it: as a number, or in words.
const stands = n => {
  const heap = window.Module.HEAPU8, found = [], text = [...String(n)].map(d => d.charCodeAt(0));
  const words = new Int32Array(heap.buffer, 0, heap.length >> 2);
  for (let i = words.indexOf(n); i >= 0; i = words.indexOf(n, i + 1)) found.push(`${i * 4}: ${[...words.slice(Math.max(0, i - 6), i + 7)].join(' ')}`);
  for (let i = heap.indexOf(text[0]); i >= 0; i = heap.indexOf(text[0], i + 1)) {
    if (text.every((d, k) => heap[i + k] === d)) found.push(`${i}: ${String.fromCharCode(...heap.slice(Math.max(0, i - 40), i + 50)).replace(/[^ -~]/g, '.')}`);
  }
  return found;
};

// What a guest is told where the evening is kept in bounds: no friend at an ordinary one may hear any of it.
const BOUNDS = /many new guests|keeps no more guests|lounge is full|table's own|not kept|has gone on for|takes no more|not dealt|too many|busy|try again later/i;

const numbers = (of, into) => { for (const [n] of of.matchAll(/\d{9}/g)) if (+n >= first && +n < first + MANY) into.add(+n); };

// Whether something is being typed into: Compose lays a field of the browser's over its own, in a tree of its own.
const writes = () => {
  const has = root => [...root.querySelectorAll('*')].some(e => e.matches('input, textarea') || (e.shadowRoot && has(e.shadowRoot)));
  return has(document);
};

class Friend {
  constructor(called) { Object.assign(this, { called, told: new Set(), asked: new Set(), shown: new Set(), sockets: [], reached: true, away: false, says: {}, wrong: [], refused: [], words: 0, met: [], lines: [], log: [], texts: [], knocks: 0 }); }

  notes(what) { this.log.push(`${((Date.now() - began) / 1000).toFixed(1)}s ${what}`); }

  async comes(engine, device, nick, as) {
    this.slow = !!device;
    const browser = browsers[engine] = browsers[engine] || await playwright[engine].launch();
    const { defaultBrowserType, ...phone } = device ? playwright.devices[device] : { viewport: { width: 1280, height: 800 } };
    if (engine === 'firefox') delete phone.isMobile;
    // Another tab of somebody's: the same browser, and what it keeps.
    this.context = as ? friends[as].context : await browser.newContext({ ...phone, locale: 'en-US' });
    this.nick = nick;
    await this.opens();
    if (as) return this.settles();
    await this.page.keyboard.type(PASSCODE);
    await this.page.keyboard.press('Enter');
    // The cards come next, and are read; what is in the memory after that and before a duel is what every page has of a card.
    await this.until(() => this.page.evaluate(drawn), 'was let in');
    await wait(1500);
    await this.names(nick);
    await this.settles();
  }

  // Kotlin's page is drawn before the field that is typed into stands.
  async awaits(most = 20000) {
    for (const end = Date.now() + most; this.kotlin && Date.now() < end && !(await this.page.evaluate(writes)); ) await wait(50);
  }

  async names(nick) {
    await this.awaits();
    await this.page.keyboard.type(nick);
    await this.page.keyboard.press('Enter');
  }

  // Told who they are, or why not.
  async settles() {
    await this.until(() => this.says.welcome || this.refused.length || this.away, 'was answered');
    if (this.says.welcome) await this.reads();
  }

  // The pool is read, and what is in the memory now is what every page has of a card. Of those this page was told of before, all
  // that it has may be more than that.
  async reads() {
    await wait(500);
    const known = new Set(this.told), every = Array.from({ length: MANY }, (_, i) => first + i);
    this.based = !!(await this.looks(every.filter(n => !known.has(n))));
  }

  async opens() {
    const page = this.page = await this.context.newPage();
    page.on('pageerror', e => this.wrong.push(e.message));
    page.on('console', m => { if (m.type() === 'error' && !/40[13]|"interactive-widget" not recognized|Failed to load|WebSocket|NetworkError|Could not connect|can.t establish/i.test(m.text())) this.wrong.push(m.text().slice(0, 300)); });
    // A picture the door has not got yet is asked for again later, and it says so: that is no bound.
    page.on('response', r => { if (r.status() === 503 && /\/art\//.test(r.url()) && r.headers()['retry-after']) return; if ([413, 429, 503].includes(r.status())) this.met.push(`${r.status()} at ${new URL(r.url()).pathname}`); });
    page.on('request', r => { const m = r.url().match(/\/art\/\w\/(\d+)\.jpg/); if (m) this.asked.add(+m[1]); });
    await page.addInitScript(hurries, faster);
    await page.routeWebSocket(/\/ws(\?|$)/, ws => this.reaches(ws));
    await page.goto(url);
    await page.waitForFunction(drawn, null, { timeout: 90000 });
    this.kotlin = await page.evaluate(() => !window.Module);
    await this.awaits();
    await wait(500);
  }

  reaches(ws) {
    if (!this.reached) { ws.close({ code: 1006 }).catch(() => ws.close()); return; }
    const door = ws.connectToServer(), socket = { ws, door, open: true };
    this.sockets.push(socket);
    this.notes('opens');
    const [up, down] = [this.line(), this.line()];
    ws.onMessage(text => up(() => { if (socket.open) door.send(text); }));
    door.onMessage(text => down(() => { this.hears(String(text), socket); if (socket.open && !this.asleep) ws.send(text); }));
    door.onClose(async (code, reason) => {
      this.notes(`the door closed: ${code} ${reason} (${socket.open})`);
      if (code === 1008) this.knocks++;
      if (!socket.open) return;
      socket.open = false;
      this.sockets = this.sockets.filter(s => s !== socket);
      // A phone that sleeps is told of nothing.
      if (this.asleep) this.owed = ws; else await ws.close({ code: code === 1008 ? 1008 : 1000, reason }).catch(() => {});
    });
    ws.onClose(async (code, reason) => {
      this.notes(`the page closed: ${code} ${reason} (${socket.open})`);
      socket.open = false;
      this.sockets = this.sockets.filter(s => s !== socket);
      await door.close().catch(() => {});
    });
  }

  // One way of a line: what is put on it comes out in its order, each as late as that line makes it.
  line() {
    if (!this.slow) return does => does();
    const waits = [];
    let last = 0;
    return does => {
      let late = 400;
      for (let again = 1000; Math.random() < 0.1; again *= 2) late += again;
      last = Math.max(last, Date.now() + late / faster);
      waits.push(does);
      setTimeout(() => waits.shift()(), last - Date.now());
    };
  }

  hears(text, socket) {
    this.words++;
    this.texts.push(text);
    if (this.texts.length > 1500) this.texts.shift();
    const w = JSON.parse(text);
    // The list they saved for Ai, said back to them as it is kept: that alone they know, and nothing of what Ai draws from it.
    if (!(w.t === 'deck' && w.name === "Ai's")) numbers(text, this.told);
    const words = [w.reason, w.wire && w.wire.reason, w.from === 'table' && w.text].filter(said => said && BOUNDS.test(said));
    this.met.push(...words);
    if (w.t === 'said') this.lines.push([w.nick, w.text]);
    if (w.t === 'refused') { this.refused.push(w.reason); return; }
    if (w.t === 'rejected' || w.t === 'welcome') this.notes(`${w.t} ${w.reason || w.you}`);
    if (w.t === 'welcome') socket.joined = true;
    if (w.t === 'rejected') this.away = w.reason;
    if (w.t === 'welcome') { this.away = false; this.refused = []; }
    if (w.t === 'table') {
      if (w.wire.t === 'update') this.sees(w.wire.view);
      if (w.wire.t === 'refused') this.refused.push(w.wire.reason);
      return;
    }
    this.says[w.t] = w;
    if (w.t === 'state') {
      // A table put away is no table: the next duel's is another.
      const l = w.lounge, me = (l.members || []).find(m => m.id === (this.says.welcome || {}).you);
      const room = me && (l.rooms || []).find(r => r.id === me.room);
      if (!room || !room.playing) this.view = null;
    }
  }

  // A player's own view says which of their cards anyone may see now.
  sees(view) {
    this.view = view;
    const up = c => { if (!c) return; if (c.code && /^FACE_?UP/i.test(c.pos)) numbers(String(c.code), this.shown); (c.under || []).forEach(under => c.code && numbers(String(under.code), this.shown)); };
    (view.emz || []).forEach(up);
    for (const s of view.seats) {
      [...(s.monsters || []), ...(s.spells || []), s.field].forEach(up);
      (s.gy || []).forEach(c => numbers(String(c.code), this.shown));
      (s.banished || []).forEach(up);
    }
  }

  async until(has, what, most = 60000) {
    for (const end = Date.now() + most; !(await has());) {
      if (Date.now() > end) throw new Error(`${this.called} never ${what}: ${JSON.stringify([this.refused.slice(-3), this.away])}`);
      await wait(25);
    }
  }

  // Asked on the page's own connection, as its lobby asks.
  asks(wire) {
    const socket = this.sockets.at(-1);
    if (!socket) return false;
    socket.door.send(JSON.stringify(wire));
    return true;
  }

  // Said at the table as they would type it, into the page itself.
  async plays(line) {
    await this.shuts();
    await this.page.keyboard.press('/');
    // Kotlin's box takes a moment to open, longer on a busy computer, and what is typed before that is the table's keys: the page
    // has a field of the browser's own once it stands.
    await this.awaits(5000);
    await wait(this.kotlin ? 200 : 60);
    await this.page.keyboard.type(line);
    await this.page.keyboard.press('Enter');
    await wait(this.kotlin ? 300 : 60);
    if (!this.kotlin) await this.page.keyboard.press('Escape');
  }

  // The first thing an empty box offers, taken: after an attack that is what it comes to. A phone has no arrows, and says `line`.
  async takes(line) {
    if (this.slow) return this.plays(line);
    await this.page.keyboard.press('/');
    await wait(60);
    await this.page.keyboard.press('ArrowDown');
    await this.page.keyboard.press('Enter');
    await wait(60);
    await this.page.keyboard.press('Escape');
  }

  // Kotlin's box stands open, its words in it, where a line fell as they were said: closed as anybody would who sees it.
  async shuts() {
    for (let n = 0; this.kotlin && n < 2; n++) { await this.page.keyboard.press('Escape'); await wait(100); }
  }

  async throws() {
    await this.shuts();
    await this.page.keyboard.press('Shift+R');
  }

  async cuts() {
    this.reached = false;
    for (const s of this.sockets.splice(0)) {
      s.open = false;
      await s.door.close().catch(() => {});
      await s.ws.close({ code: 1006 }).catch(() => s.ws.close().catch(() => {}));
    }
  }

  // Awake and with its network, whatever it was in the middle of.
  async steadies() {
    this.reached = true;
    if (this.asleep) await this.wakes();
  }

  backs() { this.reached = true; }

  async sleeps() {
    this.asleep = true;
    await this.page.evaluate(() => { window.asleep = true; });
  }

  // The system lets go of a sleeping phone's connection; the door hears it, the page does not.
  async loses() {
    for (const s of this.sockets.splice(0)) { s.open = false; this.owed = s.ws; await s.door.close().catch(() => {}); }
  }

  async wakes() {
    this.asleep = false;
    const owed = this.owed;
    this.owed = null;
    await this.page.evaluate(() => window.wakes());
    if (owed) await owed.close({ code: 1006 }).catch(() => owed.close().catch(() => {}));
  }

  async leaves() {
    await this.page.close();
    this.sockets = [];
    this.gone = true;
  }

  async returns() {
    this.gone = false;
    this.starts();
    await this.opens();
    await this.lets();
  }

  // Forgets what an earlier page was told, so that what is asked next is of this one.
  starts() { this.says = {}; this.refused = []; this.away = false; this.view = null; }

  // The page loaded anew, as whoever is told that they are out of the Lounge would.
  async again() {
    this.starts();
    this.sockets = [];
    this.asleep = false;
    await this.page.close();
    await this.returns();
  }

  // In by what the browser keeps, or by the passcode where the app no longer knows it.
  async lets() {
    for (const end = Date.now() + 4000; Date.now() < end && !this.says.welcome;) await wait(50);
    if (!this.says.welcome) {
      await this.page.keyboard.type(PASSCODE);
      await this.page.keyboard.press('Enter');
    }
    // Kotlin's page then asks for the name too, with the last one in its field.
    for (let tries = 0; this.kotlin && tries < 5 && !this.says.welcome; tries++) {
      for (const end = Date.now() + 6000; Date.now() < end && !this.says.welcome;) await wait(50);
      if (!this.says.welcome) await this.page.keyboard.press('Enter');
    }
    await this.until(() => this.says.welcome, 'was let in again');
    await this.reads();
  }

  // The passcode given in the page that asks for it, which was never left.
  async gives() {
    await this.page.keyboard.type(PASSCODE);
    await this.page.keyboard.press('Enter');
  }

  async renames(nick) {
    for (let i = 0; i < 20; i++) await this.page.keyboard.press('Backspace');
    this.refused = [];
    await this.names(nick);
    await this.settles();
  }

  away_() { return !!this.gone; }

  // Cards of the other side that this view names and that nobody showed: whose they are does not matter here.
  peeks() {
    const v = this.view, seat = (this.says.seated || {}).seat;
    if (!v) return [];
    const found = [];
    v.seats.forEach((s, i) => {
      if (i === seat) return;
      const named = (s.hand || []).filter(c => c.code).length, set = [...(s.monsters || []), ...(s.spells || [])].filter(c => c && c.code && /DOWN/.test(c.pos)).length;
      if (named) found.push(`${named} cards of seat ${i}'s hand by name`);
      if (set) found.push(`${set} face-down cards of seat ${i}'s by name`);
    });
    return found;
  }

  async looks(rests, lays = []) { return this.page.evaluate(looks, [first, MANY, rests, lays]); }

  // Before a deal: where the page has the cards that are nobody's yet.
  async rests(undealt) { if (this.based) await this.looks(undealt); }

  // What came into its memory since: the cards by at how many places more.
  async holds(lays) {
    const now = await this.looks([], lays);
    if (!now) return null;
    const more = {};
    if (this.based) now.found.forEach((n, i) => { if (n) more[first + i] = n; });
    return { long: now.long, script: now.script, more };
  }

  async stands(n) { return this.page.evaluate(stands, n); }

  // What it was sent with that number in it, of late: which message, and the words about it.
  sent(n) {
    const found = [`told: ${this.told.has(n)}, shown by them: ${this.shown.has(n)}, ${this.texts.length} messages kept`];
    this.texts.forEach((text, i) => { const at = text.indexOf(String(n)); if (at >= 0) found.push(`${i - this.texts.length}: ${text.slice(0, 60)} … ${text.slice(Math.max(0, at - 200), at + 120)}`); });
    return [...found.slice(0, 3), ...found.slice(-2)];
  }

  tells() {
    const { welcome, state, seated, siding, talk } = this.says, v = this.view;
    const table = !v ? null : { turn: v.turn, active: v.active, phase: v.phase, seen: v.seats.map(s => (s.hand || []).map(c => c.code).filter(Boolean)), hands: v.seats.map(s => (s.hand || []).length), lp: v.seats.map(s => s.lp),
      monsters: v.seats.map(s => (s.monsters || []).map(c => !!c && /^FACE_?UP/i.test(c.pos))), gys: v.seats.map(s => (s.gy || []).length), attacks: (v.attacks || []).length, opening: v.opening || null, conceded: v.conceded ?? null };
    return { log: this.log, asleep: !!this.asleep, knocks: this.knocks, me: welcome ? welcome.you : null, seated: seated || null, table, lounge: state ? state.lounge : null, refused: this.refused.splice(0), away: this.away, wrong: this.wrong.splice(0), met: this.met.splice(0), lines: this.lines.slice(-40), nick: (((state || {}).lounge || {}).members || []).filter(m => welcome && m.id === welcome.you).map(m => m.nick)[0], open: this.sockets.length, joined: !this.asleep && this.sockets.some(s => s.joined),
      told: [...this.told], asked: [...this.asked], shown: [...this.shown], siding: siding || null, talk: talk || null, peeks: this.peeks(), decks: (this.says['deck-list'] || {}).decks || [] };
  }
}

const does = async ([what, who, ...rest]) => {
  if (what === 'comes') { friends[who] = new Friend(who); return friends[who].comes(...rest); }
  if (what === 'ends') { for (const b of Object.values(browsers)) await b.close(); return null; }
  const friend = friends[who];
  if (what === 'shot') return friend.page.screenshot({ path: rest[0] }).then(() => null);
  return friend[what](...rest);
};

readline.createInterface({ input: process.stdin }).on('line', async line => {
  const [id, ...ask] = JSON.parse(line);
  let out;
  try { out = { id, came: (await does(ask)) ?? null }; } catch (e) { out = { id, why: String(e.message).split('\n')[0] }; }
  process.stdout.write(`${JSON.stringify(out)}\n`);
  if (ask[0] === 'ends') process.exit(0);
}).on('close', () => process.exit(0));
