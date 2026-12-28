// Run :neue:jvmTest --tests '*GuideBrowserTest' --rerun from app/ first, or name a folder of the same pages with GUIDE_PAGES,
// as tools/guide/walk.sh does with the Rust app's.
// Reuse the Lounge's Playwright via NODE_PATH. Set CHROMIUM_PATH to test a local browser.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { pathToFileURL } = require('node:url')
const { chromium } = require('playwright')

const root = path.join(__dirname, '../..')
const guide = pathToFileURL(path.resolve(process.env.GUIDE_PAGES || path.join(root, 'app/neue/build/guide-browser'), 'index.html')).href
const shots = path.join(root, 'shots/guide')

async function checkUpdateNavigation(browser) {
  // Real exported markup, with a local mock host and no requests to a person's website.
  const original = fs.readFileSync(new URL(guide), 'utf8')
  const url = 'https://fixture.invalid/'
  const page = await browser.newPage({ viewport: { width: 320, height: 740 }, reducedMotion: 'reduce' })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  let html = original
  await page.route('https://**/*', route => route.request().url() === url
    ? route.fulfill({ contentType: 'text/html; charset=utf-8', body: html })
    : route.abort())
  const updates = page.locator('.running-head .guide-updates')
  await page.goto(url)
  assert.equal(await updates.count(), 0, 'no opt-in')
  const marker = '<div class="cg-block"'
  assert.ok(original.includes(marker))
  function withLink(address, label = 'Guide updates') {
    return original.replace(marker, '<div class="cg-block"><div class="cg-links"><a href="' +
      address + '" target="_blank" rel="noopener noreferrer">' + label +
      '<span aria-hidden="true"> →</span></a></div></div>' + marker)
  }
  for (html of [withLink('https://another.invalid/updates/'), withLink(url + 'updates/', 'News'),
    withLink(url + 'updates/?extra=1'), withLink(url + 'updates/other')]) {
    await page.goto(url)
    assert.equal(await updates.count(), 0, 'only the site’s own updates link may enter the header')
  }
  html = withLink(url + 'updates/')
  await page.goto(url)
  assert.equal(await updates.getAttribute('href'), '/updates/')
  assert.equal(await page.locator('.reader-end .guide-updates').count(), 1)
  assert.equal(await page.evaluate(() => localStorage.getItem('guide:updates:last-seen')), null)
  for (const width of [320, 390, 844, 1440]) {
    await page.setViewportSize({ width, height: 670 })
    await updates.click({ trial: true, timeout: 3000 })
    const rect = await updates.boundingBox()
    const contents = await page.locator('#nav-button').boundingBox()
    assert.ok(rect.height >= 44 && rect.x + rect.width <= contents.x, 'separate hit areas at ' + width)
    await page.locator('#nav-button').click()
    assert.ok(await page.locator('#contents').isVisible())
    await page.keyboard.press('Escape')
  }
  // Too narrow for three in a row (a phone's page at 200 %), it is at the end of the guide alone, and never over the words beside it.
  await page.setViewportSize({ width: 195, height: 400 })
  assert.equal(await updates.isVisible(), false, 'no room in the header')
  assert.ok(await page.locator('.reader-end .guide-updates').isVisible())
  // The way back from a reference keeps its room.
  for (const width of [195, 320]) {
    await page.setViewportSize({ width, height: 670 })
    const back = await page.locator('#passage-return').evaluate(el => {
      el.hidden = false
      el.textContent = '← Back to a chapter with a long name'
      const width = el.getBoundingClientRect().width
      el.hidden = true
      return width
    })
    assert.ok(back >= 48, 'the way back is ' + back + ' wide at ' + width)
  }
  await page.emulateMedia({ media: 'print' })
  assert.equal(await page.locator('.guide-updates:visible').count(), 0, 'nothing of it on paper')
  await page.emulateMedia({ media: 'screen' })
  // A page saved to a computer keeps the plain link and no more.
  const saved = path.join(fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'guide-')), 'guide.html')
  fs.writeFileSync(saved, html)
  await page.goto(pathToFileURL(saved).href)
  assert.equal(await page.locator('.guide-updates').count(), 0, 'a saved page')
  // A site with an edition: the first visit marks nothing, a later edition is marked, and nothing is said where nothing can be kept.
  const dated = edition => withLink(url + 'updates/').replace('</head>', '<meta name="guide-edition" content="' + edition + '"></head>')
  for (const [edition, marked] of [['2026-12-01/a', false], ['2026-12-01/a', false], ['2026-12-20/b', true]]) {
    html = dated(edition)
    await page.goto(url)
    assert.equal(await updates.evaluate(el => el.hasAttribute('data-new')), marked, edition)
  }
  await page.addInitScript(() => Object.defineProperty(window, 'localStorage', { get() { throw new Error('refused') } }))
  await page.goto(url)
  assert.equal(await updates.getAttribute('href'), '/updates/')
  assert.equal(await updates.evaluate(el => el.hasAttribute('data-new')), false)
  assert.deepEqual(errors, [])
  await page.close()
}

