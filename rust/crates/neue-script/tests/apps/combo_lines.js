// Combo lines — v1: the deck's saved combos, their odds of opening, and each line a step at a time.
function init() {
  return { deck: null, combo: 0, step: 0, combos: [] };
}

function load(s, deck) {
  var saved = ygo.combos(deck);
  var odds = saved.length ? ygo.tools.combos({ deck: deck }).combos : [];
  s.combos = saved.map(function (c, i) {
    return { name: c.name, steps: c.steps, first: odds[i] ? odds[i].first : null };
  });
  s.combo = 0;
  s.step = 0;
}

function cardsOf(steps) {
  var seen = [], m, re = /\[\[([^\]]+)\]\]/g;
  steps.forEach(function (step) { while ((m = re.exec(step)) !== null) if (seen.indexOf(m[1]) < 0) seen.push(m[1]); });
  return seen;
}

function view(s) {
  if (!s.deck) return ui.col([ui.deckPicker({ id: 'deck', label: 'Deck', value: s.deck }), ui.empty('Pick a deck to see its combos.')]);
  if (!s.combos.length) return ui.col([ui.deckPicker({ id: 'deck', label: 'Deck', value: s.deck }), ui.empty('This deck has no saved combos yet.')]);
  var c = s.combos[s.combo];
  var shown = c.steps.slice(0, s.step + 1);
  return ui.col({ gap: 3 }, [
    ui.deckPicker({ id: 'deck', label: 'Deck', value: s.deck }),
    ui.table({ id: 'pick', columns: ['Combo', 'Opens, first'], pickable: true,
      rows: s.combos.map(function (x) { return [x.name, x.first === null ? '—' : (x.first * 100).toFixed(1) + '%']; }) }),
    ui.section(c.name, [
      ui.cards({ cards: cardsOf(c.steps) }),
      ui.row([
        ui.button({ id: 'back', label: '‹', disabled: s.step === 0 }),
        ui.text('Step ' + (s.step + 1) + ' of ' + c.steps.length, { mono: true }),
        ui.button({ id: 'next', label: '›', kind: 'primary', disabled: s.step >= c.steps.length - 1 })
      ]),
      ui.board('line', shown.join('\n'))
    ])
  ]);
}

function on(s, e) {
  if (e.id === 'deck') { s.deck = e.value; load(s, e.value); }
  else if (e.id === 'pick') { s.combo = e.value; s.step = 0; }
  else if (e.id === 'next') { s.step = Math.min(s.step + 1, s.combos[s.combo].steps.length - 1); }
  else if (e.id === 'back') { s.step = Math.max(0, s.step - 1); }
  return s;
}
