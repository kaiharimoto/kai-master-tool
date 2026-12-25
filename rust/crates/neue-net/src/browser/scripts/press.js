(() => {
  const e = document.querySelector('[data-nmt-ref="%ref%"]');
  if (!e) return 'null';
  const other = 'a[href], button, [role=button], [role=link], [role=tab], summary, input, select, textarea, [onclick]';
  const said = t => (t.innerText || t.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim().slice(0, 60);
  const covered = t => JSON.stringify({covered: t ? t.tagName.toLowerCase() + ' ' + said(t) : 'nothing'});
  if (e.tagName === 'IFRAME') return JSON.stringify({covered: 'another site\'s frame'});
  e.scrollIntoView({block: 'center', inline: 'center', behavior: 'instant'});
  const r = e.getBoundingClientRect();
  const x = r.left + r.width / 2, y = r.top + r.height / 2;
  const top = document.elementFromPoint(x, y);
  if (!top || (top !== e && !e.contains(top))) return covered(top);
  // What stands nearer than the element takes the press, whatever holds it.
  if (top.tagName === 'IFRAME') return covered(top);
  const near = top.closest(other);
  if (near && near !== e) return covered(near);
  for (let root = top.shadowRoot; root;) {
    const inner = root.elementFromPoint(x, y);
    if (!inner || root.host === inner) break;
    if (inner.tagName === 'IFRAME' || inner.closest(other)) return covered(inner);
    root = inner.shadowRoot;
  }
  const all = [];
  for (let up = e; up; up = up.parentElement) if (up === e || up.matches(other)) all.push(up);
  const label = top.closest('label');
  if (label && label.control && !all.includes(label.control)) all.push(label.control);
  return JSON.stringify({x, y, all: all.map(describe)});
  function describe(e, at) {
    const up = at === 0;
    const names = ['autocomplete', 'name', 'aria-label', 'id', 'placeholder', 'title', 'data-testid', 'class'];
    const own = names.map(name => e.getAttribute(name)).filter(Boolean).join(' ');
    const alts = Array.from(e.querySelectorAll('img[alt], [aria-label], [title]'))
      .map(i => [i.getAttribute('alt'), i.getAttribute('aria-label'), i.getAttribute('title')].filter(Boolean).join(' '));
    const value = typeof e.value === 'string' ? e.value : '';
    // A box that hears every press in it is known by its own names, never by all that is written in it.
    const words = up || e.matches('a, button, summary, input, [role=button], [role=link], [role=tab]')
      ? [e.innerText || '', value, ...alts] : [];
    return {
      ref: %ref%, tag: e.tagName.toLowerCase(), text: words.join(' ').replace(/\s+/g, ' ').trim(),
      href: typeof e.href === 'string' ? e.href : e.href ? String(e.getAttribute('href')) : '',
      type: (e.getAttribute('type') || '').toLowerCase(),
      role: (e.getAttribute('role') || '').toLowerCase(), inForm: !!(e.closest('form') || e.form),
      download: e.hasAttribute('download'), hints: (own + ' ' + own.replace(/[-_]+/g, ' ')).toLowerCase(),
      opens: e.hasAttribute('aria-expanded'),
      label: [e.getAttribute('aria-label'), e.getAttribute('title')].filter(Boolean).join(' '),
      acts: e.tagName.toLowerCase() === 'a' && (e.hasAttribute('onclick') || !/^https?:/i.test(String(e.href)) || String(e.href).split('#')[0] === location.href.split('#')[0])
    };
  }
})()