(() => {
  const hit = document.elementFromPoint(%x%, %y%);
  const sel = 'a[href], button, [role=button], [role=link], [role=tab], summary, input, select, textarea, [onclick]';
  const pressable = hit && hit.closest(sel);
  // Something that is not pressable stands for itself only when it is small: never another site's frame, never a
  // container whose middle is somewhere else (the red team, 1.1.52).
  if (!hit || hit.tagName === 'IFRAME') return 'null';
  const box = hit.getBoundingClientRect();
  if (!pressable && box.width * box.height > innerWidth * innerHeight * 0.15) return 'null';
  const e = pressable || hit;
  const n = 100000 + Math.floor(Math.random() * 100000);
  e.setAttribute('data-nmt-ref', String(n));
  const hints = [e.getAttribute('autocomplete'), e.getAttribute('name'), e.getAttribute('aria-label'), e.id, e.getAttribute('placeholder'),
    e.getAttribute('title'), e.getAttribute('data-testid'), typeof e.className === 'string' ? e.className.replace(/[-_]+/g, ' ') : '']
    .filter(Boolean).join(' ').toLowerCase();
  return JSON.stringify({
    ref: n, tag: e.tagName.toLowerCase(),
    text: (e.innerText || e.value || e.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim().slice(0, 140),
    href: e.href ? String(e.href) : '', type: (e.getAttribute('type') || '').toLowerCase(),
    role: (e.getAttribute('role') || '').toLowerCase(), inForm: !!e.closest('form'),
    download: e.hasAttribute('download'), hints: hints.slice(0, 200), opens: e.hasAttribute('aria-expanded'),
    label: [e.getAttribute('aria-label'), e.getAttribute('title')].filter(Boolean).join(' '),
    acts: e.tagName.toLowerCase() === 'a' && (e.hasAttribute('onclick') || !/^https?:/i.test(String(e.href)) || String(e.href).split('#')[0] === location.href.split('#')[0])
  });
})()