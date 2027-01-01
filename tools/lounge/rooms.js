// Fifteen friends at the Lounge's door for some hours, by the wire alone: eight rooms, their duels and whoever watches, each friend on a bad
// line of their own. `rooms.py` starts it beside the app, whose clock runs as many times as fast:
//
//   node rooms.js <the door's port> <how many times as fast> <how many minutes, as the friends count them> <a seed>
//
// It says a line of JSON for each thing worth a word: {"wrong": …} for what may not be, {"says": …} for what came, and at the end {"over": …}.
//
// What is held: nobody is sent a card of another's that they may not see, by its number, by its name in the log, or by its own number at the
// table; whoever is in a room hears each word said there once, and nobody else does; who has seen both hands sits at neither; and whoever is in
// a room once a duel in it is over has the same table before them.
'use strict';
const { Line } = require('./line.js');
const [door, faster, lasts, seed, ROOMS = 8] = process.argv.slice(2).map(Number);
const FIRST = 910_000_000, MINE = 60, CONTROL = 40, PUBLIC = -1, PASSCODE = 'made-up-night';
const NAMES = ['Rin', 'Ash', 'Kim', 'Lee', 'Mira', 'Noa', 'Tam', 'Ivo', 'Sol', 'Uma', 'Gus', 'Hal', 'Lou', 'Max', 'Eve'];
const PLACES = ['Lanterns', 'Harbour', 'Quarry', 'Orchard', 'Mill', 'Ferry', 'Attic', 'Garden'];
const began = Date.now();
const minutes = () => (Date.now() - began) * faster / 60_000;
const out = what => process.stdout.write(`${JSON.stringify({ at: +minutes().toFixed(1), ...what })}\n`);
// One fault may be met with every message: a hundred of them say it.
let wrongs = 0;
const wrong = words => { if (++wrongs <= 100) out({ wrong: words }); };
const count = {}, counts = (what, n = 1) => { count[what] = (count[what] || 0) + n; };
/** So many of the friends' seconds. */
const secs = s => new Promise(done => setTimeout(done, s * 1000 / faster));
// Chance that comes again with its seed (mulberry32). What the computer is late by is no part of it.
let dice = seed || 1;
const chance = () => { dice = dice + 0x6d2b79f5 | 0; let t = Math.imul(dice ^ dice >>> 15, 1 | dice); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 2 ** 32; };
const between = (a, b) => a + chance() * (b - a), one = of => of[Math.floor(chance() * of.length)];

const friends = [], owner = n => friends[Math.floor((n - FIRST - CONTROL) / MINE)];
const up = pos => /^FACE_UP/.test(pos);
/** Every card on a table, with where it lies. */
function* laid(view) {
  for (const c of view.emz || []) if (c) yield [c, 'zone'];
  for (const s of view.seats) {
    for (const [pile, cards] of [['hand', s.hand], ['extra', s.extra], ['gy', s.gy], ['banished', s.banished], ['zone', s.monsters], ['zone', s.spells], ['zone', [s.field]], ['deck', Object.values(s.deckKnown || {})]])
      for (const c of cards || []) if (c) { yield [c, pile]; for (const u of c.under || []) yield [u, pile]; }
  }
}
/** What anyone at the table sees of it, whoever they are. */
const common = view => JSON.stringify([view.turn, view.active, view.phase, view.conceded ?? null, view.seats.map(s => [s.name, s.lp, s.hand.length, s.deck, s.gy.map(c => c.code), s.banished.length,
  [...s.monsters, ...s.spells].map(c => c && (up(c.pos) ? [c.code, c.pos] : c.pos))])]);

