// The Lounge's page for a screen reader (docs/rust/LOUNGE-PAGE.md). The page is one picture, so what stands on it is kept here a
// second time in elements nobody sees, each where its thing is drawn, as the app says them (heard.rs): a press on one goes back to
// the app, and the keys stay the page's own. A browser tells no page that a reader is there, so it is turned on, by the first
// button there is, which the first Tab comes to, or by F2, and this browser remembers it.
'use strict';
window.hears = (tell, canvas, typed, touch, kept) => {
  const NAME = 'lounge.hears', button = document.getElementById('hears'), ready = document.getElementById('ready'), words = canvas.getAttribute('aria-label');
  const page = document.createElement('div'), notes = document.createElement('div');
  // The way back, last on the page: a phone has no F2.
  const stop = document.createElement('button');
  stop.id = 'unhears'; stop.type = 'button'; stop.textContent = 'Stop having the page read by a screen reader';
  page.id = 'heard'; page.tabIndex = -1;
  // The page has keys of its own for all of it, as the app has: a reader is not to take them for its own.
  page.setAttribute('role', 'application'); page.setAttribute('aria-label', 'The Lounge');
  notes.id = 'notes'; notes.setAttribute('aria-live', 'polite'); notes.setAttribute('aria-relevant', 'additions text');
  const roles = { heading: 'heading', picture: 'img', button: 'button', opens: 'button', switch: 'switch', choice: 'radio', line: 'menuitem',
    item: 'option', card: 'button', items: 'listbox', list: 'group', dialog: 'dialog', menu: 'menu' };
  // Every element by its number, with what it was last told.
  let there = new Map(), on = false, moves = false;

  const attribute = (e, name, value) => { if (value === undefined || value === null) e.removeAttribute(name); else if (e.getAttribute(name) !== String(value)) e.setAttribute(name, value); };
  const made = node => {
    const e = document.createElement(node.is === 'field' ? (/\n/.test(node.value) ? 'textarea' : 'input') : 'div');
    e.dataset.id = node.of || node.id;
    if (node.asks) e.dataset.asks = node.asks;
    if (node.is !== 'words') e.tabIndex = -1;
    if (node.is === 'field') { e.autocomplete = 'off'; e.spellcheck = false; }
    return e;
  };
  // How many dots stood in a field that hides its words, as it was last told.
  const hidden = new WeakMap();
  const written = (e, node) => {
    hidden.set(e, node.hides ? node.value.length : 0);
    const kind = node.hides ? 'password' : 'text';
    if (e.tagName === 'INPUT' && e.type !== kind) e.type = kind;
    if (e.value !== node.value) e.value = node.value;
    if (node.chosen && (e.selectionStart !== Math.min(...node.chosen) || e.selectionEnd !== Math.max(...node.chosen))) {
      e.setSelectionRange(Math.min(...node.chosen), Math.max(...node.chosen), node.chosen[0] > node.chosen[1] ? 'backward' : 'forward');
    }
  };
  // What a node holds, with the way on where it goes further than it is told.
  const inside = node => {
    const further = (asks, name) => ({ id: `${node.id}-${asks}`, of: node.id, asks, is: 'button', name, at: node.at });
    return [...(node.above ? [further('back', 'Further up')] : []), ...(node.in || []), ...(node.below ? [further('on', 'Further down')] : [])];
  };
  const says = (e, node, among) => {
    const [x, y, w, h] = node.at, box = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;
    if (e.dataset.at !== box) { e.dataset.at = box; e.style.cssText = box; }
    if (node.is === 'words') { if (e.textContent !== node.name) e.textContent = node.name; return; }
    // A line of a menu that is on or off is one to tick.
    attribute(e, 'role', node.is === 'line' && node.on !== undefined ? 'menuitemcheckbox' : roles[node.is]);
    attribute(e, 'aria-label', node.name);
    attribute(e, 'aria-description', node.more);
    attribute(e, 'aria-level', node.is === 'heading' ? node.level || 2 : null);
    attribute(e, 'aria-haspopup', node.is === 'opens' ? 'menu' : null);
    attribute(e, 'aria-disabled', node.off);
    attribute(e, 'aria-pressed', node.is === 'button' || node.is === 'opens' ? node.on : null);
    attribute(e, 'aria-checked', ['switch', 'choice', 'line'].includes(node.is) ? node.on : null);
    attribute(e, 'aria-selected', node.is === 'item' ? node.on : null);
    attribute(e, 'aria-posinset', node.place && node.place[0]);
    attribute(e, 'aria-setsize', node.place && node.place[1]);
    if (node.is === 'field') { written(e, node); attribute(e, 'aria-activedescendant', among && there.has(among) ? `h${among}` : null); }
  };
  // `nodes` in `parent`, in their order: what is there already stays the same element, for a reader stands on it.
  const lays = (parent, nodes, all, among) => {
    let at = parent.firstElementChild;
    for (const node of nodes) {
      const had = there.get(node.id), kind = node.is === 'field' ? 'field' : node.is === 'words' ? 'words' : 'thing';
      const e = had && had.kind === kind ? had.e : made(node);
      e.id = `h${node.id}`;
      all.set(node.id, { e, kind });
      if (e === at) at = at.nextElementSibling; else parent.insertBefore(e, at);
      says(e, node, among);
      if (kind === 'thing') lays(e, inside(node), all, among);
    }
    while (at) { const next = at.nextElementSibling; at.remove(); at = next; }
  };
  // What came by itself, said a moment after the keys have gone where they go, and all of one moment as one thing: a reader drops what
  // comes with the keys' move, and all but the last of several (Orca 46). It stands no longer than it takes to be read out.
  let heard = new Map(), soon = [], clock = 0;
  const says_soon = more => {
    soon.push(...more);
    clearTimeout(clock);
    clock = setTimeout(() => {
      const e = document.createElement('div');
      e.textContent = soon.splice(0).join(' ');
      notes.appendChild(e);
      setTimeout(() => e.remove(), 5000);
    }, 150);
  };
  const goes = e => {
    // On a phone its own field has the keys while something is written: a keyboard comes for that one.
    if (document.activeElement === e || (touch && document.activeElement === typed)) return;
    moves = true; e.focus({ preventScroll: true }); moves = false;
  };
  const told = message => {
    if (!on) return;
    const all = new Map(), said = message.in.filter(node => node.is === 'note');
    lays(page, message.in.filter(node => node.is !== 'note'), all, message.among);
    there = all;
    const stand = new Map(said.map(node => [node.id, node.name]));
    for (const id of heard.keys()) if (!stand.has(id)) heard.delete(id);
    const come = [...stand].filter(([id, name]) => heard.get(id) !== name);
    for (const [id, name] of come) heard.set(id, name);
    if (come.length) says_soon(come.map(([, name]) => name));
    const at = message.on && all.get(message.on);
    if (touch) attribute(typed, 'aria-label', at && at.kind === 'field' ? at.e.getAttribute('aria-label') : 'What you type');
    goes(at ? at.e : page);
  };
  const asks = (e, ask, more) => { const own = e.target.closest && e.target.closest('[data-id]'); if (own) tell({ is: 'asked', id: Number(own.dataset.id), ask: own.dataset.asks || ask, ...more }); };
  page.addEventListener('click', e => { e.preventDefault(); asks(e, 'press'); });
  page.addEventListener('contextmenu', e => { e.preventDefault(); asks(e, 'other'); });
  // A reader took the keys to it, and not the app.
  page.addEventListener('focusin', e => { if (!moves && e.target !== page && !e.target.dataset.asks) asks(e, 'focus'); });
  // A reader or a keyboard of the system's own wrote in it: the page's keys come by themselves.
  page.addEventListener('input', e => {
    const now = e.target.value, dots = now.split('\u2022').length - 1;
    // What stands in a field that hides its words are dots, and none of them is a letter: what came is put to what is there, and what
    // went is taken from its end.
    if (e.target.type !== 'password' || !dots) { asks(e, 'focus', { says: now }); return; }
    const went = (hidden.get(e.target) || 0) - dots;
    asks(e, 'focus');
    for (let i = 0; i < went; i++) tell({ is: 'key', code: 'Backspace', key: 'Backspace', shift: false, ctrl: false, alt: false });
    const came = now.replaceAll('\u2022', '');
    if (came) tell({ is: 'typed', text: came });
  });

  const turned = to => {
    on = to;
    kept.put(NAME, on ? '1' : null);
    ready.textContent = '';
    button.hidden = on;
    attribute(canvas, 'aria-hidden', on ? true : null);
    if (on) document.body.append(page, stop, notes);
    else { page.remove(); stop.remove(); notes.remove(); page.textContent = notes.textContent = ''; there = new Map(); heard = new Map(); soon = []; canvas.focus({ preventScroll: true }); }
    tell({ is: 'listens', on });
  };
  button.addEventListener('click', () => turned(true));
  stop.addEventListener('click', () => turned(false));
  canvas.setAttribute('aria-label', `${words}. Press F2 to have the page read by a screen reader.`);
  // The first Tab of all goes to the button, whatever has the keys: whoever needs it hears of it before anything else. The next goes on
  // in the page, and once anything else was pressed Tab is the page's alone.
  let first = true;
  const tabs = e => {
    const comes = first && !on && e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey;
    if (!['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) first = false;
    if (comes) { e.preventDefault(); button.focus(); }
    return comes;
  };
  addEventListener('pointerdown', () => { first = false; }, true);
  // The page is there. Whoever hears only that it is loading waits for ever, so that is said, with what to press; and the first Tab is
  // the first from now on, whatever was pressed at a page that could not answer yet. Turned on meanwhile, the app hears of it now.
  const begins = () => {
    first = true;
    if (on || kept.get(NAME) === '1') turned(true);
    else ready.textContent = `${words} is ready. Press F2 to have the page read by a screen reader.`;
  };
  return { tabs, is: () => on, told, turns: () => turned(!on), begins };
};
