// A guide's pages opened as a reader opens them: from a file, in each browser there is, at a desk and on a phone upright and on
// its side, light and dark, with motion reduced and not. Every fault is a line beginning FAILED; docs/guide/FORMAT.md §13 says
// what is asked. Usage: node walk.js [--prove] <folder of pages> <folder for pictures> [browser ...]
// With --prove the pages are spoilt one way at a time, and the walk passes when it notices every one.
const fs = require('fs')
const os = require('os')
const path = require('path')
const { execFileSync } = require('child_process')
const { pathToFileURL } = require('url')
const playwright = require('playwright')

const proving = process.argv.includes('--prove')
const [folder, shots, ...browsers] = process.argv.slice(2).filter(word => word !== '--prove')
const FRAMES = [
  { name: 'desk', width: 1440, height: 900 },
  { name: 'wide', width: 1760, height: 1000 },
  { name: 'phone', width: 360, height: 780, touch: true },
  { name: 'lying', width: 780, height: 360, touch: true },
]
const MOODS = ['light', 'dark'].flatMap(scheme => ['no-preference', 'reduce'].map(motion => ({ scheme, motion })))
let faults = 0
let asked = 0
const heard = []

function check(where, ok, words) {
  asked++
  if (ok) return true
  faults++
  heard.push(words)
  if (!proving) console.log(`FAILED ${where}: ${words}`)
  return false
}

/** A step of the walk. What it throws is a fault of that step, and the walk goes on. */
async function step(where, work) {
  try {
    await work()
  } catch (e) {
    check(where, false, String(e.message || e).split('\n').slice(0, 2).join(' '))
  }
}

/** Chromium rounding each letter's width to a whole pixel, as it does on many a screen: a drawn line has to hold there too (B894). */
const start = kind => playwright[kind].launch(kind === 'chromium' ? { args: ['--font-render-hinting=full'] } : {})

/** Run in the page before its own scripts: what its policy refuses, in it and in the frame its artwork runs in. */
function listen() {
  addEventListener('securitypolicyviolation', e => console.error(`policy: ${e.violatedDirective} refused ${e.blockedURI}`))
}

async function open(browser, kind, file, frame, mood) {
  const where = `${kind} ${path.basename(file, '.html')} ${frame.name} ${mood.scheme}${mood.motion === 'reduce' ? ' still' : ''}`
  const context = await browser.newContext({
    viewport: { width: frame.width, height: frame.height },
    hasTouch: !!frame.touch,
    // Firefox cannot stand in for a phone's browser: there it is a narrow window with a finger.
    ...(frame.touch && kind !== 'firefox' ? { isMobile: true } : {}),
    colorScheme: mood.scheme,
    reducedMotion: mood.motion,
  })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const outside = []
  const said = []
  page.on('request', r => { if (!/^(file|data|blob|about):/.test(r.url())) outside.push(r.url()) })
  // Firefox remarks on how a cover's artwork is put in its frame, whole at once (component.js, `mount`). Nothing is lost by it.
  const meant = /An unbalanced tree was written using document\.write/
  page.on('console', m => { if (/error|warning/.test(m.type()) && !meant.test(m.text())) said.push(m.text()) })
  page.on('pageerror', e => said.push(String(e)))
  await context.route(/^https?:/, r => r.abort())
  await page.addInitScript(listen)
  await page.goto(pathToFileURL(file).href)
  await page.evaluate(() => document.fonts.ready)
  const close = async () => {
    check(where, outside.length === 0, `asked the network ${outside.length} times: ${outside.slice(0, 3).join(', ')}`)
    check(where, said.length === 0, `the console: ${[...new Set(said)].slice(0, 3).join(' | ')}`)
    await context.close()
  }
  return { page, where, frame, mood, close, kind }
}