async function checkReadingBookmark(browser) {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 420 }, reducedMotion: 'reduce', offline: true,
  })
  page.setDefaultTimeout(10000)
  await page.goto(guide)
  await page.evaluate(() => document.fonts.ready)
  const resume = page.locator('#continue-reading')
  assert.ok(await resume.isHidden(), 'No bookmark before reading')
  // Keep the last chapter scrollable even in this short, two-chapter fixture.
  await page.addStyleTag({ content: '#chapter-2 { min-height: 900px }' })
  await page.locator('#chapter-2 .cg-block').first().evaluate(el =>
    window.scrollBy(0, el.getBoundingClientRect().top - 32))
  const progress = page.locator('#chapter-progress[role="progressbar"]')
  await progress.waitFor()
  await page.waitForFunction(() => {
    const value = Number(document.querySelector('#chapter-progress').getAttribute('aria-valuenow'))
    return value > 0 && value < 100
  })
  // Wait for the debounced write, then reopen at the cover without a URL fragment.
  await page.waitForFunction(() => Object.keys(localStorage).some(key =>
    key.startsWith('guide:reading:1:The comet guide') && localStorage.getItem(key)))
  await page.evaluate(() => window.scrollTo(0, 0))
  await page.reload()
  const desktop = page.locator('.contents-heading #continue-reading')
  await desktop.waitFor()
  const href = await desktop.getAttribute('href')
  assert.match(href, /^#d-/)
  assert.ok(await page.locator('#chapter-2 .cg-section h3, #chapter-2 .cg-block')
    .evaluateAll((nodes, hash) => nodes.some(el => '#' + el.id === hash), href))
  await desktop.click()
  await page.waitForFunction(hash => {
    const rect = document.getElementById(hash.slice(1)).getBoundingClientRect()
    return location.hash === hash && rect.bottom > 0 && rect.top < innerHeight
  }, href)
  await page.evaluate(() => window.scrollTo(0, 0))
  await page.setViewportSize({ width: 390, height: 844 })
  const inline = page.locator('#cover-contents li:has(a[href="#chapter-2"]) #continue-reading')
  for (const reload of [false, true]) {
    if (reload) await page.reload()
    await inline.waitFor()
    assert.equal(await resume.count(), 1)
    assert.equal(await inline.getAttribute('href'), href)
    assert.equal((await inline.innerText()).trim(), 'Continue')
  }
  await page.goto(new URL('matched.html', guide).href)
  const download = page.locator('#deck-size a[download]')
  assert.equal(await download.count(), 1)
  assert.equal(await download.getAttribute('download'), 'The comet guide.ydk')
  const hrefData = await download.getAttribute('href')
  assert.equal(Buffer.from(hrefData.split(',')[1], 'base64').toString(), '#main\n101\n101\n102\n#extra\n102\n!side\n101\n')
  await page.goto(new URL('stale.html', guide).href)
  assert.equal(await download.count(), 0, 'A changed Side Deck must retire the download')
  await page.close()
  console.log('Chapter progress, bookmark, resume and deck file checks passed')
}

