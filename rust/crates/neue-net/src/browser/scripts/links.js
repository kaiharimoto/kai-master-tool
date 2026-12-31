(async () => {
  if (window.__nmtWhole !== nmtHigh()) { await nmtWhole(); scrollTo(0, 0); }
  return JSON.stringify(Array.from(document.querySelectorAll('a[href]')).map(a => [(a.innerText || a.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim(), String(a.href)]));
})()