/** Everything read off the page's own boxes. */
function measured() {
  const out = { wide: null, over: [], cut: [], raw: [], beyond: [], links: [], pictures: [], paper: '' }
  const root = document.scrollingElement
  if (root.scrollWidth > document.documentElement.clientWidth) out.wide = `${root.scrollWidth} in ${document.documentElement.clientWidth}`
  out.paper = [getComputedStyle(document.documentElement).backgroundColor, getComputedStyle(document.body).backgroundColor, getComputedStyle(document.body).color].join(' ')
  const seen = el => el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
  const lines = []
  const drawn = new Set()
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const el = node.parentElement
    if (!node.nodeValue.trim() || el.closest('script,style,title,desc,defs,.skip') || !seen(el)) continue
    if (/\[\[|\]\]|\*\*/.test(node.nodeValue)) out.raw.push(node.nodeValue.trim().slice(0, 60))
    // What stays in its place while the page goes by under it lies over the page's words on purpose: that, and nothing else, is let off.
    let held = false
    for (let up = el; up; up = up.parentElement) if (/sticky|fixed/.test(getComputedStyle(up).position)) held = true
    // Said to a screen reader alone: a table's heads where its rows are blocks.
    let told = false
    for (let up = el; up; up = up.parentElement) if (up.clientWidth <= 1 && /absolute/.test(getComputedStyle(up).position) && !up.closest('svg')) told = true
    if (told) continue
    let boxes
    if (el.closest('svg')) {
      // A drawing's line is one, whatever names stand in it.
      const line = el.closest('text') || el
      if (drawn.has(line)) continue
      drawn.add(line)
      boxes = [line.getBoundingClientRect()]
    }
    else {
      const range = document.createRange()
      range.selectNodeContents(node)
      boxes = [...range.getClientRects()]
    }
    for (const b of boxes) {
      if (b.width < 1 || b.height < 1) continue
      // The letters stand within the middle of a line's box, whatever its leading.
      const size = parseFloat(getComputedStyle(el).fontSize) || b.height
      const scaled = el.closest('svg') ? b.height * .7 : Math.min(b.height, size * .8)
      const middle = (b.top + b.bottom) / 2
      const line = { words: node.nodeValue.trim().slice(0, 40), left: b.left, right: b.right, top: middle - scaled / 2, bottom: middle + scaled / 2, node }
      if (!held) lines.push(line)
      if (b.right > document.documentElement.clientWidth + 1 || b.left < -1) {
        let rolled = false
        for (let up = el; up; up = up.parentElement) if (/auto|scroll/.test(getComputedStyle(up).overflowX) && up.scrollWidth > up.clientWidth && up !== root) rolled = true
        if (!rolled) out.beyond.push(line.words)
      }
      for (let up = el; up && up !== document.body; up = up.parentElement) {
        const style = getComputedStyle(up)
        if (!/hidden|clip/.test(style.overflowX + style.overflowY)) continue
        const box = up.getBoundingClientRect()
        // A name shortened with its dots, and whole in its title, is shortened on purpose, as the builder's tab is.
        if (style.textOverflow === 'ellipsis' && up.closest('[title]')?.title === up.textContent.trim()) break
        // Nor can a print of 22 to 37 px in a deck's overview hold the longest name where it has no picture (B892): what it is
        // told as holds it, a press opens it, and the rows under the overview have to say it whole.
        if (up.matches('.cg-deck-overview .cg-no-art') && up.closest('.cg-mention[aria-label]')?.getAttribute('aria-label') === node.nodeValue.trim()) {
          line.bottom = Math.min(line.bottom, box.bottom)
          line.right = Math.min(line.right, box.right)
          break
        }
        if (b.left < box.left - 1.5 || b.right > box.right + 1.5 || line.top < box.top - 1.5 || line.bottom > box.bottom + 1.5) out.cut.push(line.words)
        break
      }
    }
  }
  // What a screen reader is told instead of the words, or a pointer that rests.
  for (const el of document.querySelectorAll('[aria-label],[title],[alt]')) {
    for (const key of ['aria-label', 'title', 'alt']) if (/\[\[|\]\]|\*\*/.test(el.getAttribute(key) || '')) out.raw.push(`${key} ${el.getAttribute(key)}`.slice(0, 60))
  }
  lines.sort((a, b) => a.top - b.top)
  for (let i = 0; i < lines.length; i++) {
    for (let j = i + 1; j < lines.length && lines[j].top < lines[i].bottom; j++) {
      const [a, b] = [lines[i], lines[j]]
      const across = Math.min(a.right, b.right) - Math.max(a.left, b.left)
      const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
      if (a.node !== b.node && across > 2 && down > 2) out.over.push(`"${a.words}" on "${b.words}"`)
    }
  }
  // Every place a link names: on the page, and to be seen (a page of three layouts has it in the layout that is showing).
  const place = id => {
    const bare = id.replace(/^[dw]-/, '')
    return [id, bare, 'd-' + bare, 'w-' + bare].map(i => document.getElementById(i)).find(el => el && (el.checkVisibility() || el.closest('details,dialog')))
  }
  for (const a of document.querySelectorAll('a[href]')) {
    const href = a.getAttribute('href')
    if (!a.checkVisibility()) continue
    if (href.startsWith('#')) { if (!place(decodeURIComponent(href.slice(1)))) out.links.push(href) }
    else if (!/^(https:|data:text\/plain)/.test(href)) out.links.push(href)
  }
  for (const m of document.querySelectorAll('.cg-mention[data-card-id]')) {
    if (!m.getAttribute('role') && !/^(a|button)$/i.test(m.localName)) out.links.push('a mention with no role: ' + m.textContent)
  }
  for (const key of ['over', 'cut', 'raw', 'beyond', 'links']) out[key] = [...new Set(out[key])]
  return out
}

