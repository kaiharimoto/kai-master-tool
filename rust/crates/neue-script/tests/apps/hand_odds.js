// Hand odds — v1. ES5 and the prelude; ui.* builds the widgets.
function init() {
  return { deck: null, card: null, copies: 3, size: 40, hand: 5, atLeast: 1 };
}

function view(s) {
  var odds = s.card ? ygo.atLeast(s.size, s.copies, s.hand, s.atLeast) : null;
  return ui.col({ gap: 4 }, [
    ui.deckPicker({ id: 'deck', label: 'Deck', value: s.deck }),
    ui.row({ gap: 4 }, [
      ui.cardPicker({ id: 'card', label: 'Card', value: s.card, weight: 2 }),
      ui.stepper({ id: 'copies', label: 'Copies', value: s.copies, min: 1, max: 3 })
    ]),
    ui.row({ gap: 4 }, [
      ui.stepper({ id: 'hand', label: 'Hand', value: s.hand, min: 5, max: 6, hint: '5 going first, 6 second' }),
      ui.stepper({ id: 'atLeast', label: 'At least', value: s.atLeast, min: 1, max: s.copies })
    ]),
    odds === null ? ui.empty({ text: 'Pick a card to see its odds.' })
                  : ui.row({ gap: 4 }, [
                      ui.stat({ value: (odds * 100).toFixed(1) + '%', label: 'to see ' + s.atLeast + '+ in ' + s.hand, weight: 2 }),
                      ui.card(String(s.card), { label: 'The card counted', weight: 1 })
                    ]),
    ui.board('chart', { type: 'bar', title: 'By hand size', labels: ['5', '6', '7'],
      series: [{ name: 'odds', values: [5, 6, 7].map(function (n) { return s.card ? 100 * ygo.atLeast(s.size, s.copies, n, s.atLeast) : 0; }) }] })
  ]);
}

function on(s, e) {
  if (e.id === 'deck') {
    var d = ygo.deck(e.value);
    s.deck = e.value;
    s.size = d ? d.main.length : 40;
  } else if (e.id === 'card') {
    s.card = e.value;
    var copies = s.deck ? ygo.deck(s.deck).ids.main.filter(function (c) { return c === e.value; }).length : 0;
    s.copies = Math.min(3, copies || s.copies);
  } else {
    s[e.id] = e.value;
  }
  if (s.atLeast > s.copies) s.atLeast = s.copies;
  return s;
}
