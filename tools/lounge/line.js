// A line that does what lines do: it is late, it is slow, and it dies without a word to either end. For bad-line.js and rooms.js.
'use strict';
const net = require('net');

/** A line to the `door`: `late` ms each way, `rate` bytes a second, and what it carries lost for good once it `dies`. Where the hours go
 * `faster`, so does all of it. */
class Line {
  constructor(door, faster = 1) {
    [this.door, this.faster] = [Number(door), faster];
    [this.late, this.rate, this.dead, this.pairs, this.asked] = [0, Infinity, false, new Set(), []];
    this.server = net.createServer(friend => this.takes(friend));
  }
  opens() { return new Promise(done => this.server.listen(0, '127.0.0.1', () => done(this.server.address().port))); }
  takes(friend) {
    // What is opened while it is dead reaches nobody, and is told nothing.
    const pair = { friend, host: null, lost: this.dead };
    this.pairs.add(pair);
    friend.on('error', () => {});
    friend.on('data', bytes => { const line = /^(?:GET|POST) (\S+)/.exec(bytes.toString('latin1', 0, 300)); if (line) this.asked.push([line[1], Date.now(), pair.lost]); });
    friend.on('close', () => this.pairs.delete(pair));
    if (pair.lost) return friend.resume();
    pair.host = net.connect(this.door, '127.0.0.1');
    pair.host.on('error', () => {});
    this.carries(pair, friend, pair.host);
    this.carries(pair, pair.host, friend);
  }
  carries(pair, from, to) {
    let free = 0;
    from.on('data', bytes => {
      if (pair.lost) return;
      const starts = Math.max(free, Date.now());
      free = starts + 1000 * bytes.length / this.rate / this.faster;
      // It holds no more than half a second's worth, as a line does.
      if (free - Date.now() > 500 / this.faster) { from.pause(); setTimeout(() => { if (!pair.held) from.resume(); }, free - Date.now() - 400 / this.faster); }
      setTimeout(() => { if (!pair.lost && !to.destroyed) to.write(bytes); }, free - Date.now() + this.late / this.faster);
    });
    // Its end comes behind what it carries.
    from.on('close', () => setTimeout(() => { if (!pair.lost) to.end(); }, Math.max(0, free - Date.now()) + this.late / this.faster + 1));
  }
  dies() { this.dead = true; for (const pair of this.pairs) pair.lost = true; }
  /** Another line: what was open on the old one is never heard of again. */
  lives() { this.dead = false; }
  /** Both ends are told that it is over. */
  cuts() { for (const pair of this.pairs) { pair.friend.destroy(); if (pair.host) pair.host.destroy(); } }
  /** Held by a friend who reads nothing of it: what the door sends waits at the door, once the line is full. */
  holds(still) { for (const pair of this.pairs) if (pair.host) { pair.held = still; if (still) pair.host.pause(); else { pair.host.resume(); pair.friend.resume(); } } }
  /** How often this was asked since `at`. */
  since(at, what) { return this.asked.filter(([path, when]) => when >= at && path.startsWith(what)).length; }
}

module.exports = { Line };