/** Every picture the page carries, decoded; and those shown, of a size to be seen. */
async function decoded() {
  const bad = []
  const all = new Set()
  for (const i of document.images) all.add(i.src)
  for (const i of document.querySelectorAll('svg image')) all.add(i.getAttribute('href') || i.getAttributeNS('http://www.w3.org/1999/xlink', 'href'))
  for (const source of all) {
    const picture = new Image()
    picture.src = source
    await picture.decode().catch(() => bad.push(String(source).slice(0, 60)))
  }
  for (const use of document.querySelectorAll('svg use')) {
    const id = (use.getAttribute('href') || '').slice(1)
    if (!document.getElementById(id)) bad.push('a drawing of nothing: ' + id)
  }
  return { bad, count: all.size }
}

async function look(at) {
  const { page, where } = at
  await step(where, async () => {
    const m = await page.evaluate(measured)
    check(where, !m.wide, `scrolls sideways, ${m.wide}`)
    for (const [key, words] of [['over', 'words overlap'], ['cut', 'words are cut'], ['raw', 'the writer\'s own marks are read'], ['beyond', 'words are past the edge'], ['links', 'links lead nowhere']]) {
      check(where, m[key].length === 0, `${words} (${m[key].length}): ${m[key].slice(0, 4).join(', ')}`)
    }
    // The page is paper in either scheme: black on white, whatever the system says.
    check(where, /rgb\(0, 0, 0\)$/.test(m.paper) && /rgb\(255, 255, 255\)/.test(m.paper), `the paper and the ink are ${m.paper}`)
    const pictures = await page.evaluate(decoded)
    check(where, pictures.bad.length === 0, `pictures that do not come: ${pictures.bad.slice(0, 3).join(', ')}`)
  })
}

/** Whether what `selector` finds stands in the window. */
const inSight = (page, id) => page.waitForFunction(id => {
  const bare = id.replace(/^[dw]-/, '')
  const el = [id, bare, 'd-' + bare, 'w-' + bare].map(i => document.getElementById(i)).find(e => e && e.checkVisibility())
  if (!el) return false
  const r = el.getBoundingClientRect()
  const end = scrollY + innerHeight >= document.scrollingElement.scrollHeight - 2
  return r.bottom > 0 && r.top < innerHeight * (end ? 1 : .75) && (r.top > -4 || r.height > innerHeight)
}, id, { timeout: 4000 })

/** What the page does for a scroll it does on the next frame: two later, its bars are the ones a reader sees. */
const drawn = page => page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))))

const press = (at, target) => at.frame.touch ? target.tap() : target.click()