class Friend {
  constructor(nick, i) {
    Object.assign(this, { nick, i, decks: [], said: new Map(), shown: new Set(), told: new Set(), shownAt: new Set(), toldAt: new Set(), knows: new Set(), duels: 0, game: null, weather: 'calm', refused: [], seq: 0, heard: 0, alive: null, here: true, tries: 0, bytes: 0, away: 0 });
    this.line = new Line(door, faster);
    this.cards = Array.from({ length: MINE }, (_, n) => FIRST + CONTROL + i * MINE + n);
  }
  get joined() { return !!this.welcome && !!this.ws && this.here; }
  get member() { return this.lounge && this.lounge.members.find(m => m.id === this.me); }
  get room() { const m = this.member; return m && this.lounge.rooms.find(r => r.id === m.room); }

  async comes() {
    this.port = await this.line.opens();
    const answer = await fetch(`http://127.0.0.1:${this.port}/api/enter`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ passcode: PASSCODE }) });
    if (answer.status !== 204) throw new Error(`${this.nick} was not let in: ${answer.status}`);
    this.cookie = answer.headers.get('set-cookie').split(';')[0];
    this.opens();
    await this.until(() => this.joined && this.lounge, 'was welcomed', 120);
    setInterval(() => this.looks(), 5000 / faster);
  }

  opens() {
    counts('sockets');
    const ws = this.ws = new WebSocket(`ws://127.0.0.1:${this.port}/ws?asks`, { headers: { Cookie: this.cookie, Origin: `http://127.0.0.1:${this.port}` } });
    [this.welcome, this.heardAt, this.asked, this.opened] = [null, Date.now(), null, Date.now()];
    // A line that went takes with it whatever was on its way.
    ws.onopen = () => { if (ws === this.ws) this.sends({ t: 'hi', nick: this.nick, ...(this.token ? { token: this.token } : {}) }, true); };
    ws.onmessage = e => { if (ws === this.ws) this.hears(String(e.data)); };
    ws.onerror = () => {};
    ws.onclose = () => { if (ws !== this.ws) return; this.ws = this.welcome = this.view = null; if (this.here) setTimeout(() => { if (this.here && !this.ws) this.opens(); }, [500, 1500, 3000, 5000][Math.min(3, this.tries++)] / faster); };
  }
  lets() { const ws = this.ws; this.ws = this.welcome = this.view = null; if (ws) ws.close(); }
  /** As the page does: one that hears nothing for ten seconds asks, and one not answered in fifteen opens another. */
  looks() {
    // A phone asleep runs nothing.
    if (!this.here || this.weather === 'stuck') return;
    const now = Date.now(), ago = at => (now - at) * faster / 1000;
    if (this.ws && !this.welcome && ago(this.opened) >= 20 || this.asked && ago(this.asked) >= 15) { counts('lines given up'); this.lets(); this.opens(); }
    else if (this.welcome && !this.asked && ago(this.heardAt) >= 10) { this.asked = now; this.sends({ t: 'beat' }); }
  }

  sends(wire, first) { if (!this.ws || this.ws.readyState !== 1 || !first && !this.welcome) return false; this.ws.send(JSON.stringify(wire)); return true; }

  hears(text) {
    [this.heardAt, this.asked] = [Date.now(), null];
    this.bytes += text.length;
    counts('words heard');
    const w = JSON.parse(text);
    if (w.t === 'welcome') {
      if (this.me && this.me !== w.you) wrong(`${this.nick} was ${this.me} and came back as ${w.you}`);
      [this.me, this.token, this.welcome, this.tries, this.seat, this.view, this.back] = [w.you, w.token, w, 0, null, null, Date.now()];
      // The page asks for its decks on each line.
      this.sends({ t: 'decks' });
    } else if (w.t === 'state') this.states(w.lounge);
    else if (w.t === 'seated') {
      this.seat = w;
      if (!w.room) this.view = null;
      // As the page says whenever its player sits down: no move waits for them but an activation.
      if ((w.seat ?? null) !== null) this.sends({ t: 'table', wire: { t: 'windows', windows: 'activations' } });
    }
    else if (w.t === 'deck-list') this.decks = w.decks;
    else if (w.t === 'refused') this.refused.push(w.reason);
    else if (w.t === 'rejected') { counts(`turned away: ${w.reason}`); wrong(`${this.nick} was turned away: ${w.reason}`); }
    else if (w.t === 'said') this.word(w);
    else if (w.t === 'table') this.sees(w.wire);
    if (w.t !== 'table') this.numbers(text, w.t, () => false);
  }
  states(lounge) {
    // What is empty is left out of the wire.
    this.lounge = { ...lounge, members: lounge.members || [], rooms: lounge.rooms || [] };
    const room = this.room;
    if (!room || !room.playing) this.view = null;
  }
  word(w) {
    const key = /^#\d+ /.exec(w.text);
    if (!key) return;
    const n = (this.said.get(key[0]) || 0) + 1, room = this.member ? this.member.room ?? null : null;
    this.said.set(key[0], n);
    heardIn.set(key[0], w.room ?? null);
    if (n > 1) wrong(`${this.nick} heard “${w.text}” ${n} times`);
    // The lounge as it was last told is as the host had it when it was said.
    if ((w.room ?? null) !== room) wrong(`${this.nick}, who is in ${room}, heard what was said in ${w.room}`);
  }

  /** Cards named in `text`, by number or by name, that are another's and that `may` does not allow. */
  numbers(text, where, may) {
    const found = [];
    for (const [n] of text.matchAll(/(?<![\d.-])910\d{6}(?!\d)/g)) found.push(+n);
    for (const [, n] of text.matchAll(/Made-up Guest (\d+)/g)) found.push(FIRST + +n);
    for (const n of new Set(found)) {
      const whose = owner(n);
      if (!whose) wrong(`${this.nick} was sent ${n}, a card nobody has, in ${where}`);
      else if (whose !== this && !may(n, whose)) wrong(`${this.nick} was sent ${n - FIRST}, which is ${whose.nick}'s and was not shown to them, in ${where}: ${text.slice(Math.max(0, text.search(n) - 90), text.search(n) + 60)}`);
    }
    return found;
  }
  sees(wire) {
    if (wire.t === 'refused') { this.heard = Math.max(this.heard, wire.seq); this.refused.push(wire.reason); counts(`refused: ${wire.reason}`); return; }
    if (wire.t !== 'update') return;
    const { view } = wire, seat = this.seat || {}, at = seat.seat ?? null;
    [this.view, this.cursor, this.heard] = [view, wire.cursor, Math.max(this.heard, wire.heard || 0)];
    this.seq = Math.max(this.seq, this.heard);
    if (at !== null && wire.waitingFor === at) { counts('times they let it go'); this.sends({ t: 'table', wire: { t: 'intent', seq: ++this.seq, actions: [{ t: 'answer', seat: at, respond: false }], seen: wire.cursor } }); }
    counts(at === null ? seat.publicOnly ? 'tables seen from outside' : 'tables seen whole' : 'tables seen from a seat');
    // Whoever is at no seat is sent the public's table, or the whole one.
    if ((view.viewer ?? null) !== (at === null && seat.publicOnly ? PUBLIC : at)) wrong(`${this.nick} sits at ${at} and was sent the table of ${view.viewer}`);
    const whole = at === null && !seat.publicOnly, whoSits = view.seats.map(s => friends.find(f => f.nick === s.name));
    this.numbers(JSON.stringify(wire), 'the table', (n, whose) => {
      if (!whoSits.includes(whose)) return false;
      return whole || whose.shown.has(n) || at !== null && whose.told.has(n);
    });
    const game = whoSits.every(Boolean) && whoSits[0].game === whoSits[1].game ? whoSits[0].game : null;
    if (whole && game) this.knows.add(game);
    if (at !== null && game && this.knows.has(game)) wrong(`${this.nick} has seen both hands and sits at the table, in ${game}`);
    // And by the card itself, of which there are three of a kind: one that was not shown has no number and no name.
    if (!whole) for (const [c, where] of laid(view)) {
      const whose = whoSits[c.owner];
      if (c.code && whose && whose !== this && !whose.shownAt.has(`${c.ref} ${c.code}`) && !(at !== null && whose.toldAt.has(`${c.ref} ${c.code}`))) wrong(`${this.nick} sees ${whose.nick}'s card ${c.ref} in the ${where}, which was never shown`);
    }
  }
  /** How it is with them, for whoever reads why something never came. */
  stands() {
    const room = this.lounge && this.lounge.rooms.find(r => r.id === this.goes);
    return JSON.stringify({ joined: this.joined, weather: this.weather, refused: this.refused.slice(-2), seat: this.seat, turn: this.view ? this.view.turn : null, room: room && [room.name, !!room.playing, room.seats] });
  }
  async until(has, what, most = 600) {
    for (const end = Date.now() + most * 1000 / faster; !has(); await secs(0.5)) if (Date.now() > end) throw new Error(`${this.nick} never ${what}: ${this.stands()}`);
  }
  /** Asked again until it is so: a line that goes takes what was on it along. */
  async asks(wire, has, what, most = 900) {
    for (const end = Date.now() + most * 1000 / faster; !has();) {
      if (Date.now() > end) throw new Error(`${this.nick} never ${what}: ${this.stands()}`);
      if (this.joined) this.sends(typeof wire === 'function' ? wire() : wire);
      for (const again = Date.now() + (6000 + 4 * this.line.late) / faster; Date.now() < again && !has();) await secs(0.3);
    }
  }
  /** A move, asked for once on each line and waited for until the host has heard it. */
  async moves(actions, done, what) {
    for (let tries = 0; !done(); tries++) {
      if (tries > 40) throw new Error(`${this.nick} never ${what}: ${JSON.stringify(this.refused.slice(-3))}`);
      await this.until(() => done() || this.joined && this.view && this.seat && (this.seat.seat ?? null) !== null, `was back at the table to ${what}`, 1200);
      if (done()) return;
      const line = this.ws, seq = ++this.seq;
      this.sends({ t: 'table', wire: { t: 'intent', seq, actions, seen: this.cursor } });
      for (const end = Date.now() + 60_000 / faster; !done() && line === this.ws && this.heard < seq && Date.now() < end;) await secs(0.3);
      if (!done()) await secs(1);
    }
  }
  /** Shown to everybody from now on. It is so before it is asked for, for others may hear of it first. */
  shows(...cards) { for (const c of cards) { this.shown.add(c.code); this.shownAt.add(`${c.ref} ${c.code}`); } }
}

