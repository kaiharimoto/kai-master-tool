# How an instrument is built

An instrument is a study you can trust without re-checking it: one question, answered the same way every time, with its working shown. Build yours like the app's.

1. **State the question** in one line, in the player's words: "How often do I open a starter and a hand trap, going first?" Print it first. A study that cannot say its question answers nothing.
2. **Exact before simulated.** Card odds are hypergeometric: count them (ygo.hypergeo, ygo.atLeast, ygo.handOdds, or the openings instrument for any condition). Simulate only what has no closed form — a line that depends on what you drew, a game — and then say so.
3. **Seed everything.** Every random number comes from ygo.rng(seed); print the seed and the number of trials. The same arguments give the same answer, so a number can be shown again.
4. **Report n and an interval.** A rate without its sample size is a guess: k of n, with ygo.rate or ygo.stats.wilson. Ten games say far less than their percentage. Shrink few games toward 50 % before comparing them.
5. **Check against an independent method.** Simulate what you computed exactly and say whether it falls inside its own interval; compute one case by hand. Test the edges: an empty group, a card in two groups, a 60-card deck, a name with & or quotes.
6. **One board per finding, each with a note** on how it was made (exact or n trials, seed). A headline number is a stat; detail is a table; a comparison is a chart.
7. **Errors that teach.** When an argument is wrong, say what is wrong and show a call that works: "no group “Startrs” — groups are Starters, Hand traps; write Starters>=1".
8. **Lines that narrate.** The terminal reads as the study: the question, the method, the finding, the warnings.

## The shape (JavaScript)
```js
// lib/brick_rate.js — what share of hands hold no starter and two or more bricks?
function brickRate(args) {
  var deck = ygo.deck(args.deck), seed = args.seed || 1, n = args.trials || 50000;
  var starters = deck.groups[args.starters || 'Starters'] || [], bricks = deck.groups[args.bricks || 'Bricks'] || [];
  if (!starters.length) throw new Error('no group “' + (args.starters || 'Starters') + '” — give starters: the group’s name');
  var lines = ['brick rate: ' + deck.name + ', ' + n + ' hands, seed ' + seed];
  var hits = ygo.simulate(n, seed, function (r) {
    var h = ygo.hand(deck.main, r, 5), s = 0, b = 0;
    h.forEach(function (c) { if (starters.indexOf(c) >= 0) s++; if (bricks.indexOf(c) >= 0) b++; });
    return s === 0 && b >= 2;
  });
  var rate = ygo.rate(hits);
  lines.push('  ' + (rate.p * 100).toFixed(1) + '% (' + (rate.low * 100).toFixed(1) + '–' + (rate.high * 100).toFixed(1) + '%)');
  ygo.show.stat({value: (rate.p * 100).toFixed(1) + '%', label: 'Hands with no starter and two bricks', detail: n + ' hands, seed ' + seed},
    {id: 'brick-rate', note: 'Simulated: ' + n + ' seeded hands; Wilson 95% interval.'});
  lines.forEach(function (l) { print(l); });
  return {lines: lines, answer: rate};
}
```
Keep your instruments in the world's `lib/` folder, one per file, and load one with `ygo.use('lib/brick_rate.js')`. A function taking an args object and returning {lines, answer}, pinning its boards, is an instrument: the next study builds on it.