/** The contents: each row goes to its chapter or section, however it is pressed. */
async function contents(at) {
  const { page, where } = at
  const home = await page.locator('#nav-button').count() > 0
  const button = home ? page.locator('#nav-button') : page.locator('.tocb:visible').first()
  const panel = home ? page.locator('#contents') : page.locator('.toc:visible')
  const row = home ? '#index-list a' : '.toc:visible a'
  const show = async () => {
    // The ordinary page's opener is its running title, which comes once a chapter is under way.
    if (!home) {
      const short = await page.evaluate(() => {
        const c = [...document.querySelectorAll('.chapter .opener')].find(e => e.checkVisibility())
        scrollTo(0, c.getBoundingClientRect().bottom + scrollY + 40)
        return c.getBoundingClientRect().bottom > 0
      })
      // All of it stands in the window: no title ever runs along, and the contents are on the page.
      if (short) return false
    }
    if (!home) await drawn(page)
    if (!home) await page.waitForFunction(() => [...document.querySelectorAll('.head.on .tocb')].some(b => b.checkVisibility({ visibilityProperty: true })))
    await press(at, home ? button : page.locator('.head.on .tocb:visible').first())
    await panel.first().waitFor()
    return true
  }
  await step(`${where} contents`, async () => {
    if (!await show()) return
    const hrefs = await page.locator(row).evaluateAll(all => all.map(a => a.getAttribute('href')))
    check(`${where} contents`, hrefs.length > 1, 'has no rows')
    for (let i = 0; i < hrefs.length; i++) {
      await step(`${where} contents ${hrefs[i]}`, async () => {
        if (!await panel.first().isVisible().catch(() => false)) await show()
        await press(at, page.locator(row).nth(i))
        await panel.first().waitFor({ state: 'hidden' })
        await inSight(page, decodeURIComponent(hrefs[i].slice(1)))
        await drawn(page)
        const named = await page.evaluate(() => [...document.querySelectorAll('.head.on .bar')]
          .filter(e => e.checkVisibility() && e.getBoundingClientRect().bottom > 0)
          .map(e => ({ words: e.innerText.replace(/\s+/g, ' '), read: e.closest('.chapter').getBoundingClientRect().bottom > 0 })))
        const old = named.filter(bar => !bar.read)
        check(`${where} contents ${hrefs[i]}`, !old.length, `the bar names the chapter before: ${old.map(bar => bar.words)}`)
      })
    }
    await show()
    await page.keyboard.press('Escape')
    await panel.first().waitFor({ state: 'hidden' })
    await show()
    await press(at, home ? page.locator('#close-contents') : page.locator('.toc:visible .x'))
    await panel.first().waitFor({ state: 'hidden' })
    // By the keyboard alone.
    const opener = home ? button : page.locator('.head.on .tocb:visible').first()
    await opener.focus()
    await page.keyboard.press('Enter')
    await panel.first().waitFor()
    await page.locator(row).last().focus()
    await page.keyboard.press('Enter')
    await panel.first().waitFor({ state: 'hidden' })
    await inSight(page, decodeURIComponent(hrefs.at(-1).slice(1)))
  })
  const front = page.locator('#cover-contents a[href^="#"]:visible, main .contents a[href^="#"]:visible')
  for (let i = 0; i < await front.count(); i++) {
    const href = await front.nth(i).getAttribute('href')
    if (await front.nth(i).getAttribute('id') === 'continue-reading') continue
    await step(`${where} cover ${href}`, async () => {
      await press(at, front.nth(i))
      await inSight(page, decodeURIComponent(href.slice(1)))
    })
  }
}