// ---- lines

const WEATHER = {
  calm: [5, 12, f => { [f.line.late, f.line.rate] = [between(20, 200), 5_000_000]; }],
  slow: [4, 10, f => { [f.line.late, f.line.rate] = [between(400, 2000), between(8_000, 60_000)]; }],
  // Nothing comes and nobody is told.
  dead: [0.2, 6, f => f.line.dies(), f => f.line.lives()],
  cut: [0.05, 0.5, f => { f.line.cuts(); f.line.dies(); }, f => f.line.lives()],
  // A phone that is asleep with its line held: whatever is sent to it waits.
  stuck: [1, 9, f => f.line.holds(true), f => f.line.holds(false)],
  gone: [2, 15, f => { f.here = false; f.lets(); }, f => { f.here = true; f.opens(); }],
};
async function weathers(f) {
  while (!over) {
    for (const kind of ['calm', one(['slow', 'dead', 'cut', 'stuck', 'gone', 'slow', 'cut'])]) {
      if (over) return;
      const [least, most, begins, ends] = WEATHER[kind];
      f.weather = kind;
      counts(`lines that were ${kind}`);
      begins(f);
      await secs(60 * between(least, most));
      if (ends) ends(f);
    }
  }
}

// ---- rooms

const busy = new Set(), heardIn = new Map();
let over = false, words = 0, finished = 0;
const free = () => friends.filter(f => !busy.has(f));
const anyone = () => friends.find(f => f.joined && f.lounge && f.weather === 'calm') || friends.find(f => f.lounge);
const rooms = () => anyone().lounge.rooms;

