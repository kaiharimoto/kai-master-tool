// Run :neue:jvmTest --tests '*GuideBrowserTest' --rerun from app/ first.
// Reuse the Lounge's Playwright via NODE_PATH. Set CHROMIUM_PATH to test a local browser.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { pathToFileURL } = require('node:url')
const { chromium } = require('playwright')

const root = path.join(__dirname, '../..')
const guide = pathToFileURL(path.join(root, 'app/neue/build/guide-browser/index.html')).href
const shots = path.join(root, 'shots/guide')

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

async function main() {
  fs.mkdirSync(shots, { recursive: true })
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
  try {
    await checkReadingBookmark(browser)
    await check(browser, 1920, 1080)
    await check(browser, 1440, 900)
    await check(browser, 390, 844)
  } finally {
    await browser.close()
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