async function checkReadingGrid(page, width) {
  const layout = await page.evaluate(() => {
    const one = selector => document.querySelector(selector)
    const rect = selector => one(selector).getBoundingClientRect().toJSON()
    const text = getComputedStyle(one('#chapter-1 .cg-block > p'))
    return {
      rail: rect('.guide-rail'), reader: rect('.cg-reader'), flow: rect('.reader-flow'),
      copy: rect('#chapter-1 .cg-block > p'), note: rect('#chapter-1 .cg-callout'),
      art: rect('#chapter-1 .cg-callout .cg-tile'),
      font: parseFloat(text.fontSize), leading: parseFloat(text.lineHeight),
      spacing: parseFloat(getComputedStyle(one('.cg-section')).marginTop),
      gutter: parseFloat(getComputedStyle(one('.reader-flow')).columnGap),
    }
  })
  const near = (actual, expected, name) =>
    assert.ok(Math.abs(actual - expected) < 1, name + ' at ' + width + 'px was ' + actual + ', expected ' + expected)
  const { rail, reader, flow, copy, note, art } = layout
  near(layout.font, 17, 'Body type')
  near(layout.leading, 17 * 1.55, 'Leading')
  near(layout.spacing, 54 * 1.58, 'Section spacing')
  if (width > 840) {
    near(rail.width, width * .2, 'Contents')
    near(layout.gutter, width * .02, 'Gutter')
    const start = rail.right + layout.gutter
    near(reader.left - start, flow.right - reader.right, 'Centred reading area')
    const side = Math.min(350, Math.max(155, width * .18))
    near(copy.width, Math.min(36 * 17, flow.right - start - side - layout.gutter), 'Text measure')
    near(note.left - copy.right, layout.gutter, 'Note gutter')
    near(note.top, copy.top, 'Note alignment')
    near(art.left, note.left, 'Card in the margin')
    near(art.height, art.width * 76 / 52, 'Full card proportions')
  } else {
    assert.equal(rail.width, 0)
    near(copy.width, Math.min(36 * 17, width * .9), 'Phone measure')
    near(note.left, copy.left, 'Inline note')
    near(note.width, copy.width, 'Inline note width')
    assert.ok(note.top >= copy.bottom, 'Phone note follows its passage')
    assert.ok(art.left >= copy.left && art.right <= copy.right, 'Phone artwork fits the reading column')
  }
}

