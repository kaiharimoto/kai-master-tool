(() => {
  const y = %y%, high = () => Math.max(document.body ? document.body.scrollHeight : 0, document.documentElement.scrollHeight);
  if (y >= 0) scrollTo({top: y, behavior: 'instant'});
  else document.querySelectorAll('img[loading=lazy]').forEach(i => { try { i.loading = 'eager'; } catch (e) {} });
  if (%done%) window.__nmtWhole = high();
  return JSON.stringify([high(), window.__nmtWhole || 0, Math.max(400, Math.round(innerHeight * 0.8)), Array.from(document.images).filter(i => !i.complete).length]);
})()
