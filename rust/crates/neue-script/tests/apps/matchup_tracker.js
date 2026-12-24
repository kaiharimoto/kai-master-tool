// Matchup tracker — v1: a game is three presses; every rate says how sure it is.
function init() {
  return { result: 'won', order: 'first', opp: 'Reed', opponents: ['Reed', 'Marsh', 'Kiln'], games: [],
           covers: { 'Reed': 'Reed Otter', 'Marsh': 'Marsh Tuner', 'Kiln': 'Kiln Warden' } };
}

function rows(s) {
  return s.opponents.map(function (o) {
    var gs = s.games.filter(function (g) { return g.opp === o; });
    var won = gs.filter(function (g) { return g.won; }).length;
    var ci = gs.length ? ygo.stats.wilson(won, gs.length) : [0, 1];
    return { opp: o, n: gs.length, won: won, rate: gs.length ? won / gs.length : 0, low: ci[0], high: ci[1] };
  });
}

function view(s) {
  var r = rows(s);
  return ui.col({ gap: 3 }, [
    ui.row([
      ui.segmented({ id: 'result', label: 'Result', value: s.result, options: ['won', 'lost'] }),
      ui.segmented({ id: 'order', label: 'Went', value: s.order, options: ['first', 'second'] }),
      ui.select({ id: 'opp', label: 'Against', value: s.opp, options: s.opponents })
    ]),
    ui.button({ id: 'log', label: 'Log the game', kind: 'primary' }),
    s.games.length === 0 ? ui.empty('No games yet: log one above.') : ui.table({ columns: ['Against', 'Games', 'Won', 'Rate', '95 % range', 'Their card'], cards: ['Their card'],
      rows: r.map(function (x) { return [x.opp, x.n, x.won, (x.rate * 100).toFixed(0) + '%', (x.low * 100).toFixed(0) + '–' + (x.high * 100).toFixed(0) + '%', (s.covers || {})[x.opp] || '']; }) }),
    ui.board('chart', { type: 'bar', title: 'Game win by opponent', labels: s.opponents,
      series: [{ name: 'win %', values: r.map(function (x) { return Math.round(x.rate * 100); }) }] })
  ]);
}

function on(s, e) {
  if (e.id === 'log') s.games.push({ opp: s.opp, won: s.result === 'won', first: s.order === 'first' });
  else s[e.id] = e.value;
  return s;
}
