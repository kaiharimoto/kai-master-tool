(function installCardIndex() {
  const data = document.getElementById('cg-catalog');
  if (!data) return;
  const entries = new Map(JSON.parse(data.textContent).map(card => [String(card.id), {card, hits: []}]));
  const selector = ':is(.cg-reader,#landing,.lay main) .cg-mention[data-card-id]';
  const entry = hit => entries.get(hit.dataset.cardId);
  for (const hit of document.querySelectorAll(selector)) {
    const record = entry(hit);
    if (!record || hit.closest('.head,.contents,.toc,#cover-contents,[hidden]')) continue;
    hit.setAttribute('aria-haspopup', 'dialog');
    if (hit.closest('.cg-deck-overview,.cg-table-art')) continue;
    // Prefer the actual words (including aliases) over a second link to their illustration.
    // An independent print remains a destination, even if another block names the card.
    if (hit.closest('.cg-representative')) {
      const prose = hit.closest('.cg-block')?.querySelectorAll(
        ':scope > :is(h4,p,ul,ol) .cg-mention[data-card-id="' + record.card.id + '"]'
      );
      if (prose?.length) {
        for (const name of prose) {
          const icon = name.querySelector('.cg-inline');
          if (icon) icon.style.display = 'none';
        }
        continue;
      }
    }
    record.hits.push(hit);
  }
  // Fixed guides carry multiple drawings of the same passages. Index only the one on screen.
  const layouts = Array.from(document.querySelectorAll('.lay'));
  const currentLayout = () => layouts.find(el => getComputedStyle(el).display !== 'none');
  const visibleHits = hits => {
    const lay = currentLayout();
    return lay ? hits.filter(hit => lay.contains(hit)) : hits;
  };

  function element(tag, style, text) {
    const el = document.createElement(tag);
    if (style) el.className = style;
    if (text) el.textContent = text;
    return el;
  }

  const preview = element('aside');
  preview.id = 'cg-card-preview';
  preview.setAttribute('role', 'tooltip');
  preview.hidden = true;
  const viewer = element('dialog');
  viewer.id = 'cg-card-viewer';
  viewer.setAttribute('aria-labelledby', 'cg-card-title');
  const close = element('button', '', 'Close');
  close.id = 'cg-card-close';
  close.autofocus = true;
  const heading = element('header', 'dialog-head');
  const kind = element('span');
  heading.append(kind, close);
  const layout = element('div', 'cg-index-layout');
  viewer.append(heading, layout);
  document.body.append(preview, viewer);

  function profile(card, full) {
    const block = element('div', 'cg-profile');
    const title = element(full ? 'h2' : 'p', 'cg-profile-title', card.name);
    if (full) title.id = 'cg-card-title';
    const info = element('div', 'cg-profile-info');
    info.append(title);
    if (card.type) info.append(element('p', 'cg-profile-type', card.type));
    if (card.details) info.append(element('p', 'cg-profile-details', card.details));
    // The printed face is a local reference to the same pixels the guide crops for its marks.
    const source = card.picture && document.getElementById(card.picture);
    if (source && source.localName === 'image') {
      const ns = 'http://www.w3.org/2000/svg';
      const picture = document.createElementNS(ns, 'svg');
      picture.setAttribute('viewBox', '0 0 1 1');
      picture.setAttribute('preserveAspectRatio', 'none');
      picture.setAttribute('aria-hidden', 'true');
      const use = document.createElementNS(ns, 'use');
      use.setAttribute('href', '#' + source.id);
      picture.append(use);
      block.append(picture);
    }
    block.append(info);
    if (card.text) block.append(element('p', 'cg-profile-text', card.text));
    return block;
  }

  // Read the words around this particular mention, including a card note's explanation.
  // Keep the original spelling of aliases and distinguish two mentions in the same paragraph.
  function excerpt(hit, name) {
    const row = hit.closest('.cg-cards > div,.cg-callout,tr,li,p,.cg-block,h2,h3,figure') || hit.parentElement;
    const range = document.createRange();
    range.selectNodeContents(row);
    range.setEndBefore(hit);
    const words = text => text.replace(/\s+/g, ' ').trim();
    function passage() {
      // Range.toString() would run the end of a table cell, card quantity or SVG line
      // into the next word. Put back the space the layout had supplied.
      const fragment = range.cloneContents();
      for (const block of fragment.querySelectorAll('p,dt,dd,th,td,h4,text')) block.after(' ');
      return words(fragment.textContent);
    }
    const before = passage();
    range.selectNodeContents(row);
    range.setStartAfter(hit);
    const after = passage();
    const snippet = element('span');
    const left = before.length <= 64 ? before : '…' + before.slice(-64).replace(/^\S+\s/, ' ');
    const right = after.length <= 112 ? after : after.slice(0, 112).replace(/\s\S*$/, '') + '…';
    if (left) snippet.append(left + ' ');
    snippet.append(element('strong', '', words(hit.textContent) || name));
    if (right) snippet.append((/^[,.:;!?)]/.test(right) ? '' : ' ') + right);
    return snippet;
  }

  function references({card, hits: allHits}) {
    const hits = visibleHits(allHits);
    const list = element('nav', 'cg-references');
    list.setAttribute('aria-label', 'Mentions in this guide');
    list.append(element('h2', '', hits.length + (hits.length === 1 ? ' mention' : ' mentions')));
    let chapter, section, group, links;
    hits.forEach((hit, i) => {
      const ch = hit.closest('.cg-chapter,.chapter,#landing,.lay .cover,.cg-back,.lay .back');
      const sec = hit.closest('.cg-section,.lay article');
      if (chapter !== ch) {
        chapter = ch;
        section = undefined;
        const cover = ch?.matches('#landing,.cover');
        const fixed = ch?.matches('.chapter');
        const number = fixed ? Array.from(ch.parentElement.querySelectorAll('.chapter')).indexOf(ch) + 1 : null;
        const n = number ? String(number).padStart(2, '0') : ch?.querySelector('.cg-num')?.textContent || '';
        const title = cover ? 'Cover' : ch?.dataset.title || ch?.querySelector('h2')?.textContent || 'Guide';
        group = element('section', 'cg-ref-group');
        const head = element('h3');
        head.append(element('span', '', n), element('span', '', title));
        group.append(head);
        list.append(group);
      }
      if (section !== sec) {
        section = sec;
        const label = sec?.dataset.title || sec?.querySelector('h3')?.textContent;
        if (label) group.append(element('h4', '', label));
        links = element('ol');
        group.append(links);
      }
      const link = element('a');
      link.href = '#' + hit.id;
      link.append(element('span', 'cg-ref-num', String(i + 1).padStart(2, '0')), excerpt(hit, card.name));
      const li = element('li');
      li.append(link);
      links.append(li);
    });
    return list;
  }

  let shown, timer, trigger, activeLayout;
  function hide() {
    clearTimeout(timer);
    if (shown) shown.removeAttribute('aria-describedby');
    shown = null;
    preview.hidden = true;
  }
  function peek(hit, anchor) {
    hide();
    if (viewer.open || !entry(hit)) return;
    // A tooltip outside the active modal is inert and painted behind its backdrop.
    const surface = hit.closest('#passage-preview') || document.body;
    if (preview.parentNode !== surface) surface.append(preview);
    shown = hit;
    hit.setAttribute('aria-describedby', preview.id);
    preview.replaceChildren(profile(entry(hit).card, false));
    preview.hidden = false;
    preview.scrollTop = 0;
    const pad = 16;
    const width = preview.offsetWidth;
    const space = innerHeight - 2 * pad;
    const roomLeft = anchor.left - width - pad;
    const roomRight = innerWidth - anchor.right - width - pad;
    // Prefer the open margin beside the column. On a narrow screen use the larger vertical gap.
    const beside = Math.max(roomLeft, roomRight) >= pad;
    const above = anchor.top > innerHeight - anchor.bottom;
    const height = beside ? space : Math.max(80, (above ? anchor.top : innerHeight - anchor.bottom) - 2 * pad);
    preview.style.maxHeight = height + 'px';
    const x = roomLeft >= roomRight ? roomLeft : anchor.right + pad;
    const y = beside ? anchor.top - 24 : above ? anchor.top - preview.offsetHeight - pad : anchor.bottom + pad;
    preview.style.left = Math.max(pad, Math.min(x, innerWidth - width - pad)) + 'px';
    preview.style.top = Math.max(pad, Math.min(y, innerHeight - preview.offsetHeight - pad)) + 'px';
  }

  // Keep a short profile beside a long list. A tall one scrolls to its last line before it sticks.
  const measure = new ResizeObserver(([box]) => {
    layout.style.setProperty('--profile-height', box.contentRect.height + 'px');
  });
  function open(hit, push) {
    if (viewer.open || !entry(hit)) return;
    hide();
    trigger = hit;
    activeLayout = currentLayout();
    const item = entry(hit);
    kind.textContent = item.card.id < 0 ? 'Archetype index' : 'Card index';
    layout.replaceChildren(profile(item.card, true), references(item));
    viewer.showModal();
    measure.observe(layout.firstElementChild);
    viewer.scrollTop = 0;
    if (push) {
      // Some offline readers disallow history writes. The dialog still works there.
      try {
        history.replaceState({...history.state, guideFocus: hit.id}, '');
        history.pushState({guideCard:hit.id, passage:history.state?.passage}, '');
      } catch {}
    }
  }

  function restore(target) {
    measure.disconnect();
    if (viewer.open) viewer.close();
    if (layouts.length && !currentLayout()?.contains(target)) {
      const hits = entry(target).hits;
      const original = target.closest('.lay');
      const ordinal = hits.filter(el => original.contains(el)).indexOf(target);
      const visible = visibleHits(hits);
      target = visible[ordinal] || visible[0] || target;
    }
    target.focus({preventScroll: true});
    trigger = null;
    hide();
  }
  function dismiss() {
    if (history.state?.guideCard === trigger?.id && trigger) history.back();
    else if (trigger) restore(trigger);
  }
  window.addEventListener('popstate', event => {
    const hit = event.state?.guideCard ? document.getElementById(event.state.guideCard) : null;
    const focus = event.state?.guideFocus ? document.getElementById(event.state.guideFocus) : null;
    // The browser finishes restoring the previous fragment's focus after popstate.
    setTimeout(() => {
      if (trigger) restore(trigger);
      else if (focus?.matches(selector)) restore(focus);
      if (hit?.matches(selector)) open(hit, false);
    }, 0);
  });
  close.addEventListener('click', dismiss);
  viewer.addEventListener('cancel', event => { event.preventDefault(); dismiss(); });
  viewer.addEventListener('click', event => {
    const link = event.target.closest('.cg-references a');
    if (link) {
      event.preventDefault();
      const target = document.getElementById(link.hash.slice(1));
      if (!target) return;
      // Replace the open dialog with the new reading position. Back returns to the original passage.
      try { history.replaceState({guideFocus: target.id}, '', link.hash); } catch { location.hash = link.hash; }
      for (let node = target.parentElement; node; node = node.parentElement) {
        if (node.localName === 'details') node.open = true;
      }
      const pane = trigger.closest('#passage-preview');
      restore(target);
      if (pane) {
        pane.dispatchEvent(new Event('guide-mention'));
        target.focus({preventScroll:true});
      }
      target.scrollIntoView({block: 'center'});
    } else if (event.target === viewer) {
      const box = viewer.getBoundingClientRect();
      if (event.clientX < box.left || event.clientX > box.right ||
          event.clientY < box.top || event.clientY > box.bottom) dismiss();
    }
  });

  document.addEventListener('click', event => {
    const hit = event.target.closest(selector);
    if (hit && !window.getSelection()?.toString()) {
      event.preventDefault();
      open(hit, true);
    }
  });
  document.addEventListener('keydown', event => {
    const hit = event.target.closest(selector);
    if (hit && !event.repeat && (event.key === 'Enter' || event.key === ' ')) {
      event.preventDefault();
      open(hit, true);
    }
  });
  document.addEventListener('focusin', event => {
    const hit = event.target.closest(selector);
    if (!trigger && hit?.matches(':focus-visible')) {
      hide();
      timer = setTimeout(() => {
        if (hit.matches(':focus-visible')) peek(hit, hit.getBoundingClientRect());
      }, 0);
    }
  });
  document.addEventListener('focusout', hide);
  document.addEventListener('pointerover', event => {
    const hit = event.target.closest(selector);
    if (!hit || event.pointerType === 'touch' || hit.contains(event.relatedTarget)) return;
    hide();
    const anchor = event.target.closest('.cg-art') || hit;
    timer = setTimeout(() => {
      if (hit.matches(':hover')) peek(hit, anchor.getBoundingClientRect());
    }, 120);
  });
  document.addEventListener('pointerout', event => {
    const hit = event.target.closest(selector);
    if (!hit || hit.contains(event.relatedTarget)) return;
    hide();
  });
  document.addEventListener('pointercancel', hide);
  document.addEventListener('keydown', event => { if (event.key === 'Escape') hide(); });
  window.addEventListener('blur', hide);
  window.addEventListener('scroll', () => { if (shown) hide(); }, {passive:true, capture:true});
  window.addEventListener('resize', () => {
    hide();
    if (trigger && layouts.length && currentLayout() !== activeLayout) {
      activeLayout = currentLayout();
      const item = entry(trigger);
      layout.querySelector('.cg-references').replaceWith(references(item));
      close.focus({preventScroll:true});
    }
  });
})();
