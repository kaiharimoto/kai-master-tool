(function installNavigation() {
  const head = document.querySelector('.running-head');
  const button = document.getElementById('nav-button');
  const rail = document.querySelector('.guide-rail');
  rail.classList.add('is-tracked');
  const dialog = document.getElementById('contents');
  const links = new Map();
  for (const link of document.querySelectorAll('.guide-rail a,#index-list a')) {
    const id = link.getAttribute('href').slice(1);
    if (!links.has(id)) links.set(id, []);
    links.get(id).push(link);
  }
  const chapters = Array.from(document.querySelectorAll('.cg-reader > .cg-chapter'));
  const sections = chapters.map(chapter => Array.from(chapter.querySelectorAll('.cg-section h3[id]')));
  // Filter the dialog only. Keep the scroll-following rail and reading position intact.
  const search = document.getElementById('passage-search');
  const status = document.getElementById('passage-status');
  const fold = text => text.toLowerCase().replace(/[’‘]/g, "'").trim();
  let index;
  function buildIndex() {
    return Array.from(dialog.querySelectorAll('.nav-chapter'), (item, i) => {
      const article = chapters[i];
      const part = item.dataset.part || '';
      const title = fold(item.querySelector('a').textContent);
      const summary = fold(article.querySelector('.cg-summary')?.textContent || '');
      const rows = Array.from(item.querySelectorAll('.nav-sections li'), (row, j) => {
        const section = sections[i][j].closest('.cg-section');
        const text = Array.from(section.children, el => el.textContent).join(' ').replace(/\s+/g, ' ').trim();
        return {row, text, folded:fold(text), label:fold(row.textContent)};
      });
      return {item, parent:fold(part) + ' ' + title, summary, rows};
    });
  }
  search.addEventListener('input', () => {
    const terms = fold(search.value).split(/\s+/).filter(Boolean);
    if (!index) index = buildIndex();
    let found = false;
    for (const {item, parent, summary, rows} of index) {
      const remaining = terms.filter(word => !parent.includes(word));
      let show = remaining.every(word => summary.includes(word));
      for (const {row, text, folded, label} of rows) {
        row.querySelector('.passage-match')?.remove();
        row.hidden = !remaining.every(word => folded.includes(word));
        if (row.hidden) continue;
        show = true;
        const word = remaining.find(term => !label.includes(term));
        if (!word) continue;
        const at = folded.indexOf(word);
        const start = Math.max(0, at - 20), end = Math.min(text.length, at + word.length + 48);
        const snippet = document.createElement('span');
        snippet.className = 'passage-match';
        snippet.textContent = (start ? '…' : '') + text.slice(start, end).trim() + (end < text.length ? '…' : '');
        row.append(snippet);
      }
      item.hidden = !show;
      if (show) found = true;
    }
    status.textContent = found ? '' : 'No matching passages';
  });
  const location = document.createElement('span');
  location.className = 'running-location';
  location.id = 'reader-location';
  location.setAttribute('aria-hidden', 'true');
  const menuWord = document.createElement('span');
  menuWord.textContent = button.textContent;
  button.replaceChildren(location, menuWord);
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  let offset = 72;
  let activeChapter = -1;
  let activeSection = null;
  let currentLinks = [];
  let dirty = false;

  function lastAbove(elements) {
    let low = 0, high = elements.length;
    while (low < high) {
      const mid = Math.floor((low + high) / 2);
      if (elements[mid].getBoundingClientRect().top <= offset + 1) low = mid + 1;
      else high = mid;
    }
    return low - 1;
  }
  function progress(node, property, fraction) {
    const value = Math.max(0,Math.min(1,fraction));
    const token = value.toFixed(3);
    if (node.style.getPropertyValue(property) !== token) node.style.setProperty(property,token);
    return value;
  }
  function update() {
    dirty = false;
    if (!chapters.length) return;
    const firstTop = chapters[0].getBoundingClientRect().top;
    const reading = firstTop <= offset + 1;
    const room = Math.max(1,document.documentElement.clientHeight - offset);
    const railStart = offset + room * .70;
    const railSpan = room * .55;
    const headSpan = Math.min(144,room * .28);
    const railProgress = progress(rail,'--rail-progress',reducedMotion.matches ? Number(reading) : (railStart - firstTop) / railSpan);
    progress(head,'--head-progress',reducedMotion.matches ? Number(reading) : (offset + headSpan + 1 - firstTop) / headSpan);
    rail.classList.toggle('is-entering',railProgress > 0);
    rail.classList.toggle('is-reading',reading);
    head.classList.toggle('is-reading',reading);
    if (reading) button.setAttribute('aria-describedby',location.id);
    else button.removeAttribute('aria-describedby');
    // Enter with the first chapter already expanded so revealing the rail never rearranges its labels.
    const chapterIndex = reading ? lastAbove(chapters) : (railProgress > 0 ? 0 : -1);
    const current = chapters[chapterIndex];
    const section = current ? sections[chapterIndex][lastAbove(sections[chapterIndex])] : null;
    if (activeChapter === chapterIndex && activeSection === section) return;
    for (const anchor of currentLinks) {
      anchor.removeAttribute('aria-current');
      anchor.closest('.nav-chapter').classList.remove('is-current');
    }
    activeChapter = chapterIndex;
    activeSection = section;
    currentLinks = [];
    if (!current) return;
    location.textContent = current.querySelector('.cg-num').textContent + ' · ' + current.querySelector('h2').textContent;
    const chapterLinks = links.get(current.id);
    const sectionLinks = section ? links.get(section.id) : [];
    for (const anchor of chapterLinks) anchor.closest('.nav-chapter').classList.add('is-current');
    currentLinks = chapterLinks.concat(sectionLinks);
    for (const anchor of section ? sectionLinks : chapterLinks) anchor.setAttribute('aria-current', 'location');
    const activeLink = (section ? sectionLinks : chapterLinks).find(anchor => rail.contains(anchor));
    if (activeLink && rail.clientHeight && rail.scrollHeight > rail.clientHeight) {
      const bounds = rail.getBoundingClientRect();
      const item = activeLink.getBoundingClientRect();
      const inset = parseFloat(getComputedStyle(rail).scrollPaddingTop) || 0;
      if (item.top < bounds.top + inset) rail.scrollTop += item.top - bounds.top - inset;
      else if (item.bottom > bounds.bottom - inset) rail.scrollTop += item.bottom - bounds.bottom + inset;
    }
  }
  function schedule() {
    if (dirty) return;
    dirty = true;
    requestAnimationFrame(update);
  }
  function measure() {
    offset = Math.ceil(head.getBoundingClientRect().height / 24) * 24 + 24;
    document.documentElement.style.setProperty('--nav-offset', offset + 'px');
    schedule();
  }
  new ResizeObserver(measure).observe(head);
  window.addEventListener('scroll', schedule, { passive:true });
  window.addEventListener('resize', schedule);
  window.addEventListener('pageshow', measure);
  window.addEventListener('hashchange', schedule);
  reducedMotion.addEventListener('change', schedule);
  dialog.addEventListener('click', event => {
    if (event.target !== dialog) return;
    const bounds = dialog.getBoundingClientRect();
    if (event.clientX < bounds.left || event.clientX > bounds.right ||
        event.clientY < bounds.top || event.clientY > bounds.bottom) dialog.close();
  });
  measure();
})();
