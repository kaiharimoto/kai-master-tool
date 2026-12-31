// The Lounge's page in its browser (docs/rust/LOUNGE-PAGE.md): the window, the hands and the one socket. What they come to is
// the app's own, in guest.wasm; nothing is loaded from anywhere but the door this came from.
'use strict';
(() => {
  const canvas = document.getElementById('page'), typed = document.getElementById('typed');
  const loading = document.getElementById('loading'), ink = canvas.getContext('2d', { alpha: false });
  const touch = matchMedia('(pointer: coarse)').matches;
  // A phone's finest screens are drawn at twice the size and no more: the page is drawn by the processor.
  const density = () => Math.min(devicePixelRatio || 1, 2.625);
  const say = new TextEncoder(), read = new TextDecoder();
  let guest = null, socket = null, held = false, ended = false, due = 0, timer = 0, field = false;
  // What the page waits for before it tries the door again, and whether a finger is being lifted.
  let waiting = 0, lifting = false, raises = null;
  // Safari lets a page open a chooser, or save a file, for a tap: the end of the touch, which comes after the pointer is up.
  const lifts = [];
  const byHand = does => { if (lifting) lifts.push(does); else does(); };
  // What is asked of the door and not answered in `ms` is given up. (`AbortSignal.timeout` is of Safari 16 and Chrome 103.)
  const within = (ms, what) => {
    const ends = new AbortController(), clock = setTimeout(() => ends.abort(), ms);
    return what(ends.signal).finally(() => clearTimeout(clock));
  };

  // One whose length is its own matter is given up once nothing of it has come for `ms`: over a line that died a browser waits for
  // minutes, and says nothing. `counts` is told how long each part is.
  const flows = (ms, path, counts) => {
    const ends = new AbortController();
    let clock = 0;
    // Only while something is waited for: a phone that is slow to take what came is no line that died.
    const waits = what => { clock = setTimeout(() => ends.abort(), ms); return what.finally(() => clearTimeout(clock)); };
    return waits(fetch(path, { signal: ends.signal })).then(answer => {
      if (!answer.ok || !answer.body || typeof ReadableStream !== 'function') return answer;
      const reads = answer.body.getReader();
      const body = new ReadableStream({
        pull: to => waits(reads.read()).then(({ done, value }) => { if (done) to.close(); else { if (counts) counts(value.length); to.enqueue(value); } }),
        cancel: why => reads.cancel(why),
      });
      return new Response(body, { status: answer.status, headers: answer.headers });
    });
  };

  const stop = why => {
    ended = true; window.stopped = true;
    loading.textContent = why;
    loading.hidden = false;
  };
  // Whatever goes wrong inside, the seat is still held: opening the page again comes back to it.
  const safely = does => {
    if (!guest || ended) return undefined;
    try { return does(); } catch (e) {
      console.error(e);
      stop('The page stopped. Reload it: your seat is kept for you.');
      return undefined;
    }
  };
  const put = bytes => {
    const at = guest._room(bytes.length);
    guest.HEAPU8.set(bytes, at);
  };
  const now = () => performance.now();
  const tell = message => safely(() => {
    put(say.encode(JSON.stringify({ at: now(), ...message })));
    guest._tell();
    answers();
  });
  // A file a friend chose, among what is given: the cards are 0 and a picture is its card's passcode.
  const FILE = -1;
  const gives = (id, bytes) => safely(() => { put(bytes); guest._gives(id); answers(); });

  // ---- what the page wants of the browser ----
  const kept = { get: name => { try { return localStorage.getItem(name); } catch { return null; } },
    put: (name, text) => { try { if (text === null) localStorage.removeItem(name); else localStorage.setItem(name, text); } catch { /* It keeps nothing. */ } } };
  const NAMES = ['lounge.token', 'lounge.nick', 'lounge.sight', 'lounge.duelPrefs'];
  const pictures = []; let fetching = 0;
  const next = () => {
    while (fetching < 6 && pictures.length) {
      const id = pictures.shift(); fetching++;
      // What is had, nothing where there is none, and in how many seconds where it may be had in a while: the door is busy, or did not answer.
      // Six that never answer are all a browser asks of one door at a time, and nothing else would be asked of it.
      within(30000, signal => fetch(`/art/s/${id}.jpg`, { signal }).then(r => r.ok ? r.arrayBuffer() : r.status >= 500 ? Number(r.headers.get('Retry-After')) || 0 : new ArrayBuffer(0))).catch(() => 0)
        .then(bytes => { fetching--; if (typeof bytes === 'number') tell({ is: 'later', id, after: bytes }); else gives(id, new Uint8Array(bytes)); next(); });
    }
  };
  // How long ago the page last ran before it was put to sleep, for half a minute after it woke, else nothing. A tab that is only
  // hidden still beats once a minute. `fresh` says that the socket was opened since.
  let beat = Date.now(), asleep = 0, woke = 0, fresh = true;
  const slept = () => {
    const at = Date.now();
    if (at - beat > 90000) { asleep = beat; woke = at; fresh = false; }
    beat = at;
    return at - woke < 30000 ? at - asleep : 0;
  };
  const open = () => {
    // A timer may run before the page is told that it woke: this socket is of after that, and not to be let go of for it.
    slept();
    fresh = true;
    if (socket) { const old = socket; socket = null; old.close(); }
    // `asks`: this page asks for the passcode again by itself, and needs no words of the door to be told to.
    const mine = socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws?asks`);
    mine.onopen = () => { if (mine === socket) tell({ is: 'opened' }); };
    mine.onmessage = e => { if (mine === socket) tell({ is: 'heard', text: String(e.data) }); };
    mine.onclose = e => { if (mine === socket) { socket = null; tell({ is: 'closed', ago: slept(), code: e.code || 0 }); } };
  };
  // The other tabs of this browser, which are the same friend: told when this one is in. (Safari has it since 15.4.)
  const tabs = typeof BroadcastChannel === 'function' ? new BroadcastChannel('lounge') : null;
  if (tabs) tabs.onmessage = () => tell({ is: 'elsewhere' });
  const does = {
    me: () => within(20000, signal => fetch('/api/me', { signal }).then(r => [r.status, r.headers.get('X-Lounge-Known') === '1'])).catch(() => [0, false])
      .then(([status, known]) => tell({ is: 'me', status, known })),
    // It is in: the host said so. Safari takes away what a script kept after a week without a visit, and leaves the door's own cookies.
    remember: a => { if (tabs) tabs.postMessage('in'); within(20000, signal => fetch('/api/keep', { signal, method: 'POST', headers: { 'Content-Type': 'application/json' }, body: a.body })).catch(() => {}); },
    // A line that hangs gives the button back too.
    enter: a => within(20000, signal => fetch('/api/enter', { signal, method: 'POST', headers: { 'Content-Type': 'application/json' }, body: a.body })
      .then(async r => [r.status, await r.text()])).catch(() => [0, '']).then(([status, words]) => tell({ is: 'entered', status, words })),
    cards: () => flows(30000, '/cards.json').then(r => r.ok ? r.arrayBuffer() : new ArrayBuffer(0)).catch(() => new ArrayBuffer(0))
      .then(bytes => gives(0, new Uint8Array(bytes))),
    open,
    send: a => { if (socket && socket.readyState === WebSocket.OPEN) socket.send(a.text); },
    shut: () => { if (socket) { const old = socket; socket = null; old.close(); } },
    reload: () => location.reload(),
    keep: a => kept.put(a.name, a.kept),
    wait: a => { clearTimeout(waiting); waiting = setTimeout(soon, a.ms); },
    keys: a => { held = a.on; },
    copy: a => { if (navigator.clipboard) navigator.clipboard.writeText(a.text).catch(() => {}); },
    picture: a => { pictures.push(a.id); next(); },
    choose: () => byHand(() => {
      const input = document.createElement('input');
      input.type = 'file'; input.style.display = 'none';
      // A phone knows no such kind of file, and would show a friend's decks in grey: there every file is offered.
      if (!touch) input.accept = '.ydk,.ydkx,.txt';
      // In the document: Safari opens no chooser for an input that is not.
      document.body.appendChild(input);
      input.onchange = () => {
        input.remove();
        const file = input.files && input.files[0];
        // No deck is as large; what is not one is not read.
        // Its bytes, never the browser's own reading of them: that takes a file in UTF-16 for UTF-8.
        if (file && file.size < 1 << 20) file.arrayBuffer().then(bytes => { tell({ is: 'file', name: file.name }); gives(FILE, new Uint8Array(bytes)); });
      };
      input.oncancel = () => input.remove();
      input.click();
    }),
    save: a => byHand(() => {
      const link = document.createElement('a'), url = URL.createObjectURL(new Blob([a.text], { type: 'text/plain' }));
      link.href = url; link.download = a.name; link.click();
      // An iPhone asks first whether to download it, and reads it only then.
      setTimeout(() => URL.revokeObjectURL(url), 600000);
    }),
    field: a => {
      field = a.says !== null;
      if (!touch) return;
      // A passcode is no word for a phone's keyboard to learn.
      const kind = a.hides ? 'password' : 'text';
      if (typed.type !== kind) typed.type = kind;
      if (!field) { raises = null; typed.blur(); return; }
      if (typed.value !== a.says) typed.value = a.says;
      // Safari takes the end of a touch for a tap, which comes after the pointer is up.
      if (lifting) raises = raised; else typed.focus({ preventScroll: true });
    },
  };
  // A phone opens its keyboard for a tap alone, and only as a field takes the keys: one that has them lets go of them first.
  const raised = () => {
    raises = null;
    if (document.activeElement === typed) typed.blur();
    typed.focus({ preventScroll: true });
  };
  // Tried at once when the page is looked at again or the line is back: a timer in a tab put away hardly runs.
  const soon = () => { if (waiting) { clearTimeout(waiting); waiting = 0; tell({ is: 'time' }); } };
  const answers = () => {
    const at = guest._asks(), long = guest._long();
    for (const ask of JSON.parse(read.decode(guest.HEAPU8.slice(at, at + long)))) does[ask.do](ask);
    draws();
  };

  // ---- the frame ----
  // ---- for whoever hears the page ----
  // A reader is told of elements, and a canvas has none: over each thing that stands on the page one is laid, unseen, and what is
  // asked of it goes back by its number. Which things those are, and what each says, is the app's own (`ear.rs`).
  const said = document.getElementById('said'), news = document.getElementById('news');
  const laid = new Map();
  let hears = 0, changed = 0, moving = false;
  // Nothing is said to be modal: the app tells nothing of what lies under a dialog, and the phone's field and the news stand outside it.
  const ROLES = { heading: 'heading', picture: 'img', button: 'button', opens: 'button', switch: 'switch', choice: 'radio', menuitem: 'menuitem',
    list: 'group', dialog: 'dialog', menu: 'menu', note: 'group' };
  const marks = (box, all) => {
    for (const [name, value] of Object.entries(all)) {
      if (value === undefined || value === null || value === false) box.removeAttribute(name);
      else if (box.getAttribute(name) !== String(value)) box.setAttribute(name, value);
    }
  };
  // A thing in a list is a line of it and something to press, which no one element is. What else can be done with it is a button of its own.
  const parts = one => {
    const own = one.in || [], named = one.name ? `: ${one.name}` : '';
    if (one.what === 'item') {
      const { place, ...pressed } = one;
      const also = one.also ? [{ id: `${one.id}-also`, of: one.id, what: 'button', name: `${one.also}${named}`, press: true, asks: 'other', at: one.at }] : [];
      return [{ ...pressed, id: `${one.id}-own`, of: one.id, what: one.press ? 'button' : 'words', in: undefined, also: undefined }, ...also, ...own];
    }
    return [
      ...(one.above ? [{ id: `${one.id}-above`, of: one.id, what: 'button', name: `Further up${named}`, press: true, asks: 'back', at: one.at }] : []),
      ...own,
      ...(one.below ? [{ id: `${one.id}-below`, of: one.id, what: 'button', name: `Further down${named}`, press: true, asks: 'on', at: one.at }] : []),
    ];
  };
  const lay = (all, into, seen, listed = false) => {
    const boxes = all.map(one => {
      // The phone's own keyboard writes into the page's one field, and only that.
      const kind = one.what === 'field' && !touch ? 'input' : 'div';
      let box = laid.get(one.id);
      if (!box || box.what !== one.what) {
        if (box) box.remove();
        box = document.createElement(kind);
        box.what = one.what;
        box.id = `said-${one.id}`;
        laid.set(one.id, box);
      }
      box.one = one;
      seen.add(one.id);
      const [x0, y0, x1, y1] = one.at, d = density();
      box.style.cssText = `left:${x0 / d}px;top:${y0 / d}px;width:${Math.max(1, (x1 - x0) / d)}px;height:${Math.max(1, (y1 - y0) / d)}px`;
      const inside = parts(one), words = one.what === 'words' || one.what === 'heading';
      const lines = one.what === 'list' && inside.length > 0 && (one.in || []).every(inner => inner.what === 'item') && !one.above && !one.below;
      const checked = one.what === 'switch' || one.what === 'choice';
      marks(box, {
        role: one.what === 'item' ? (listed ? 'listitem' : null) : lines ? 'list' : one.what === 'field' && touch ? 'textbox' : ROLES[one.what],
        'aria-label': words || one.what === 'item' ? null : one.name || null,
        'aria-level': one.what === 'heading' ? one.level || 2 : null,
        'aria-description': one.more,
        'aria-disabled': one.off,
        'aria-checked': checked ? String(!!one.on) : null,
        'aria-pressed': !checked && one.on !== undefined && ROLES[one.what] === 'button' ? String(one.on) : null,
        'aria-haspopup': one.what === 'opens' ? 'menu' : null,
        'aria-posinset': listed && one.place ? one.place[0] : null,
        'aria-setsize': listed && one.place ? one.place[1] : null,
        'data-press': one.press ? '' : null,
        'aria-hidden': null,
        tabindex: one.press || one.what === 'dialog' || one.what === 'menu' ? '-1' : null,
      });
      if (kind === 'input') {
        if (box.value !== (one.value || '')) box.value = one.value || '';
      } else if (one.what === 'field') { if (box.textContent !== (one.value || '')) box.textContent = one.value || '';
      } else if (words) { if (box.textContent !== one.name) box.textContent = one.name;
      } else lay(inside, box, seen, lines);
      return box;
    });
    // Nothing is moved that stands where it should: what has the keys would lose them.
    for (const old of [...into.children]) if (!boxes.includes(old)) old.remove();
    let at = into.firstChild;
    for (const box of boxes) { if (box === at) at = at.nextSibling; else into.insertBefore(box, at); }
  };
  const spoken = new Set();
  const tells = page => {
    const notes = page.in.filter(one => one.what === 'note'), seen = new Set();
    lay(page.in.filter(one => one.what !== 'note' || one.in), said, seen);
    for (const id of laid.keys()) if (!seen.has(id)) laid.delete(id);
    // What comes by itself is said by the one place a reader listens to, once.
    for (const id of spoken) if (!notes.some(one => one.id === id)) { spoken.delete(id); const old = document.getElementById(`news-${id}`); if (old) old.remove(); }
    for (const one of notes) if (!spoken.has(one.id)) {
      spoken.add(one.id);
      const line = document.createElement('div');
      line.id = `news-${one.id}`; line.textContent = one.name;
      news.appendChild(line);
    }
    // At the table the keys are the duel's; everywhere else a reader keeps its own.
    marks(said, { role: page.held ? 'application' : null, 'aria-label': page.held ? 'The table' : null });
    const on = page.on && (laid.get(`${page.on}-own`) || laid.get(page.on)), among = page.among && (laid.get(`${page.among}-own`) || laid.get(page.among));
    // While a phone's keyboard is up its own field is the page's: it is called as that one is, and heard once.
    const writes = touch && field && on && on.one.what === 'field';
    if (touch) marks(typed, { 'aria-label': writes ? on.one.name : 'What you type', 'aria-hidden': field ? null : 'true' });
    if (writes) marks(on, { 'aria-hidden': 'true' });
    if (!document.hasFocus() || (touch && (field || !said.classList.contains('pressed')))) return;
    const has = document.activeElement;
    moving = true;
    if (on) {
      marks(on, { 'aria-activedescendant': among ? among.id : null });
      if (has !== on) on.focus({ preventScroll: true });
    } else if (has !== canvas) canvas.focus({ preventScroll: true });
    moving = false;
  };
  // Once what moves has come to rest, or now and then while it does not.
  const heard = () => {
    const at = now();
    if (!hears) changed = at;
    clearTimeout(hears);
    hears = setTimeout(() => {
      hears = 0;
      safely(() => {
        const at = guest._said();
        if (at) tells(JSON.parse(read.decode(guest.HEAPU8.slice(at, at + guest._long()))));
      });
    }, at - changed > 600 ? 0 : 120);
  };
  const asked = (box, ask, text = '') => tell({ is: 'asked', id: box.one.of || box.one.id, ask: box.one.asks || ask, text });
  const boxOf = e => { for (let box = e.target; box && box !== said; box = box.parentElement) if (box.one && box.one.press) return box; return null; };
  said.addEventListener('click', e => {
    const box = boxOf(e);
    if (!box) return;
    // Whoever presses these hears the page: on a phone they are felt for with a finger from now on.
    if (touch) said.classList.add('pressed');
    asked(box, box.one.what === 'field' ? 'focus' : 'press');
  });
  said.addEventListener('focusin', e => { const box = boxOf(e); if (box && !moving && !box.one.asks) asked(box, 'focus'); });
  // Words a reader or a voice wrote by itself, and no key.
  said.addEventListener('input', e => { if (e.target.one) asked(e.target, 'write', e.target.value); });

  const draws = () => { if (!due) due = requestAnimationFrame(paints); };
  const paints = () => {
    due = 0;
    safely(() => {
      const at = guest._frame(now()), { width, height } = canvas;
      if (at) { ink.putImageData(new ImageData(new Uint8ClampedArray(guest.HEAPU8.buffer, at, width * height * 4), width, height), 0, 0); heard(); }
      clearTimeout(timer);
      const wakes = guest._wakes(now());
      if (wakes >= 0) {
        const wait = wakes - now();
        // Something moving is drawn at the browser's own pace; what comes later is waited for, asleep.
        if (wait < 17) draws(); else timer = setTimeout(draws, wait);
      }
    });
  };
  // How many times the usual size a friend has words at: Safari on a phone tells it by its own body font, 17 px as it comes; the
  // others by the page's root, and by the scale Android asks for.
  const words = () => {
    const probe = document.createElement('div');
    probe.style.cssText = 'position:absolute;visibility:hidden;width:calc(1rem * env(preferred-text-scale, 1))';
    document.body.appendChild(probe);
    let scale = parseFloat(getComputedStyle(probe).width) / 16;
    if (matchMedia('(pointer: coarse)').matches && CSS.supports('font', '-apple-system-body')) {
      probe.style.font = '-apple-system-body';
      scale = parseFloat(getComputedStyle(probe).fontSize) / 17;
    }
    probe.remove();
    return scale > 0 ? scale : 1;
  };
  const size = () => {
    const d = density(), view = window.visualViewport;
    const width = innerWidth, height = innerHeight;
    // A soft keyboard stands over the page and leaves it its size; what is less than one is the browser's own bars.
    const over = touch && view ? Math.round(height - view.offsetTop - view.height * view.scale) : 0;
    canvas.width = Math.round(width * d); canvas.height = Math.round(height * d);
    canvas.style.width = `${width}px`; canvas.style.height = `${height}px`;
    return { width: canvas.width, height: canvas.height, density: d, touch, text: words(), ime: over > 80 ? Math.round(over * d) : 0 };
  };

  // ---- the hands ----
  const where = e => { const d = density(); return { x: e.clientX * d, y: e.clientY * d }; };
  const mods = e => ({ ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey, alt: e.altKey });
  const pointer = (is, phase) => e => {
    if (e.pointerType === 'touch') tell({ is: 'finger', id: e.pointerId, phase, ...where(e) });
    else if (is) tell({ is, button: e.button, ...where(e), ...mods(e) });
  };
  const listens = () => {
    // A desk's keys come to the page as they are, and it has no use for a field to catch them.
    typed.hidden = !touch;
    canvas.addEventListener('pointermove', pointer('move', 'move'));
    canvas.addEventListener('pointerdown', e => {
      if (e.button > 0 && e.button !== 2) return;
      lifts.length = 0;
      try { canvas.setPointerCapture(e.pointerId); } catch { /* It has gone already. */ }
      e.preventDefault();
      if (!touch) canvas.focus({ preventScroll: true });
      pointer('down', 'down')(e);
    });
    canvas.addEventListener('pointerup', e => {
      lifting = touch && e.pointerType === 'touch';
      pointer('up', 'up')(e);
      lifting = false;
    });
    canvas.addEventListener('touchend', () => { if (raises) raises(); for (const does of lifts.splice(0)) does(); });
    canvas.addEventListener('pointercancel', pointer('lost', 'gone'));
    canvas.addEventListener('pointerleave', e => { if (e.pointerType !== 'touch') tell({ is: 'left' }); });
    canvas.addEventListener('contextmenu', e => e.preventDefault());
    canvas.addEventListener('wheel', e => {
      e.preventDefault();
      const by = (e.deltaY || e.deltaX) * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? innerHeight : 1);
      tell({ is: 'wheel', by, ...mods(e) });
    }, { passive: false });
    addEventListener('keydown', e => {
      // The key that ends a word written by its sound is the keyboard's own; Safari says so by its number alone.
      if (e.isComposing || e.keyCode === 229) return;
      const soft = e.target === typed;
      // The browser's own keys stay its own, but for those the duel is played by, and the ones a field needs.
      const ours = !(e.ctrlKey || e.metaKey) || (held && 'lkzyLKZY'.includes(e.key)) || (field && 'aA'.includes(e.key));
      if (!ours || /^F([2-9]|1[0-2])$/.test(e.key) || (e.key === 'F1' && !held)) return;
      if (e.altKey && !held) return;
      if (soft && !['Enter', 'Escape', 'Tab'].includes(e.key)) return;
      e.preventDefault();
      tell({ is: 'key', code: e.code || (e.key === 'Enter' ? 'Enter' : ''), key: e.key, again: e.repeat, ...mods(e) });
    });
    addEventListener('keyup', e => { if (['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) tell({ is: 'holding', ...mods(e) }); });
    typed.addEventListener('input', () => { if (field) tell({ is: 'says', text: typed.value }); });
    addEventListener('paste', e => {
      const text = e.clipboardData && e.clipboardData.getData('text');
      if (field && text && e.target !== typed) { e.preventDefault(); tell({ is: 'typed', text }); }
    });
    // A phone that slept stops the page and may tell it nothing of its connection, which the door lets go of after 40 seconds.
    // And one that is awake may hold a line that died without a word: it is looked at as often (`LOOK`, guest.rs).
    setInterval(() => { slept(); if (socket) tell({ is: 'look' }); }, 5000);
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState !== 'visible') return;
      const ago = slept();
      if (socket && ago > 0 && !fresh) { does.shut(); tell({ is: 'closed', ago }); }
      soon();
    });
    addEventListener('pageshow', soon);
    addEventListener('online', soon);
    addEventListener('blur', () => tell({ is: 'lost' }));
    addEventListener('beforeunload', e => { if (held) { e.preventDefault(); e.returnValue = ''; } });
    addEventListener('resize', () => tell({ is: 'size', ...size() }));
    if (window.visualViewport) visualViewport.addEventListener('resize', () => tell({ is: 'size', ...size() }));
  };

  // ---- opened ----
  // The page has said why it cannot run here (index.html).
  if (window.stopped) return;
  const fails = () => stop('The Lounge could not start. Reload the page to try again.');
  // How much of the page is here. The door sends it packed, so its whole length is written into the page as it is built.
  const whole = Number(document.body.dataset.long) || 0;
  let here = 0, shown = -1;
  const TRIES = 5;
  const comes = long => {
    here += long;
    const part = Math.min(100, Math.floor(100 * here / whole));
    if (whole && part !== shown && !ended) { shown = part; loading.textContent = part < 100 ? `The Lounge is loading, ${part} %` : 'The Lounge is starting'; }
  };
  window.Module = {
    onAbort: () => { if (!guest) fails(); },
    instantiateWasm: (imports, takes) => {
      const came = answer => { if (!answer.ok) throw new Error(`the door said ${answer.status}`); return answer; };
      const whole = answer => answer.arrayBuffer().then(bytes => WebAssembly.instantiate(bytes, imports));
      // A door between that names it something else is no reason to give up: its bytes are read whole.
      const reads = answer => WebAssembly.instantiateStreaming && /^application\/wasm\b/i.test(answer.headers.get('Content-Type') || '')
        ? WebAssembly.instantiateStreaming(answer, imports) : whole(answer);
      // What a phone with too little free says, in every engine's own words.
      const little = e => e instanceof RangeError || /memory/i.test(String(e));
      // Nor is a browser that cannot read it as it comes, or a line that went meanwhile: it is asked for again, a few times, and read whole.
      const asked = tries => {
        here = 0;
        return flows(30000, 'guest.wasm', comes).then(came).then(tries === TRIES ? reads : whole).catch(e => {
          if (little(e) || tries === 1 || (tries < TRIES && e instanceof WebAssembly.CompileError)) throw e;
          loading.textContent = 'The line to the host was lost. Asking for the Lounge again';
          shown = -1;
          return new Promise(done => setTimeout(done, 3000)).then(() => asked(tries - 1));
        });
      };
      asked(TRIES)
        .then(made => takes(made.instance, made.module)).catch(e => {
          console.error(e);
          if (little(e)) stop('This device has too little memory free for the Lounge. Close other tabs or apps, then reload the page.');
          else fails();
        });
      return {};
    },
    onRuntimeInitialized() {
      window.opened = true;
      guest = window.Module;
      loading.hidden = true;
      const day = new Date(), two = n => String(n).padStart(2, '0');
      tell({
        ...size(), kept: Object.fromEntries(NAMES.map(name => [name, kept.get(name)])),
        today: `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`, dark: matchMedia('(prefers-color-scheme: dark)').matches,
      });
      listens();
      canvas.focus({ preventScroll: true });
    },
  };
  const script = document.createElement('script');
  script.src = 'guest.js';
  script.onerror = fails;
  document.body.appendChild(script);
})();