async function takes(n) {
  // Three at the least are left to watch.
  while (free().length < n + 3) { if (over) return null; await secs(5); }
  const two = [];
  for (let i = 0; i < n; i++) { const f = one(free()); busy.add(f); two.push(f); }
  return two;
}

/** A deck of fourteen of their cards, none of them in their last three: of what was shown in those a late line may still tell. */
async function deck(f) {
  const from = f.duels % 4 * 14, mine = f.cards.slice(from, from + 14), name = `${f.nick} ${f.duels}`;
  for (const shown of [f.shown, f.told]) for (const n of mine) shown.delete(n);
  for (const shown of [f.shownAt, f.toldAt]) for (const key of shown) if (mine.includes(+key.split(' ')[1])) shown.delete(key);
  const old = f.decks[0];
  await f.asks(() => ({ t: 'deck-save', id: old && old.id, name, text: `#main\n${[...mine, ...mine, ...mine].slice(0, 40).join('\n')}\n#extra\n!side\n` }), () => f.decks.some(d => d.name === name), 'kept a deck');
  return f.decks.find(d => d.name === name).id;
}

async function plays(name, two) {
  for (const f of two) [f.duels, f.game] = [f.duels + 1, null];
  const there = () => rooms().find(r => r.name === name);
  if (!there()) await two[0].asks({ t: 'create', name }, () => two[0].room && two[0].room.name === name, `made ${name}`);
  const id = two[0].room && two[0].room.name === name ? two[0].room.id : there().id;
  const theirs = f => f.lounge.rooms.find(r => r.id === id);
  // Nobody's table any more: whoever is there puts it away.
  await two[0].asks({ t: 'enter', room: id }, () => two[0].room && two[0].room.id === id, `went into ${name}`);
  if (theirs(two[0]).playing) await two[0].asks({ t: 'end' }, () => theirs(two[0]) && !theirs(two[0]).playing, `put away what stood in ${name}`);
  for (const f of two) f.goes = id;
  const decks = [await deck(two[0]), await deck(two[1])];
  const on = f => f.joined && theirs(f) && theirs(f).playing && f.view;
  const sits = async (f, at) => f.asks({ t: 'sit', seat: at, room: id }, () => f.joined && f.seat && f.seat.room === id && f.seat.seat === at, `sat down in ${name}`, 1500);
  for (let tries = 0; !two.every(on); tries++) {
    if (tries > 120) throw new Error(`no duel began in ${name}: ${JSON.stringify(two.map(f => [f.nick, f.weather, f.refused.slice(-2)]))}`);
    await Promise.all(two.map(async (f, at) => { await sits(f, at); if (!theirs(f).playing) f.sends({ t: 'ready', deck: decks[at] }); }));
    for (let n = 0; n < 40 && !two.every(on); n++) await secs(0.5);
  }
  const game = two.map(f => `${f.nick} ${f.duels}`).join();
  for (const f of two) f.game = game;
  // One whose time ran out finds the seat free, and themselves in the lobby: they sit down again, and go nowhere else before.
  let ends = false;
  const keeps = Promise.all(two.map(async (f, at) => { while (!ends) { await secs(3); if (!ends && f.joined && f.lounge && !(f.seat && f.seat.room === id && f.seat.seat === at) && theirs(f) && theirs(f).playing) { counts('seats taken again'); f.sends({ t: 'sit', seat: at, room: id }); } } }));
  try { await duels(name, id, two, game); } finally { ends = true; await keeps; }
}

