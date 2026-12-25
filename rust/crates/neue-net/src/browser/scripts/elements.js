(() => {
  const sel = 'a[href], button, [role=button], [role=link], [role=tab], summary, input, select, textarea, [onclick]';
  const out = [];
  let n = 0;
  document.querySelectorAll('[data-nmt-ref]').forEach(e => e.removeAttribute('data-nmt-ref'));
  for (const e of document.querySelectorAll(sel)) {
    const r = e.getBoundingClientRect();
    const st = getComputedStyle(e);
    if (r.width < 2 || r.height < 2 || st.visibility === 'hidden' || st.display === 'none') continue;
    n += 1;
    e.setAttribute('data-nmt-ref', String(n));
    out.push(describe(e, n));
    if (n >= 400) break;
  }
  return JSON.stringify(out);
  function describe(e, n) {
    const hints = [e.getAttribute('autocomplete'), e.getAttribute('name'), e.getAttribute('aria-label'), e.id, e.getAttribute('placeholder'),
      e.getAttribute('title'), e.getAttribute('data-testid'), typeof e.className === 'string' ? e.className.replace(/[-_]+/g, ' ') : '']
      .filter(Boolean).join(' ').toLowerCase();
    return {
      ref: n, tag: e.tagName.toLowerCase(),
      text: (e.innerText || e.value || e.getAttribute('aria-label') || e.title || '').replace(/\s+/g, ' ').trim().slice(0, 140),
      href: e.href ? String(e.href) : '', type: (e.getAttribute('type') || '').toLowerCase(),
      role: (e.getAttribute('role') || '').toLowerCase(), inForm: !!e.closest('form'),
      download: e.hasAttribute('download'), hints: hints.slice(0, 200), opens: e.hasAttribute('aria-expanded'),
      label: [e.getAttribute('aria-label'), e.getAttribute('title')].filter(Boolean).join(' '),
      acts: e.tagName.toLowerCase() === 'a' && (e.hasAttribute('onclick') || !/^https?:/i.test(String(e.href)) || String(e.href).split('#')[0] === location.href.split('#')[0])
    };
  }
})()