async function checkIndex(page, width, fixed = false) {
  const cards = await page.locator('#cg-catalog').evaluate(el => JSON.parse(el.textContent))
  const blue = cards.find(card => card.name === 'aBC & the Blue Comet')
  const family = cards.find(card => card.name === 'Celestial')
  assert.ok(blue?.text && blue.details && blue.picture)
  assert.ok(family?.id < 0 && family.text && !family.picture)
  const mentions = card => page.locator((fixed ? '.lay:visible main ' : '.cg-reader ') +
    '.cg-mention[data-card-id="' + card.id + '"]')
  const hit = mentions(blue).first()
  const viewer = page.locator('#cg-card-viewer')
  const preview = page.locator('#cg-card-preview')
  const links = viewer.locator('.cg-references a')
  const mobile = width < 800
  const inBounds = el => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().bottom <= innerHeight + 1
  if (!mobile) {
    await hit.hover()
    await preview.waitFor()
    assert.equal(await preview.locator('.cg-profile-title').textContent(), blue.name)
    assert.equal(await preview.locator('.cg-profile-text').textContent(), blue.text)
    assert.equal(await preview.locator('.cg-profile-details').textContent(), blue.details)
    assert.equal(await preview.locator('svg use').getAttribute('href'), '#' + blue.picture)
    assert.ok(await preview.evaluate(inBounds))
    // Cross straight into the popup. It must never take over the hover from its name.
    const box = await preview.boundingBox()
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    assert.ok(await preview.isHidden(), 'Leaving a name must immediately dismiss its preview')
    assert.equal(await hit.getAttribute('aria-describedby'), null)
    await hit.hover()
    await preview.waitFor()
    await page.keyboard.press('Escape')
    await preview.waitFor({ state: 'hidden' })
    await hit.focus()
    await preview.waitFor()
    assert.equal(await hit.getAttribute('aria-describedby'), 'cg-card-preview')
    await hit.press('Enter')
  } else {
    await hit.tap()
  }
  await viewer.waitFor()
  assert.equal(await viewer.locator('#cg-card-title').textContent(), blue.name)
  assert.equal(await viewer.locator('.cg-profile-text').textContent(), blue.text)
  assert.ok(await viewer.evaluate(inBounds))
  assert.equal(await links.count(), await mentions(blue).count(), 'Count only the current layout')
  if (!fixed) {
    assert.equal(await links.count(), 3)
    assert.equal(await viewer.locator('.cg-ref-group').count(), 2)
    assert.deepEqual(await viewer.locator('.cg-ref-group h4').allTextContents(), ['The first decision', 'Cards to keep'])
    assert.match(await links.nth(1).textContent(), /× 2 This copy closes the turn/)
    assert.match(await links.last().textContent(), /Comet A/)
    await page.screenshot({ path: path.join(shots, 'index-' + width + '.png') })
  }
  if (mobile) await page.evaluate(() => history.back())
  else await page.keyboard.press('Escape')
  await viewer.waitFor({ state: 'hidden' })
  assert.ok(await hit.evaluate(el => el === document.activeElement), 'Restore focus to the original mention')
  if (fixed) return

  const tile = page.locator('.cg-cards .cg-tile').first()
  await tile.evaluate(el => el.scrollIntoView({ block: 'center' }))
  const start = await tile.evaluate(el => ({ y: scrollY, id: el.closest('.cg-mention').id }))
  if (mobile) await tile.tap()
  else await tile.click()
  await viewer.waitFor()
  const id = await mentions(blue).last().getAttribute('id')
  await links.last().click()
  await viewer.waitFor({ state: 'hidden' })
  await page.waitForFunction(id => {
    const rect = document.getElementById(id).getBoundingClientRect()
    return location.hash === '#' + id && document.activeElement.id === id && rect.top >= 0 && rect.bottom <= innerHeight
  }, id)
  await page.evaluate(() => history.back())
  await page.waitForFunction(({ y, id }) => Math.abs(scrollY - y) < 2 && document.activeElement.id === id, start)
  await mentions(family).first().click()
  await viewer.waitFor()
  assert.equal(await links.count(), 2)
  assert.equal(await viewer.locator('.cg-profile-type').textContent(), 'Archetype')
  assert.equal(await viewer.locator('.cg-profile-text').textContent(), family.text)
  assert.equal(await viewer.locator('svg').count(), 0)
  await viewer.locator('#cg-card-close').click()
  await viewer.waitFor({ state: 'hidden' })
}

