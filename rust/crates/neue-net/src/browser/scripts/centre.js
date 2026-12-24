(() => {
  const e = document.querySelector('[data-nmt-ref="%ref%"]');
  if (!e) return 'null';
  if (e.tagName === 'IFRAME') return JSON.stringify({covered: 'another site\'s frame'});
  e.scrollIntoView({block: 'center', inline: 'center'});
  const r = e.getBoundingClientRect();
  const x = r.left + r.width / 2, y = r.top + r.height / 2;
  const top = document.elementFromPoint(x, y);
  if (!top || (top !== e && !e.contains(top))) {
    return JSON.stringify({covered: top ? (top.tagName.toLowerCase() + ' ' + (top.innerText || top.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim().slice(0, 60)) : 'nothing'});
  }
  return JSON.stringify({x, y});
})()