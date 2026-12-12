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
  await page.locator('#cover-contents a').last().click()
  await page.waitForFunction(() => {
    const title = document.querySelector('#chapter-2 h2').getBoundingClientRect()
    return location.hash === '#chapter-2' && title.top >= 0 && title.bottom <= innerHeight
  })
  assert.deepEqual(errors, [])
  await page.close()
  console.log('Guide at ' + width + 'px passed labels, card pixels, fallback, layout and navigation')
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