async function checkPassages(page, width) {
  const origin = page.locator('#chapter-1 a[href="#d-card-choices"]')
  const panel = page.locator('#passage-preview')
  const viewer = page.locator('#cg-card-viewer')
  const mobile = width < 800
  const press = link => mobile ? link.tap() : link.click()
  const position = el => ({hash:location.hash, y:scrollY, top:el.getBoundingClientRect().top})
  // A reader often arrives from a chapter URL and then scrolls to a different paragraph.
  await page.evaluate(() => { location.hash = 'chapter-1' })
  await page.waitForFunction(() => location.hash === '#chapter-1')
  await origin.evaluate(el => el.scrollIntoView({block:'center'}))
  const start = await origin.evaluate(position)
  async function returned() {
    await panel.waitFor({state:'hidden'})
    await page.waitForFunction(y => Math.abs(scrollY - y) < 2, start.y)
    assert.deepEqual(await origin.evaluate(position), start, 'Resume the exact line and URL')
    await page.waitForFunction(el => document.activeElement === el, await origin.elementHandle())
  }
  await press(origin)
  await panel.waitFor()
  assert.deepEqual(await origin.evaluate(position), start, 'Opening a passage does not navigate')
  assert.equal(await panel.locator('.cg-heading h2').innerText(), 'Card choices')
  assert.ok(await page.evaluate(() => {
    const ids = Array.from(document.querySelectorAll('[id]'), el => el.id)
    return new Set(ids).size === ids.length
  }), 'A preview must not duplicate anchors or card ids')
  const bounds = await panel.boundingBox()
  assert.equal(bounds.x === 0, mobile, 'A full sheet on phones, a side pane on desktop')
  assert.ok(await panel.locator('#passage-body').evaluate(el => el.scrollWidth <= el.clientWidth))
  await page.screenshot({path:path.join(shots, 'passage-' + width + '.png')})
  const nested = panel.locator('a[href="#d-opening-turns/the-first-decision"]')
  await press(nested)
  assert.equal(await panel.locator('h3').innerText(), 'The first decision')
  await press(panel.locator('#passage-back'))
  assert.ok(await nested.evaluate(el => el === document.activeElement))
  const card = panel.locator('.cg-mention[data-card-id="101"]').first()
  if (!mobile) {
    await card.hover()
    await panel.locator('#cg-card-preview').waitFor()
  }
  await press(card)
  await viewer.waitFor()
  assert.equal(await viewer.locator('.cg-references a').count(), 3, 'Preview mentions do not multiply the card index')
  await page.keyboard.press('Escape')
  await viewer.waitFor({state:'hidden'})
  assert.ok(await card.evaluate(el => el === document.activeElement))
  if (mobile) await page.evaluate(() => history.back())
  else await page.keyboard.press('Escape')
  await returned()
  await press(origin)
  await press(panel.locator('#passage-close'))
  await returned()
  await press(origin)
  await press(panel.locator('#passage-continue'))
  await panel.waitFor({state:'hidden'})
  assert.equal(await page.evaluate(() => location.hash), '#d-card-choices')
  assert.ok(await page.locator('#d-card-choices').evaluate(el => el === document.activeElement))
  await press(page.locator('#passage-return'))
  await returned()
  // Fill a long block without adding artificial words to the export or the card index.
  await page.locator('#chapter-2 .cg-block').last().evaluate(el => {
    for (let i = 1; i <= 36; ++i) {
      const p = document.createElement('p')
      p.className = 'test-paragraph'
      p.textContent = 'Paragraph ' + i
      el.append(p)
    }
  })
  await press(origin)
  await panel.locator('.test-paragraph').nth(14).evaluate(el => el.scrollIntoView({block:'start'}))
  await press(panel.locator('#passage-continue'))
  await panel.waitFor({state:'hidden'})
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Paragraph 15')
  await page.evaluate(() => history.back())
  await returned()
  await page.locator('.test-paragraph').evaluateAll(nodes => nodes.forEach(el => el.remove()))
}

async function check(browser, width, height) {
  const page = await browser.newPage({
    viewport: { width, height }, deviceScaleFactor: 1, reducedMotion: 'reduce',
    isMobile: width < 800, hasTouch: width < 800, offline: true,
  })
  const errors = []
  page.setDefaultTimeout(10000)
  page.on('pageerror', error => errors.push(error.message))
  await page.goto(guide)
  await page.evaluate(() => document.fonts.ready)
  await checkReadingGrid(page, width)
  const shot = await page.screenshot({ fullPage: true, path: path.join(shots, width + '.png') })

  // A valid image definition or an empty SVG box alone does not prove a picture reached the reader.
  const result = await page.evaluate(async png => {
    const one = selector => document.querySelector(selector)
    const capture = new Image()
    capture.src = 'data:image/png;base64,' + png
    await capture.decode()
    const ctx = document.createElement('canvas').getContext('2d')
    function sample(selector) {
      const art = one('.cg-reader ' + selector + ' .cg-art')
      if (!art) throw Error('Missing card art in ' + selector)
      const box = art.getBoundingClientRect()
      if (box.width < 8 || box.height < 8) throw Error('Empty picture in ' + selector)
      const x = Math.floor(box.left + box.width / 2)
      const y = Math.floor(box.top + box.height / 2)
      ctx.drawImage(capture, x, y, 1, 1, 0, 0, 1, 1)
      return Array.from(ctx.getImageData(0, 0, 1, 1).data.slice(0, 3))
    }
    const fallback = one('.cg-cards > div:last-child')
    return {
      label: one('.cg-callout h4').innerText.trim(),
      subject: one('.cg-callout .subject').innerText.trim(),
      inline: one('.cg-card').innerText.trim(),
      missing: fallback.innerText.includes('Star Without Art') && !fallback.querySelector('.cg-art, img'),
      overflow: document.documentElement.scrollWidth > innerWidth,
      inlineColor: sample('.cg-card'),
      calloutColor: sample('.cg-callout'),
      noteColor: sample('.cg-cards'),
      contents: Array.from(document.querySelectorAll('#cover-contents a[href^="#chapter-"]'), link => link.hash),
      chapters: Array.from(document.querySelectorAll('.cg-chapter'), chapter => '#' + chapter.id),
    }
  }, shot.toString('base64'))
  assert.match(result.label, /^Note\b/)
  assert.equal(result.subject, 'X/Y, the Red Comet')
  assert.equal(result.inline, 'aBC & the Blue Comet')
  assert.ok(result.missing, 'Keep the missing card’s name without an empty tile')
  assert.ok(!result.overflow, 'The guide exceeds the viewport at ' + width)
  assert.deepEqual(result.inlineColor, [32, 96, 220])
  assert.deepEqual(result.noteColor, result.inlineColor)
  assert.deepEqual(result.calloutColor, [220, 72, 32])
  assert.deepEqual(result.contents, ['#chapter-1', '#chapter-2'])
  assert.deepEqual(result.chapters, result.contents)
  await page.locator('#nav-button').click()
  const query = page.locator('#passage-search')
  await query.fill('reward patience')
  assert.equal(await page.locator('#index-list .nav-chapter:visible').count(), 1)
  assert.match(await page.locator('#index-list .passage-match').innerText(), /reward patience/)
  await query.fill('no-such-passage')
  assert.equal(await page.locator('#passage-status').innerText(), 'No matching passages')
  await query.fill('')
  assert.equal(await page.locator('#index-list .nav-chapter:visible').count(), 2)
  await page.locator('#close-contents').click()
  await page.locator('#cover-contents a[href^="#chapter-"]').last().click()
  await page.waitForFunction(() => {
    const title = document.querySelector('#chapter-2 h2').getBoundingClientRect()
    return location.hash === '#chapter-2' && title.top >= 0 && title.bottom <= innerHeight
  })
  await checkPassages(page, width)
  await checkIndex(page, width)
  await page.goto(new URL('fixed.html', guide).href)
  await checkIndex(page, width, true)
  assert.deepEqual(errors, [])
  await page.close()
  console.log('Guide at ' + width + 'px passed labels, pixels, fallback, layout, navigation and card indexes')
}