/** The links in the words. On a home they open the passage over the page, and close again. */
async function passages(at) {
  const { page, where } = at
  const own = page.locator('.cg-reader a[href^="#"]:visible, main figure a[href^="#"]:visible, main p a[href^="#"]:visible')
  const all = await own.evaluateAll(links => links.map((a, i) => [i, a.getAttribute('href'), !a.closest('.cg-references,.guide-rail,.contents') && !a.matches('.cg-mention')]))
  const seen = new Set()
  for (const [i, href, asks] of all) {
    if (!asks || seen.has(href)) continue
    seen.add(href)
    await step(`${where} link ${href}`, async () => {
      const link = own.nth(i)
      const ways = seen.size === 1 ? ['press', 'key'] : ['press']
      for (const way of ways) {
        if (way === 'key') { await link.focus(); await page.keyboard.press('Enter') } else await press(at, link)
        if (!href.startsWith('#d-') || !await page.locator('#passage-preview').count()) { await inSight(page, decodeURIComponent(href.slice(1))); continue }
        const panel = page.locator('#passage-preview[open]')
        await panel.waitFor()
        await page.locator('#passage-body *').first().waitFor()
        if (way === 'key') await page.keyboard.press('Escape')
        else await press(at, page.locator('#passage-close'))
        await panel.waitFor({ state: 'detached' })
      }
    })
  }
  return seen.size
}

/** Every card named: it opens as itself, and every mention listed under it is where it says. */
async function cards(at) {
  const { page, where } = at
  const names = await page.evaluate(() => Object.fromEntries(JSON.parse(document.getElementById('cg-catalog')?.textContent || '[]').map(c => [c.id, c.name])))
  // A table's art is the phone's alone.
  const elsewhere = new Set(await page.locator('.cg-table-art .cg-mention').evaluateAll(all => all.filter(el => !el.checkVisibility()).map(el => el.dataset.cardId)))
  // The rows of a deck lie over one another only while they glide; here they are still.
  const shown = await page.locator('.cg-mention[data-card-id]').evaluateAll(all => all.map((el, i) => [i, el.dataset.cardId, el.checkVisibility({ visibilityProperty: true }) && el.getBoundingClientRect().width > 0 && !el.closest('dialog')]))
  check(`${where} cards`, shown.length > 0, 'no card is named')
  const viewer = page.locator('#cg-card-viewer[open]')
  const tried = new Set()
  for (const [i, id, seen] of shown) {
    if (!names[id]) check(`${where} cards`, false, `a card the index does not know: ${id}`)
    if (!seen || tried.has(id)) continue
    tried.add(id)
    await step(`${where} card ${names[id]}`, async () => {
      const card = page.locator('.cg-mention[data-card-id]').nth(i)
      if (tried.size % 2) await press(at, card)
      else { await card.focus(); await page.keyboard.press('Enter') }
      await viewer.waitFor()
      check(`${where} card ${names[id]}`, await page.locator('#cg-card-title').innerText() === names[id], 'opened as another')
      const wide = await page.locator('#cg-card-viewer').evaluate(d => d.scrollWidth > d.clientWidth)
      check(`${where} card ${names[id]}`, !wide, 'its window scrolls sideways')
      if (tried.size <= 3) {
        const mentions = page.locator('.cg-references a')
        const to = await mentions.count()
        // The index leaves out a table's small art and the overview, whose cards the words name.
        const words = await page.locator(`.cg-mention[data-card-id="${id}"]:not(.cg-table-art *,.cg-deck-overview *,dialog *)`).count()
        check(`${where} card ${names[id]}`, to > 0 || !words, 'no mention is listed')
        if (to) {
          const href = await mentions.last().getAttribute('href')
          await press(at, mentions.last())
          await viewer.waitFor({ state: 'detached' })
          await inSight(page, decodeURIComponent(href.slice(1)))
          return
        }
      }
      if (tried.size % 2) await press(at, page.locator('#cg-card-close'))
      else await page.keyboard.press('Escape')
      await viewer.waitFor({ state: 'detached' })
    })
    if (await viewer.count()) await page.keyboard.press('Escape')
  }
  const missed = Object.keys(names).filter(id => !tried.has(id) && !elsewhere.has(id))
  // A card the index knows is one the page shows somewhere: an archetype too.
  check(`${where} cards`, missed.length === 0, `in the index and nowhere on the page: ${missed.map(id => names[id]).slice(0, 4).join(', ')}`)
  if (!at.frame.touch) await step(`${where} card's preview`, async () => {
    const first = page.locator('.cg-mention[data-card-id]').nth(shown.find(s => s[2])[0])
    await page.mouse.move(1, 1)
    await first.hover()
    await page.locator('#cg-card-preview:not([hidden])').waitFor()
    await page.mouse.move(1, 1)
    await page.locator('#cg-card-preview').waitFor({ state: 'hidden' })
  })
}