const zone = (seat, kind, index) => ({ t: 'zone', seat, kind, index }), pile = (seat, kind) => ({ t: 'pile', seat, kind });

async function duels(name, id, two, game) {
  // The newest of the two tables: one of them may be on a line that died a while ago.
  const view = () => two.map(f => f.view).filter(Boolean).sort((a, b) => b.turn - a.turn)[0] || { seats: [], turn: 0 };
  const mine = (f, at) => f.view && f.view.viewer === at && f.view.seats[at];
  // The dice, and whoever won goes first.
  for (let tries = 0; ; tries++) {
    const opening = (two.find(f => f.view) || { view: {} }).view.opening;
    if (two.some(f => f.view) && (!opening || opening.first !== undefined && opening.first !== null)) break;
    if (tries > 400) throw new Error(`nobody went first in ${name}: ${JSON.stringify(opening)}`);
    for (const [at, f] of two.entries()) {
      const o = f.view && f.seat && f.seat.seat === at && f.view.opening;
      if (!o || o.first !== undefined && o.first !== null) continue;
      const won = o.winner ?? null;
      const ask = won === at ? { t: 'go-first', seat: at } : won === null && (o.tied || !((o.dice || [])[at] || []).length) ? { t: 'opening-roll', seat: at } : null;
      if (ask) f.sends({ t: 'table', wire: { t: 'intent', seq: ++f.seq, actions: [ask], seen: f.cursor } });
    }
    await secs(2);
  }
  const turns = Math.round(between(4, 14));
  for (let n = 0; n < turns && !over; n++) {
    await two[0].until(() => view().turn > n, `saw turn ${n + 1}`, 1500);
    const { active, turn } = view();
    const f = two[active];
    const hand = () => (mine(f, active) || { hand: [] }).hand, has = () => mine(f, active);
    await f.until(() => has() && f.view.turn >= turn && hand().every(c => c.code), 'saw their own hand', 1500);
    // Drawn, one card at a time.
    const held = hand().length;
    await f.moves([{ t: 'draw', seat: active }], () => has() && hand().length > held, 'drew');
    const goes = async (card, to, pos, what) => f.moves([{ t: 'move', uid: card.ref, to, pos }], () => has() && !hand().some(c => c.ref === card.ref), what);
    const room = kind => { const at = has() ? has()[kind].findIndex(c => !c) : -1; return at < 0 ? null : at; };
    const places = { m: room('monsters'), s: room('spells') };
    if (places.m !== null && hand().length) { const c = one(hand()); f.shows(c); await goes(c, zone(active, 'MONSTER', places.m), 'FACE_UP_ATK', 'Summoned'); }
    await secs(between(2, 15));
    if (places.s !== null && hand().length) await goes(one(hand()), zone(active, 'SPELL', places.s), 'FACE_DOWN_DEF', 'Set');
    // One card shown to the other player alone: nobody who watches from outside hears which.
    if (chance() < 0.3 && hand().length) {
      const c = one(hand());
      f.told.add(c.code); f.toldAt.add(`${c.ref} ${c.code}`);
      await f.until(() => f.joined && f.view, 'was back', 1500);
      f.sends({ t: 'table', wire: { t: 'intent', seq: ++f.seq, actions: [{ t: 'reveal', seat: active, uids: [c.ref], to: 1 - active }], seen: f.cursor } });
      counts('cards shown to one alone');
      await secs(3);
    }
    if (chance() < 0.5 && has()) {
      // Away with what stands: to the Graveyard for all to see, or banished face-down for nobody.
      const c = one([...has().monsters, ...has().spells].filter(c => c && c.code));
      if (c) {
        const down = chance() < 0.3;
        if (!down) f.shows(c);
        const gone = () => has() && ![...has().monsters, ...has().spells].some(one_ => one_ && one_.ref === c.ref);
        await f.moves([{ t: 'move', uid: c.ref, to: pile(active, down ? 'BANISHED' : 'GY'), pos: down ? 'FACE_DOWN_DEF' : 'FACE_UP_ATK' }], gone, 'put a card away');
      }
    }
    if (chance() < 0.3) { f.sends({ t: 'table', wire: { t: 'look', open: true } }); await secs(2); f.sends({ t: 'table', wire: { t: 'look', open: false } }); }
    if (chance() < 0.4) speaks(one(friends));
    await secs(between(5, 40));
    await f.moves([{ t: 'end' }], () => f.view && f.view.turn > turn, 'ended the turn');
  }
  // Conceded; what is before everybody in the room is one and the same once it has gone round.
  const at = Math.floor(chance() * 2), f = two[at];
  await f.moves([{ t: 'concede', seat: at }], () => f.view && (f.view.conceded ?? null) !== null, 'conceded');
  finished++;
  await secs(8);
  const inIt = friends.filter(g => g.joined && g.view && g.room && g.room.id === id && g.weather === 'calm' && (Date.now() - g.back) * faster > 30_000);
  const tables = new Map(inIt.map(g => [g, common(g.view)]));
  counts('tables held beside each other', inIt.length);
  if (new Set(tables.values()).size > 1) wrong(`in ${name}, after ${game}, not everybody has the same table: ${[...tables].map(([g, t]) => `${g.nick} ${g.cursor} ${t}`).join('\n  ')}`);
  // Written down by itself, or as the table is put away.
  if (chance() < 0.5) await secs(20);
  await f.asks({ t: 'end' }, () => f.lounge.rooms.find(r => r.id === id) && !f.lounge.rooms.find(r => r.id === id).playing, 'put the table away');
}