async function checkDeck(page) {
  const deck = page.locator('.cg-deck-overview').first()
  await deck.waitFor()
  const result = await deck.evaluate(el => {
    const root = el.parentElement
    const cards = node => [...node.querySelectorAll('.cg-strip > .cg-mention')].map(c => c.dataset.cardId)
    const rows = [...root.querySelectorAll('.cg-deck-row')]
    const touching = [...root.querySelectorAll('.cg-strip')].every(strip => {
      const positions = [...strip.querySelectorAll('.cg-print,.cg-no-art')].map(card => card.getBoundingClientRect())
      return positions.every((box, i) => {
        if (box.width < 1 || box.height < 1 || Math.abs(box.height - box.width * 76 / 52) > 0.5) return false
        if (i === 0) return true
        const last = positions[i - 1]
        return Math.abs(last.top - box.top) < 0.5
          ? Math.abs(last.right - box.left) < 0.5 : Math.abs(last.bottom - box.top) < 0.5
      })
    })
    return {
      first: root.firstElementChild === el, zones: [...el.children].map(b => cards(b).length),
      groupSizes: rows.map(r => cards(r).length), touching,
      sameCards: JSON.stringify(cards(el).sort()) === JSON.stringify(rows.flatMap(cards).sort()),
      captions: rows.every(r => r.lastElementChild.matches('p.cg-deck-caption') && r.lastElementChild.innerText.trim()),
      fits: el.getBoundingClientRect().height < innerHeight && document.documentElement.scrollWidth <= innerWidth,
    }
  })
  assert.deepEqual(result.zones, [40, 15, 15])
  assert.deepEqual(result.groupSizes, [12, 12, 8, 8, 15, 15])
  for (const key of ['first', 'touching', 'sameCards', 'captions', 'fits']) assert.ok(result[key], key)
  const first = deck.locator('.cg-mention').first()
  const id = await first.getAttribute('data-card-id')
  const actual = await page.locator('.cg-mention[data-card-id="' + id + '"]:not(.cg-deck-overview *)').count()
  await first.click()
  await page.locator('#cg-card-viewer[open]').waitFor()
  assert.equal(await page.locator('#cg-card-viewer .cg-references a').count(), actual, 'Overview must not duplicate the index')
  await page.locator('#cg-card-close').click()
  await page.locator('#cg-card-viewer[open]').waitFor({ state: 'detached' })
}