/** What folds, by a press and by a key. */
async function folds(at) {
  const { page, where } = at
  const all = page.locator('summary:visible')
  for (let i = 0; i < await all.count(); i++) {
    await step(`${where} fold ${i + 1}`, async () => {
      const fold = all.nth(i)
      const open = () => fold.evaluate(s => s.parentElement.open)
      const was = await open()
      await press(at, fold)
      check(`${where} fold ${i + 1}`, await open() !== was, 'a press does nothing')
      await fold.focus()
      await page.keyboard.press('Enter')
      check(`${where} fold ${i + 1}`, await open() === was, 'Enter does nothing')
    })
  }
}

/** The cover's place-holder: it beats while the artwork is owed, never with motion reduced, and is gone when it has come. */
async function pulse(at) {
  const { page, where, mood } = at
  const state = () => page.evaluate(() => {
    const frame = document.getElementById('guide-component')
    const before = getComputedStyle(frame.parentElement, '::before')
    return {
      painted: frame.hasAttribute('data-art-painted'), display: before.display,
      beats: document.getAnimations().filter(a => a.animationName === 'guide-cover-pulse' && a.playState === 'running').length,
    }
  })
  await step(`${where} pulse`, async () => {
    const early = await state()
    if (!early.painted) check(`${where} pulse`, early.display !== 'none' && early.beats === (mood.motion === 'reduce' ? 0 : 1), `before the picture: ${JSON.stringify(early)}`)
    else check(`${where} pulse`, false, 'the picture was there before anything could be seen')
    await page.locator('#guide-component[data-art-painted]').waitFor()
    const late = await state()
    // WebKit goes on listing the animation of a pseudo-element that is no longer drawn, so what is asked is whether it is drawn.
    check(`${where} pulse`, late.display === 'none', `after the picture: ${JSON.stringify(late)}`)
  })
}

/** Whether two pictures show the same, point by point: the browser may write one picture as two different files. */
async function samePicture(browser, one, other) {
  if (one.equals(other)) return true
  const page = await browser.newPage()
  const same = await page.evaluate(async files => {
    const points = await Promise.all(files.map(async file => {
      const picture = new Image()
      picture.src = 'data:image/png;base64,' + file
      await picture.decode()
      const canvas = document.createElement('canvas')
      ;[canvas.width, canvas.height] = [picture.width, picture.height]
      const pen = canvas.getContext('2d')
      pen.drawImage(picture, 0, 0)
      return [picture.width, ...pen.getImageData(0, 0, picture.width, picture.height).data]
    }))
    return points[0].length === points[1].length && points[0].every((point, i) => point === points[1][i])
  }, [one, other].map(file => file.toString('base64')))
  await page.close()
  return same
}

/** The page on paper: every chapter and section, and the last words of each. */
async function print(at, file) {
  const { page, where } = at
  await step(`${where} print`, async () => {
    const said = await page.evaluate(() => {
      const visible = el => el.checkVisibility()
      const words = el => (el?.textContent || '').trim()
      const home = [...document.querySelectorAll('.cg-chapter')]
      const chapters = home.length ? home : [...document.querySelectorAll('.lay .chapter')].filter(visible)
      return chapters.map(c => {
        const title = words(c.querySelector('h2')) || c.dataset.title || ''
        const texts = [...c.querySelectorAll('p,li,td,text,h3')].filter(visible).map(words).filter(w => /\w{3}/.test(w) && w.length < 200)
        return { title, first: texts[0] || '', last: texts.at(-1) || '' }
      })
    })
    const pdf = path.join(shots, `${path.basename(file, '.html')}.pdf`)
    await page.pdf({ path: pdf, format: 'A4' })
    const squash = s => s.normalize('NFKC').replace(/[\s\u00ad\u2010-\u2015-]+/g, '').toLowerCase()
    const text = squash(execFileSync('pdftotext', ['-raw', pdf, '-'], { encoding: 'utf8', maxBuffer: 1 << 26 }))
    check(`${where} print`, said.length > 0, 'no chapter to look for')
    for (const c of said) for (const [part, words] of Object.entries(c)) check(`${where} print`, words && text.includes(squash(words)), `the ${part} of "${c.title}" is not on paper: "${words.slice(0, 60)}"`)
  })
}

