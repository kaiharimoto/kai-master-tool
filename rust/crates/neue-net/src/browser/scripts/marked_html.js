(() => {
  const copy = document.documentElement.cloneNode(true);
  copy.querySelectorAll('img[data-nmt-pic]').forEach(i => {
    const p = document.createElement('p');
    const alt = (i.getAttribute('alt') || i.getAttribute('title') || '').replace(/\s+/g, ' ').trim().slice(0, 120);
    p.textContent = '[Picture ' + i.getAttribute('data-nmt-pic') + (alt ? ': ' + alt : '') + ']';
    i.replaceWith(p);
  });
  return copy.outerHTML;
})()