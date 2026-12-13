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
      contents: Array.from(document.querySelectorAll('#cover-contents a'), link => link.hash),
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
  await page.locator('#cover-contents a').last().click()
  await page.waitForFunction(() => {
    const title = document.querySelector('#chapter-2 h2').getBoundingClientRect()
    return location.hash === '#chapter-2' && title.top >= 0 && title.bottom <= innerHeight
  })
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
    await check(browser, 1440, 900)
    await check(browser, 390, 844)
  } finally {
    await browser.close()
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