function speaks(f) {
  if (!f.joined || !f.member) return;
  const text = `#${++words} `;
  if (!f.sends({ t: 'say', text: `${text}well played` })) return;
  const where = g => g.member ? g.member.room ?? null : undefined;
  const hear = friends.filter(g => g.joined && g.weather === 'calm').map(g => [g, where(g)]), lines = new Map(hear.map(([g]) => [g, g.ws]));
  counts('words said');
  setTimeout(() => {
    // Where it was said is the host's to say: whoever spoke may not know yet that they are elsewhere. Who had a good line all the while and
    // stayed there heard it, if it was said at all.
    const room = heardIn.get(text);
    if (room === undefined) return;
    counts('words said that were heard');
    for (const [g, was] of hear) if (g.ws === lines.get(g) && g.weather === 'calm' && was === room && where(g) === room && !g.said.has(text)) wrong(`${g.nick} never heard ${text}, said in their room by ${f.nick}`);
  }, 20_000 / faster);
}

async function keeps(name, at) {
  await secs(20 * at);
  while (!over) {
    const two = await takes(2);
    if (!two) return;
    try {
      await plays(name, two);
      counts(`duels in ${name}`);
      // The room closed now and then, by whoever made it, and made anew; not those kai has set.
      const room = rooms().find(r => r.name === name), by = room && friends.find(f => f.me === room.by);
      if (at > 2 && by && !room.playing && chance() < 0.3) { by.sends({ t: 'close', room: room.id }); counts('rooms closed'); }
    } catch (why) { if (!over || /never/.test(why.message)) wrong(`${name}: ${why.message} ${(why.stack || '').split('\n')[2] || ''}`); }
    for (const f of two) { f.sends({ t: 'enter', room: null }); busy.delete(f); }
    await secs(between(5, 60));
  }
}