async function walk(kind) {
  let browser
  try {
    browser = await start(kind)
  } catch (e) {
    if (browsers.length) check(kind, false, `does not start: ${String(e.message).split('\n')[0]}`)
    else console.log(`${kind} is not here, and was not walked`)
    return false
  }
  for (const name of fs.readdirSync(folder).filter(n => n.endsWith('.html')).sort()) {
    const file = path.join(folder, name)
    const begun = Date.now()
    for (const frame of FRAMES) {
      const tops = {}
      for (const mood of MOODS) {
        const at = await open(browser, kind, file, frame, mood)
        const art = await at.page.locator('#guide-component').count()
        if (art) await pulse(at)
        await look(at)
        // What the cover painted is on the screen a frame after it says so.
        if (art) await at.page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))))
        const top = await at.page.screenshot()
        // The page does not follow the system into the dark: it is the same picture.
        tops[mood.scheme + mood.motion] = top
        if (mood.scheme === 'dark') check(at.where, await samePicture(browser, top, tops['light' + mood.motion]), 'looks otherwise than in the light')
        if (mood.scheme === 'light') fs.writeFileSync(path.join(shots, `${kind}-${path.basename(name, '.html')}-${frame.name}${mood.motion === 'reduce' ? '-still' : ''}.png`), top)
        await at.close()
      }
      for (const [act, mood] of [[contents, MOODS[0]], [passages, MOODS[1]], [cards, MOODS[0]], [folds, MOODS[0]]]) {
        const at = await open(browser, kind, file, frame, mood)
        if (act !== contents || await at.page.locator('#nav-button, .tocb').count()) await act(at)
        await at.close()
      }
    }
    if (kind === 'chromium') {
      const at = await open(browser, kind, file, FRAMES[0], MOODS[0])
      await print(at, file)
      await at.close()
    }
    console.log(`${kind} ${name}: ${Math.round((Date.now() - begun) / 1000)} s, ${faults} faults so far`)
  }
  await browser.close()
  return true
}

