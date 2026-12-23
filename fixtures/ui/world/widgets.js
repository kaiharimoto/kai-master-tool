// One of every widget, and the ways each may be: read by Kotlin's studio (`--world-app-code=`) and by `world_shots.rs`.
function init() {
  return { heard: [] };
}

function view(s) {
  return ui.col({ gap: 3 }, [
    ui.text('Every widget', { tone: 'strong' }),
    ui.text('Words as an app has them, long enough that they go on to a second line where the window is as narrow as a phone standing up is.'),
    ui.text('Said quietly', { tone: 'muted' }),
    ui.row([
      ui.stat({ value: '63.4%', label: 'Opens a starter', note: 'Of 100,000 hands' }),
      ui.stat({ value: '12', label: 'Games', weight: 2 }),
      ui.col({ gap: 1 }, [ui.text('Two'), ui.text('lines')])
    ]),
    ui.row({ gap: 4 }, [
      ui.stepper({ id: 'one', label: 'Copies', value: 1, min: 1, max: 3, hint: 'One to three' }),
      ui.stepper({ id: 'five', label: 'Fives', value: 10, min: 0, max: 20, step: 5 }),
      ui.slider({ id: 'level', label: 'Level', value: 0.4, min: 0, max: 1, step: 0.1 }),
      ui.slider({ id: 'full', label: 'Full', value: 60, min: 40, max: 60 })
    ]),
    ui.row([
      ui.input({ id: 'name', label: 'Name', value: 'Reed', hint: 'As the list has it' }),
      ui.input({ id: 'none', label: 'Nothing yet', placeholder: 'Who' }),
      ui.select({ id: 'pick', label: 'Against', options: ['Pond', 'Marsh'] }),
      ui.select({ id: 'picked', value: 'Marsh', options: ['Pond', 'Marsh'] })
    ]),
    ui.row([
      ui.segmented({ id: 'way', label: 'Went', value: 'b', options: [{ value: 'a', label: 'First' }, { value: 'b', label: 'Second' }] }),
      ui.toggle({ id: 'on', label: 'Sided', value: true }),
      ui.toggle({ id: 'bare', value: false }),
      ui.checks({ id: 'some', label: 'Holds', options: ['A starter', 'A brick', 'A trap'], values: ['A brick'] })
    ]),
    ui.section('Buttons', [
      ui.row([
        ui.button({ id: 'log', label: 'Log it', kind: 'primary' }),
        ui.button({ id: 'second', label: 'Second', kind: 'primary' }),
        ui.button({ id: 'off', label: 'Not now', disabled: true }),
        ui.button({ label: 'Take a copy', copy: 'the words' })
      ])
    ])
  ]);
}

function on(s, e) {
  s.heard.push(e.id);
  if (e.id === 'nope-not-a-widget') throw new Error('it broke here');
  return s;
}
