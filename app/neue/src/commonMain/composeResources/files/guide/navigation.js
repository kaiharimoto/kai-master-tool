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
  // Text nodes within an inline card name or bold phrase may be part of one word. Table
  // cells, list items and other blocks need boundaries even in minified single-file guides.
  function searchableText(section) {
    const chunks = [];
    const blocks = /^(?:address|article|aside|br|dd|div|dl|dt|figcaption|figure|h[1-6]|li|ol|p|section|summary|table|td|text|th|tr|ul)$/;
    function visit(node) {
      if (node.nodeType === 3) { chunks.push(node.nodeValue); return; }
      if (node.nodeType !== 1 || /^(?:script|style|template)$/.test(node.localName)) return;
      const split = blocks.test(node.localName);
      if (/^(td|th)$/.test(node.localName) && node.previousElementSibling) chunks.push(' · ');
      if (split) chunks.push(' ');
      for (let child = node.firstChild; child; child = child.nextSibling) visit(child);
      if (split) chunks.push(' ');
    }
    visit(section);
    return chunks.join('').replace(/\s+/g, ' ').trim();
  }
  function excerpt(text, at, length) {
    // Finish a short word at the boundary. For long unbroken text keep the hit and a
    // bounded context, including both halves of any supplementary Unicode character.
    let start = Math.max(0, at - 20), end = Math.min(text.length, at + length + 48);
    const space = text.lastIndexOf(' ', start);
    if (start - space < 16) start = space + 1;
    const previous = text.lastIndexOf('. ', at);
    if (previous >= start && previous + 2 <= at) start = previous + 2;
    const next = text.indexOf(' ', end);
    if (next >= 0 && next - end < 16) end = next;
    else if (text.length - end < 16) end = text.length;
    if (/[\uDC00-\uDFFF]/.test(text.charAt(start))) start--;
    if (/[\uDC00-\uDFFF]/.test(text.charAt(end))) end++;
    return (start ? '…' : '') + text.slice(start, end).trim() + (end < text.length ? '…' : '');
  }
  let index;
  function buildIndex() {
    return Array.from(dialog.querySelectorAll('.nav-chapter'), (item, i) => {
      const article = chapters[i];
      const part = item.dataset.part || '';
      const title = fold(item.querySelector('a').textContent);
      const summary = fold(article.querySelector('.cg-summary')?.textContent || '');
      const rows = Array.from(item.querySelectorAll('.nav-sections li'), (row, j) => {
        const section = sections[i][j].closest('.cg-section');
        const text = searchableText(section);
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
        const snippet = document.createElement('span');
        snippet.className = 'passage-match';
        snippet.textContent = excerpt(text, at, word.length);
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
  const toolsActive = installReadingTools();
  const trackChapter = toolsActive ? makeChapterMeter(head, chapters, sections, schedule) : () => {};
  const bookmark = toolsActive ? makeReadingBookmark(chapters) : () => {};
  let offset = 72;
  let activeChapter = -1;
  let activeSection = null;
  let currentLinks = [];
  let dirty = false;

  // Only opt-in guides can offer a deck download. Reject a stale file, including changed copy counts.
  function installReadingTools() {
    const heading = document.querySelector('#cover-contents h2');
    const count = document.getElementById('main-count');
    const size = document.getElementById('deck-size');
    const title = document.getElementById('cover-title')?.textContent.trim();
    if (!heading || !chapters.length || !size || !title) return false;
    const css = getComputedStyle(size);
    if (css.getPropertyValue('--guide-reader').trim() !== 'progress') return false;
    document.body.setAttribute('data-reading-tools','');
    const list = document.querySelectorAll('#cover-contents li a');
    let previous = '';
    rail.querySelectorAll('.nav-chapter').forEach((row,i) => {
      const part = row.dataset.part;
      if (part && part !== previous && list[i]?.lastElementChild) {
        const label = document.createElement('small');
        label.textContent = part;
        list[i].lastElementChild.append(label);
      }
      previous = part;
    });
    const encoded = css.getPropertyValue('--guide-ydk').trim().replace(/^["']|["']$/g,'');
    if (!count || !/^[A-Za-z0-9+/]{12,4096}={0,2}$/.test(encoded)) return true;
    let ydk;
    try { ydk = atob(encoded).replace(/\r\n/g,'\n'); } catch { return true; }
    const match = /^(?:#created by [^\n]{1,80}\n)?#main\n((?:\d{1,10}\n)+)#extra\n((?:\d{1,10}\n)*)!side\n((?:\d{1,10}\n)*)$/.exec(ydk);
    if (!match) return true;
    // Use one grouped block, never the overview or a second copy of the list.
    const listBlock = document.querySelector('.reader-flow .cg-deck-row')?.parentElement;
    if (!listBlock) return true;
    const zones = [[],[],[]];
    for (const row of listBlock.querySelectorAll('.cg-deck-row')) {
      const name = row.querySelector('h4')?.firstChild?.textContent.trim();
      const i = name === 'Extra Deck' ? 1 : name === 'Side Deck' ? 2 : 0;
      for (const card of row.querySelectorAll('.cg-strip > .cg-mention[data-card-id]')) {
        zones[i].push(card.dataset.cardId);
      }
    }
    const same = zones.every((zone,i) => zone.sort().join(',') ===
      match[i+1].split('\n').filter(Boolean).sort().join(','));
    if (same && zones[0].length === Number(count.textContent)) {
      const deck = document.createElement('a');
      deck.download = title + '.ydk';
      deck.href = 'data:text/plain;base64,' + encoded;
      deck.textContent = 'Deck file ↓';
      const text = document.createElement('span');
      text.append(count,' Main');
      size.replaceChildren(text,deck);
    }
    return true;
  }

  // Use the same chapter and reading line as the sticky title and contents rail.
  function makeChapterMeter(head, chapters, sections, schedule) {
    const meter = document.createElement('div');
    meter.id = 'chapter-progress';
    meter.hidden = true;
    meter.setAttribute('role', 'progressbar');
    meter.setAttribute('aria-valuemin', '0');
    meter.setAttribute('aria-valuemax', '100');
    const fill = document.createElement('span');
    meter.append(fill);
    head.append(meter);

    let measured = -1;
    let length = 1;
    const layout = new ResizeObserver(() => { measured = -1; schedule(); });
    layout.observe(head);
    if (chapters.length) layout.observe(chapters[0].parentElement);
    layout.observe(document.body);
    for (const chapter of chapters) layout.observe(chapter);
    window.addEventListener('resize', () => { measured = -1; schedule(); });

    return (index, offset) => {
      if (index < 0) {
        if (!meter.hidden) meter.hidden = true;
        return;
      }
      const top = chapters[index].getBoundingClientRect().top;
      if (index !== measured) {
        const next = chapters[index + 1];
        // The final chapter ends when the bottom of the page reaches the viewport.
        const end = next ? next.getBoundingClientRect().top :
          offset + document.scrollingElement.scrollHeight - document.documentElement.clientHeight - scrollY;
        length = Math.max(1, end - top);
        const stops = [];
        for (const heading of sections[index].slice(1)) {
          const at = (heading.getBoundingClientRect().top - top) / length;
          if (at <= 0 || at >= 1) continue;
          const cut = document.createElement('i');
          cut.style.left = (at * 100) + '%';
          stops.push(cut);
        }
        meter.replaceChildren(fill, ...stops);
        meter.setAttribute('aria-label', 'Reading progress in ' + chapters[index].querySelector('h2').textContent);
        measured = index;
      }
      const fraction = Math.max(0, Math.min(1, (offset - top) / length));
      const percent = String(Math.round(fraction * 100));
      if (meter.getAttribute('aria-valuenow') !== percent) meter.setAttribute('aria-valuenow', percent);
      fill.style.transform = 'scaleX(' + fraction.toFixed(5) + ')';
      if (meter.hidden) meter.hidden = false;
    };
  }

  // The bookmark is independent of the temporary Back stack used by passage previews.
  function makeReadingBookmark(chapters) {
    const title = document.getElementById('cover-title');
    const h2 = document.querySelector('#cover-contents h2');
    if (!h2 || !title || !chapters.length) return () => {};
    const key = 'guide:reading:1:' + title.textContent.trim();
    const header = document.createElement('div');
    header.className = 'contents-heading';
    h2.before(header);
    header.append(h2);
    const link = document.createElement('a');
    link.id = 'continue-reading';
    link.append(document.createElement('span'));
    const phone = matchMedia('(max-width:840px)');
    const rows = new Map(Array.from(document.querySelectorAll('#cover-contents li > a[href^="#chapter-"]'),
      a => [a.hash.slice(1), a.parentElement]));
    const entries = new Map();
    const byChapter = [];
    for (const chapter of chapters) {
      // A lookup in Mastery should not replace the last position in the linear part.
      if (byChapter.length && chapter.querySelector('.guide-part')?.textContent.trim() === 'Mastery') break;
      const heading = chapter.querySelector('h2');
      const number = chapter.querySelector('.cg-num').textContent;
      const list = [];
      for (const block of chapter.querySelectorAll('h2[id], h3[id], .cg-block[id]')) {
        const section = block.closest('.cg-section')?.querySelector('h3[id]') || heading;
        const entry = {block, section, heading, number, row:rows.get(chapter.id)};
        list.push(entry);
        entries.set(block.id, entry);
      }
      byChapter.push(list);
    }
    let visible = null;
    let pending = null;
    let timer;
    function placeLink() {
      if (!visible) return;
      const {row, number, section} = visible;
      const destination = phone.matches && row ? row : header;
      if (link.parentElement !== destination) destination.append(link);
      link.querySelector('span').textContent = destination === header
        ? 'Continue · ' + number + ' ' + section.textContent.trim()
        : 'Continue';
    }
    phone.addEventListener('change', placeLink);
    function show(entry) {
      if (!entry || visible === entry) return;
      visible = entry;
      const {block, section, heading, number} = entry;
      link.setAttribute('href', '#' + block.id);
      link.setAttribute('aria-label', 'Continue reading chapter ' + number + ', ' + heading.textContent +
        (section === heading ? '' : ', ' + section.textContent));
      placeLink();
    }
    try {
      const saved = JSON.parse(localStorage.getItem(key));
      if (saved) show(entries.get(saved.block) || entries.get(saved.section) || entries.get(saved.heading));
    } catch {} // Private browsing may disable local storage. Same-page return still works.
    link.addEventListener('click', event => {
      if (!visible || event.defaultPrevented || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      visible.block.setAttribute('tabindex','-1');
    });
    function save() {
      clearTimeout(timer);
      const candidate = pending;
      pending = null;
      if (!candidate || document.querySelector('dialog[open]')) return;
      const {list, offset} = candidate;
      let best = -Infinity, entry = list[0];
      const wide = matchMedia('(min-width:841px)').matches;
      for (const row of list) {
        if (wide && row.block.hasAttribute('data-margin')) continue;
        const y = row.block.getBoundingClientRect().top;
        if (y <= offset + 4 && y >= best) { best = y; entry = row; }
      }
      if (!entry || visible === entry) return;
      show(entry);
      try {
        localStorage.setItem(key, JSON.stringify({
          block:entry.block.id, section:entry.section.id, heading:entry.heading.id
        }));
      } catch {}
    }
    window.addEventListener('pagehide',save);
    document.addEventListener('visibilitychange',() => { if (document.hidden) save(); });
    return (index, offset) => {
      clearTimeout(timer);
      pending = null;
      const list = byChapter[index];
      if (!list || document.querySelector('dialog[open]')) return;
      // Read geometry only once scrolling settles, or when leaving the page.
      pending = {list, offset};
      timer = setTimeout(save,450);
    };
  }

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
    trackChapter(reading ? chapterIndex : -1, offset);
    bookmark(reading ? chapterIndex : -1, offset);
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

(function installPassagePreview() {
  const reader = document.querySelector('.reader-flow > .cg-reader');
  const panel = document.getElementById('passage-preview');
  if (!reader || !panel.showModal) return;
  const body = document.getElementById('passage-body');
  const label = document.getElementById('passage-title');
  const close = document.getElementById('passage-close');
  const back = document.getElementById('passage-back');
  const resume = document.getElementById('passage-return');
  const selector = 'a[href^="#d-"]';
  const links = Array.from(reader.querySelectorAll(selector));
  for (const link of links) link.setAttribute('aria-haspopup', 'dialog');
  let current;
  const trail = [];

  function show(id, from, previous) {
    const target = document.getElementById(id);
    if (!target || !reader.contains(target)) return false;
    const chapter = target.closest('.cg-chapter');
    const section = target.closest('.cg-section');
    const source = section || chapter;
    if (!source) return false;
    current = {id, from};
    // Clone one passage only. Keep links and SVG uses pointing to the original guide.
    // Namespaced mention ids work with the card viewer without inflating its index.
    const copy = source.cloneNode(true);
    copy.removeAttribute('id');
    copy.removeAttribute('aria-labelledby');
    for (const el of copy.querySelectorAll('[id]')) el.id = 'peek-' + el.id;
    for (const el of copy.querySelectorAll('[data-margin]')) el.removeAttribute('data-margin');
    const page = document.createElement('div');
    page.className = reader.className;
    page.append(copy);
    body.replaceChildren(page);
    label.textContent = section && chapter ? chapter.querySelector('h2').textContent : 'Preview';
    back.hidden = !trail.length;
    if (!panel.open) panel.showModal();
    body.scrollTop = 0;
    const anchor = document.getElementById('peek-' + id);
    if (anchor && !anchor.matches('h2,h3')) {
      body.scrollTop = anchor.getBoundingClientRect().top - copy.getBoundingClientRect().top;
    }
    current.start = body.scrollTop;
    if (previous) {
      body.scrollTop = previous.y;
      const link = body.querySelectorAll(selector)[previous.link];
      (link || close).focus({preventScroll:true});
    } else {
      body.focus({preventScroll:true});
    }
    return true;
  }

  function inspect(event) {
    const link = event.target.closest(selector);
    if (!link || event.defaultPrevented || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const nested = panel.open;
    const from = nested ? current.from : links.indexOf(link);
    const lineTop = link.getBoundingClientRect().top;
    if (nested) trail.push({...current, y:body.scrollTop, link:Array.from(body.querySelectorAll(selector)).indexOf(link)});
    if (!show(link.getAttribute('href').slice(1), from)) {
      if (nested) trail.pop();
      return;
    }
    event.preventDefault();
    // Just one temporary history entry per detour, however many links it contains.
    try {
      if (!nested) {
        history.replaceState({...history.state, guideFocus:null, passageSource:from, lineTop}, '');
        history.pushState({passage:current}, '');
      } else if (history.state?.passage) history.replaceState({passage:current}, '');
    } catch {} // Some offline readers disallow history writes. Close and Continue still work.
  }
  reader.addEventListener('click', inspect);
  body.addEventListener('click', inspect);
  function hide() {
    if (panel.open) panel.close();
    body.replaceChildren();
    trail.length = 0;
    current = null;
  }
  function dismiss() {
    if (history.state?.passage) history.back();
    else {
      const origin = links[current.from];
      hide();
      origin.focus({preventScroll:true});
    }
  }
  close.addEventListener('click', dismiss);
  panel.addEventListener('cancel', event => { event.preventDefault(); dismiss(); });
  panel.addEventListener('click', event => {
    if (event.target === panel && event.clientX < panel.getBoundingClientRect().left) dismiss();
  });
  back.addEventListener('click', () => {
    const earlier = trail.pop();
    show(earlier.id, earlier.from, earlier);
    if (history.state?.passage) history.replaceState({passage:current}, '');
  });

  function returnLink(from) {
    const origin = links[from];
    resume.hidden = !origin;
    if (origin) resume.textContent = '← Back to ' + (origin.closest('.cg-chapter')?.querySelector('h2').textContent || 'passage');
  }
  resume.addEventListener('click', () => history.back());
  // The preview can have different line breaks. Find the first visible paragraph by its
  // containing block and ordinal, keeping an ordinary deep link to the block itself.
  function readingPosition() {
    const start = document.getElementById(current.id);
    if (Math.abs(body.scrollTop - current.start) < 8) return {target:start, id:start.id};
    const top = body.getBoundingClientRect().top + 8;
    for (const item of body.querySelectorAll('[id^="peek-d-"]')) {
      if (item.getBoundingClientRect().bottom <= top) continue;
      const block = document.getElementById(item.id.slice(5));
      if (!block) continue;
      const paragraphs = Array.from(item.querySelectorAll('p,li'));
      const index = paragraphs.findIndex(p => p.getBoundingClientRect().bottom > top);
      const target = index > 0 ? block.querySelectorAll('p,li')[index] : block;
      return {target, id:block.id};
    }
    return {target:start, id:start.id};
  }
  document.getElementById('passage-continue').addEventListener('click', () => {
    const {from} = current;
    const {target, id} = readingPosition();
    hide();
    const hash = '#' + encodeURIComponent(id).replaceAll('%2F', '/');
    if (history.state?.passage) {
      try {
        history.replaceState({passageReturn:from}, '', hash);
        returnLink(from);
      } catch { location.hash = hash; }
    } else location.hash = hash;
    target.tabIndex = -1;
    target.focus({preventScroll:true});
    target.scrollIntoView({block:'start'});
  });
  // A card's mention map can also lead out of a preview. Browser Back reopens it.
  panel.addEventListener('guide-mention', hide);
  window.addEventListener('popstate', ({state}) => {
    if (state?.passage) {
      if (!panel.open) show(state.passage.id, state.passage.from);
    } else {
      if (panel.open) hide();
      const origin = links[state?.passageSource];
      // A previously visited #chapter fragment can win over the browser's scroll
      // restoration *after* popstate. Restore the line relative to the viewport last.
      if (origin && !state.guideFocus && Number.isFinite(state.lineTop)) setTimeout(() => {
        if (panel.open || history.state?.guideFocus || history.state?.passageSource !== state.passageSource) return;
        origin.focus({preventScroll:true});
        const y = Math.min(state.lineTop, innerHeight - 48);
        window.scrollBy({top:origin.getBoundingClientRect().top - y, behavior:'instant'});
      }, 0);
    }
    returnLink(state?.passageReturn);
  });
  window.addEventListener('hashchange', () => returnLink(history.state?.passageReturn));
})();

/* Guide updates · begin */
(function installGuideUpdates() {
  // This is an opt-in, public link from a guide. A local preview, different domain
  // or untrusted link must never be promoted into the site's navigation.
  const head = document.querySelector('.running-head');
  const button = head?.querySelector('#nav-button');
  const link = Array.from(document.querySelectorAll('.cg-reader .cg-block .cg-links a')).find(a => {
    const label = a.cloneNode(true);
    label.querySelectorAll('[aria-hidden]').forEach(el => el.remove());
    return label.textContent.trim() === 'Guide updates' &&
      a.protocol === 'https:' && a.origin === window.location.origin &&
      a.pathname === '/updates/' && !a.search && !a.hash && !a.username && !a.password;
  });
  if (!link || !button || head.querySelector('.guide-updates')) return;
  const nav = document.createElement('a');
  nav.className = 'guide-updates';
  nav.href = '/updates/';
  nav.textContent = 'Updates';
  head.insertBefore(nav, button);
  const end = document.querySelector('.reader-end');
  if (end) {
    const other = nav.cloneNode(true);
    other.textContent = 'Guide updates';
    end.prepend(other);
  }
  // The edition is supplied by sites with a dated log. Mark only return visits.
  const edition = document.querySelector('meta[name="guide-edition"]')?.content;
  if (!edition) return;
  const key = 'guide:updates:last-seen';
  function refresh() {
    try {
      const seen = localStorage.getItem(key);
      if (!seen) localStorage.setItem(key, edition);
      const fresh = seen && seen !== edition && seen.slice(0,10) <= edition.slice(0,10);
      nav.toggleAttribute('data-new', !!fresh);
      nav.setAttribute('aria-label', fresh ? 'Updates, new entries' : 'Updates');
    } catch {} // Storage can be disabled. The link still works.
  }
  refresh();
  window.addEventListener('pageshow', refresh);
  window.addEventListener('storage', e => { if (e.key === key) refresh(); });
})();
/* Guide updates · end */