/** What a page can have wrong, each with the step that has to notice it, what it says and the page it is put in, the home's by habit. */
const SPOILT = [
  ['a picture from elsewhere', look, /asked the network|refused/, h => h.replace('</main>', '<img src="https://pictures.invalid/a.png"></main>')],
  ['what the policy forbids', look, /policy/, h => h.replace('</main>', '<object data="data:text/plain,a"></object></main>')],
  ['a script that throws', look, /console/, h => h.replace('</body>', '<script>throw new Error("spoilt")</script></body>')],
  ['a page too wide', look, /sideways/, h => h.replace('</main>', '<div style="width:3000px">wide</div></main>')],
  ['words on words', look, /overlap/, h => h.replace('</main>', '<p style="height:0">Some first words</p><p>And others over them</p></main>')],
  ['words cut short', look, /are cut/, h => h.replace('</main>', '<p style="width:40px;overflow:hidden;white-space:nowrap">Words with no room</p></main>')],
  ['words cut in the title that stays', look, /are cut/, h => h.replace('<p>Player’s guide</p>', '<p style="position:sticky;top:0;width:40px;overflow:hidden;white-space:nowrap">Player’s guide</p>')],
  ['words past the edge in what stays', look, /past the edge/, h => h.replace('</main>', '<p style="position:fixed;top:0;left:-60px">Some words that stay</p></main>')],
  ['a name cut short whose title is another', look, /are cut/, h => h.replace('</main>', '<p title="Somebody else" style="width:40px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">A name with no room</p></main>')],
  ['brackets in what a screen reader is told', look, /own marks/, h => h.replace('</main>', '<p aria-label="See [[Somebody]]">See them</p></main>')],
  ['a home whose contents are hidden', contents, /Timeout/, h => h.replace('</head>', '<style>#nav-button{display:none}</style></head>')],
  ['a link to nothing', look, /lead nowhere/, h => h.replace('</main>', '<a href="#not-there">There</a></main>')],
  ['brackets left in the words', look, /own marks/, h => h.replace('</main>', '<p>See [[Somebody]]</p></main>')],
  ['a picture that is none', look, /do not come/, h => h.replace('</main>', '<img src="data:image/png;base64,AAAA"></main>')],
  ['a page that is dark', look, /the paper/, h => h.replace('</head>', '<style>body{color:#eee;background:#111}</style></head>')],
  ['contents that do not close', contents, /hidden|Timeout/, h => h.replace(/contentsDialog\.close\(\)/g, '0')],
  ['a link that is not followed', passages, /Timeout/, h => h.replace("reader.addEventListener('click', inspect)", "reader.addEventListener('click', e => e.preventDefault())")],
  ['a card that opens as another', cards, /as another/, h => h.replace("element(full ? 'h2' : 'p', 'cg-profile-title', card.name)", "element(full ? 'h2' : 'p', 'cg-profile-title', 'Somebody')")],
  ['a card deaf to the keyboard', cards, /Timeout/, h => h.replaceAll("event.key === 'Enter' || event.key === ' '", 'false')],
  ['a fold that stays shut', folds, /does nothing/, h => h.replace('</body>', '<script>for (const s of document.querySelectorAll("summary")) s.addEventListener("click", e => e.preventDefault())</script></body>')],
  ['a pulse that ignores the reader', pulse, /before the picture/, h => h.replaceAll('prefers-reduced-motion:no-preference', 'min-width:1px')],
  ['a pulse that goes on', pulse, /after the picture|Timeout/, h => h.replace('[data-art-painted])::before { display:none }', '[data-never])::before { display:none }')],
  ['a bar that stays past its chapter', contents, /names the chapter before/, h => h.replace('&&p[2].getBoundingClientRect().bottom>0', ''), 'app-fixed.html'],
  ['a chapter not printed', print, /not on paper/, h => h.replace('</head>', '<style>@media print{.cg-chapter:last-of-type{display:none}}</style></head>')],
]

/** Each fault put into a copy of the app's own page with a home, and the step that ought to notice it. */
async function prove() {
  const browser = await start(browsers[0] || 'chromium')
  let missed = 0
  // Chromium alone makes a print.
  const asks = SPOILT.filter(([, act]) => act !== print || !browsers[0] || browsers[0] === 'chromium')
  for (const [name, act, says, spoil, of = 'app-home.html'] of asks) {
    const whole = fs.readFileSync(path.join(folder, of), 'utf8')
    const html = spoil(whole)
    const file = path.join(shots, 'spoilt.html')
    fs.writeFileSync(file, html)
    heard.length = 0
    const at = await open(browser, browsers[0] || 'chromium', file, FRAMES[0], { scheme: 'light', motion: act === pulse && /ignores/.test(name) ? 'reduce' : 'no-preference' })
    at.page.setDefaultTimeout(2500)
    await act(at, file)
    await at.close()
    const noticed = html !== whole && heard.some(words => says.test(words))
    if (!noticed) missed++
    console.log(`${noticed ? 'noticed' : 'FAILED to notice'} ${name}${noticed ? '' : `: ${html === whole ? 'the page is as it was' : heard.slice(0, 2).join(' | ')}`}`)
  }
  await browser.close()
  console.log(`${asks.length - missed} of ${asks.length} faults noticed${asks.length < SPOILT.length ? '; a chapter not printed was not tried, since this browser makes no print' : ''}`)
  process.exitCode = missed ? 1 : 0
}

(async () => {
  fs.mkdirSync(shots, { recursive: true })
  if (proving) return prove()
  const walked = []
  for (const kind of browsers.length ? browsers : ['chromium', 'firefox', 'webkit']) if (await walk(kind)) walked.push(kind)
  if (!walked.length) check('the walk', false, 'no browser is here')
  console.log(`${asked} things asked in ${walked.join(', ')} on ${os.platform()}, ${faults} faults`)
  process.exitCode = faults ? 1 : 0
})()