async function checkFittedOverview(page) {
  const main = page.locator('.cg-deck-overview > div').first()
  assert.deepEqual((await main.locator('.cg-fit-tab').allInnerTexts()).sort(), ['Builder 0', 'Builder 1', 'Builder 2', 'Builder 3'])
  assert.equal(await page.locator('.cg-fit-zone').count(), 2, 'Main and Side have assignments, Extra does not')
  const tab = main.locator('.cg-fit-tab[title="Builder 0"] span')
  assert.equal(await tab.evaluate(el => getComputedStyle(el).backgroundColor), 'rgb(29, 95, 191)')
  const geometry = await main.evaluate(zone => {
    const boxes = [...zone.querySelectorAll('.cg-fit-cell')].map(el => {
      const rect = el.getBoundingClientRect()
      const print = el.querySelector('.cg-print').getBoundingClientRect()
      return { rect, print, id: Number(el.querySelector('.cg-mention').dataset.cardId) }
    })
    const tabs = [...zone.querySelectorAll('.cg-fit-tab')].map(el => el.getBoundingClientRect())
    const overlaps = (a,b) => Math.min(a.right,b.right) - Math.max(a.left,b.left) > .5 &&
      Math.min(a.bottom,b.bottom) - Math.max(a.top,b.top) > .5
    return {
      size: boxes.length, firstSet: boxes.filter(c => c.id <= 212).map(c => c.id),
      fit: boxes.every(({rect,print}, i) => Math.abs(print.width - rect.width) < .5 &&
        Math.abs(print.height - rect.height) < .5 && !tabs.some(t => overlaps(t,print)) &&
        boxes.every((b,j) => i === j || !overlaps(print,b.print))),
    }
  })
  assert.equal(geometry.size, 40)
  assert.ok(geometry.fit, 'No label or print may cover another card')
  assert.deepEqual(geometry.firstSet, Array.from({length:12}, (_,i) => 212-i), 'Keep the builder’s fitted copy order')
}