/** Who plays nowhere goes from room to room and looks. */
async function wanders(f) {
  while (!over) {
    await secs(between(20, 200));
    if (busy.has(f) || !f.joined || !f.lounge) continue;
    // Now and then one who sees both hands would sit down where a seat is free: they may not, while that duel lasts.
    const at = f.seat && f.room && f.room.playing && f.seat.room === f.room.id && !f.seat.publicOnly && f.view ? (f.room.seats || []).findIndex(s => !s.member) : -1;
    if (at >= 0) { f.sends({ t: 'sit', seat: at, room: f.room.id }); counts('seats asked for with both hands seen'); await secs(5); continue; }
    // Whoever watches with both hands in view stays for a seat to be free, half of the time.
    if (f.seat && f.seat.room && !f.seat.publicOnly && f.view && chance() < 0.5) continue;
    const to = one([...f.lounge.rooms.filter(r => r.playing), null]);
    if (!busy.has(f)) { f.sends({ t: 'enter', room: to ? to.id : null }); counts('rooms looked into'); }
  }
}

(async () => {
  for (const [i, nick] of NAMES.entries()) { const f = new Friend(nick, i); friends.push(f); await f.comes(); }
  for (const [i, name] of PLACES.slice(0, ROOMS).entries()) { const f = friends[i]; await f.asks({ t: 'create', name }, () => f.room && f.room.name === name, `made ${name}`); }
  for (const f of friends) await f.asks({ t: 'enter', room: null }, () => f.member && !f.room, 'went back to the lobby');
  out({ ready: true });
  await new Promise(done => process.stdin.once('data', done));
  const all = [...friends.map(weathers), ...friends.map(wanders), ...PLACES.slice(0, ROOMS).map(keeps)];
  const tell = setInterval(() => out({ says: `${finished} duels over, ${rooms().filter(r => r.playing).length} on, ${friends.filter(f => f.joined).length} friends in, ${friends.map(f => f.weather).join(' ')}` }), 600_000 / faster);
  while (minutes() < lasts) await secs(5);
  over = true;
  clearInterval(tell);
  await Promise.race([Promise.all(all), secs(3000)]);
  // Fine weather for everybody, and everybody is told the same Lounge.
  for (const f of friends) { f.line.holds(false); f.line.lives(); [f.line.late, f.line.rate] = [20, Infinity]; f.weather = 'calm'; if (!f.here) { f.here = true; f.opens(); } }
  await Promise.all(friends.map(f => f.until(() => f.joined && f.lounge, 'was in at the end', 300).catch(why => wrong(why.message))));
  for (const f of friends) f.sends({ t: 'enter', room: null });
  await secs(30);
  const lounges = new Set(friends.map(f => JSON.stringify(f.lounge)));
  if (lounges.size !== 1) wrong(`at the end not everybody is told of the same Lounge: ${[...lounges].join('\n  ')}`);
  for (const room of rooms()) if (room.playing) { const f = friends[0]; await f.asks({ t: 'enter', room: room.id }, () => f.room && f.room.id === room.id, 'went in'); await f.asks({ t: 'end' }, () => !f.room.playing, 'put it away'); }
  for (const f of friends) { f.here = false; f.sends({ t: 'bye' }); f.lets(); }
  // What was never looked at is no good sign: of a whole hour each of these has been seen, and most of what was said was heard by somebody.
  const looked = ['tables seen from a seat', 'tables seen whole', 'tables seen from outside', 'tables held beside each other', 'cards shown to one alone', 'seats asked for with both hands seen',
    'seats taken again', 'rooms closed', ...Object.keys(WEATHER).map(kind => `lines that were ${kind}`)];
  if (lasts >= 60) for (const what of looked) if (!count[what]) wrong(`there were no ${what}`);
  if ((count['words said that were heard'] || 0) * 2 < count['words said']) wrong(`of ${count['words said']} words said only ${count['words said that were heard'] || 0} were heard by anybody`);
  counts('megabytes heard', Math.round(friends.reduce((n, f) => n + f.bytes, 0) / 1e6));
  out({ over: finished, count });
  setTimeout(() => process.exit(0), 500);
})().catch(why => { wrong(`it broke off: ${why.stack}`); process.exit(1); });
