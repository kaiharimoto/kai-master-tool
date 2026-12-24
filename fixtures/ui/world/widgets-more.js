// The rest of `widgets.js`'s widgets: lists of values, what will not draw, and a table of more than one page.
function init() {
  return { heard: [] };
}

function view(s) {
  var rows = [];
  for (var i = 0; i < 53; i++) rows.push(['Row ' + (i + 1), String(i * 7), i % 2 ? 'odd' : 'even, with more to say than its column has room for on one line']);
  return ui.col({ gap: 3 }, [
    ui.divider(),
    ui.kv([['Starters', '12'], ['A name that goes on for longer than half of the window it is in, so that it takes two lines and is cut', '40'], ['Bricks', '3']]),
    ui.grid({ columns: 3, gap: 1 }, [ui.text('One'), ui.text('Two'), ui.text('Three'), ui.text('Four')]),
    ui.progress({ value: 0.426, label: 'Hands dealt' }),
    ui.note('A hint, in quiet.'),
    ui.empty('Nothing here yet.'),
    ui.card({ card: 'No card of the pool', label: 'Not known' }),
    ui.space(5),
    { type: 'hologram' },
    ui.stepper({ label: 'No name of its own' }),
    ui.table({ id: 'rows', columns: ['Name', 'Count', 'Words'], rows: rows, pickable: true })
  ]);
}

function on(s, e) {
  s.heard.push(e.id);
  if (e.id === 'nope-not-a-widget') throw new Error('it broke here');
  return s;
}