async function checkTableArt(browser, width) {
  const mobile = width < 800
  const page = await browser.newPage({
    viewport: { width, height: 844 }, isMobile: mobile, hasTouch: mobile, reducedMotion: 'reduce', offline: true,
  })
  page.setDefaultTimeout(10000)
  await page.goto(new URL('odds.html', guide).href)
  // A minified table must not make “36%Keep” into one word in a search result.
  const snippet = await page.locator('#passage-search').evaluate(input => {
    const type = value => {
      input.value = value
      input.dispatchEvent(new Event('input', { bubbles: true }))
    }
    type('follow-up')
    const text = document.querySelector('#contents .passage-match')?.textContent
    type('')
    return text
  })
  assert.ok(snippet?.includes('36% · Keep a follow-up.'), 'Preserve column boundaries in guide search: ' + snippet)
  await page.evaluate(() => document.fonts.ready)
  const prints = page.locator('#chapter-2 .cg-representative .cg-mention')
  assert.equal(await prints.count(), 2, 'No placeholder when representative art is unavailable')
  const feature = prints.first()
  const prose = page.locator('#chapter-2 p .cg-mention[data-card-id="201"]')
  assert.deepEqual(await prose.allTextContents(), ['Piece 0-0', 'First piece', 'Piece 0-0'])
  assert.deepEqual(await page.locator('#chapter-2 p .cg-inline').evaluateAll(nodes => nodes.map(el =>
    el.getBoundingClientRect().width > 0)), [false, true, true], 'Hide only the thumbnail matching the print in its own block')
  const destinations = await prose.evaluateAll(nodes => nodes.map(el => '#' + el.id))
  destinations.splice(2, 0, '#' + await prints.last().getAttribute('id'))
  async function checkMap() {
    await page.locator('#cg-card-viewer[open]').waitFor()
    assert.equal(await page.locator('#cg-card-title').textContent(), 'Piece 0-0')
    assert.deepEqual(await page.locator('#cg-card-viewer .cg-references a').evaluateAll(nodes => nodes.map(a => a.hash)),
      destinations, 'Keep each printed name, alias and independent print, without linking twice to the illustrated paragraph')
  }
  assert.ok(await feature.evaluate(el => {
    const box = el.querySelector('svg.cg-print').getBoundingClientRect()
    const block = el.closest('.cg-block').getBoundingClientRect()
    return box.width > 44 && Math.abs(box.height - box.width * 76 / 52) < 1 &&
      box.right <= block.right + .5 && box.bottom <= block.bottom + .5
  }), 'A complete signature print fits beside its introduction at ' + width + 'px')
  for (const target of [feature, prose.first()]) {
    if (mobile) await target.tap()
    else await target.click()
    await checkMap()
    await page.locator('#cg-card-close').click()
    await page.locator('#cg-card-viewer').waitFor({ state: 'hidden' })
  }
  const tables = page.locator('.cg-reader .cg-table-wrap table')
  const art = tables.first().locator('tbody tr:first-child td:first-child .cg-table-art')
  assert.equal(await tables.count(), 2)
  assert.equal(await art.count(), 1)
  assert.equal(await tables.locator('.cg-table-art').count(), 1, 'Skip unconfigured rows, missing art and plain tables')
  assert.equal(await tables.locator('.cg-no-art').count(), 0)
  const cells = table => table.locator('tbody td').evaluateAll(nodes => nodes.map(el => el.innerText.trim()))
  assert.deepEqual(await cells(tables.first()), await cells(tables.last()), 'Preserve table text with or without art')
  const layout = await tables.evaluateAll(nodes => nodes.map(table => ({
    display: getComputedStyle(table).display,
    row: getComputedStyle(table.tBodies[0].rows[0]).display,
    fits: table.parentElement.scrollWidth <= table.parentElement.clientWidth && document.documentElement.scrollWidth <= innerWidth,
  })))
  for (const item of layout) {
    assert.equal(item.display, mobile ? 'block' : 'table')
    assert.equal(item.row, mobile ? 'block' : 'table-row')
    assert.ok(item.fits, 'Table exceeds the reading column at ' + width + 'px')
  }
  if (mobile) {
    const hits = art.locator('.cg-mention')
    assert.deepEqual(await hits.evaluateAll(nodes => nodes.map(el => Number(el.dataset.cardId))), [201, 202, 203, 204, 205])
    assert.ok(await hits.evaluateAll(nodes => nodes.every(el => {
      const svg = el.querySelector('svg.cg-print')
      const box = svg.getBoundingClientRect()
      const cell = el.closest('td').getBoundingClientRect()
      return box.width > 0 && Math.abs(box.height - box.width * 76 / 52) < 1 &&
        box.left >= cell.left - .5 && box.right <= cell.right + .5 &&
        document.getElementById(svg.querySelector('use').getAttribute('href').slice(1))
    })), 'Show complete card prints within the first cell at ' + width + 'px')
    await hits.first().tap()
    await checkMap()
  } else {
    assert.equal(await art.evaluate(el => getComputedStyle(el).display), 'none')
    assert.equal(await tables.locator('.cg-print:visible').count(), 0)
  }
  await page.close()
}

async function main() {
  fs.mkdirSync(shots, { recursive: true })
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
  try {
    await checkUpdateNavigation(browser)
    await checkReadingBookmark(browser)
    await check(browser, 1920, 1080)
    await check(browser, 1440, 900)
    await check(browser, 390, 844)
    for (const width of [320, 390, 1440]) {
      const page = await browser.newPage({ viewport: { width, height: 844 } })
      await page.goto(new URL('deck.html', guide).href)
      await checkDeck(page)
      assert.equal(await page.locator('.cg-deck-overview .cg-no-art').count(), 1)
      assert.equal(await page.locator('.cg-deck-row .cg-no-art').count(), 1)
      assert.equal(await page.locator('.cg-fit-tab').count(), 0, 'Guide roles alone must not create builder groups')
      await page.goto(new URL('grouped.html', guide).href)
      await checkDeck(page)
      await checkFittedOverview(page)
      await page.close()
    }
    for (const width of [320, 390, 799, 800, 1440]) await checkTableArt(browser, width)
  } finally {
    await browser.close()
  }
}
if (require.main === module) main().catch(error => { console.error(error); process.exitCode = 1 })
module.exports = { checkDeck }
