// Use the same Playwright and CHROMIUM_PATH as guide.cjs. No personal artwork required.
const { chromium } = require('playwright')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const runtime = fs.readFileSync(path.join(__dirname,
  '../../app/neue/src/commonMain/composeResources/files/guide/component.js'), 'utf8')
const observeMotion = `<script>
  const motion = matchMedia('(prefers-reduced-motion: reduce)')
  const sync = () => { document.documentElement.dataset.reduced = motion.matches }
  motion.addEventListener('change', sync)
  sync()
</script>`
const html = '<button id="art" onclick="parent.postMessage({type: \'guide-tap\', x: .5}, \'*\')">Start</button>' + observeMotion
const effect = observeMotion + `<p id="status"></p><script>
  window.GuideMotion = {
    tap(x) {
      const count = GuideFX.getCount()+1
      const status = document.querySelector('#status')
      status.textContent = count + '/' + x
      status.dataset.atTap = document.documentElement.dataset.reduced
      if (count === 2) GuideFX.modal(true)
    },
    close() { GuideFX.modal(false); GuideFX.idle() }
  }
  GuideFX.ready()
</script>`
const files = { 'viewport/index.html': 'data:text/html;base64,' + Buffer.from(effect).toString('base64') }

async function test(browser, phone) {
  const viewport = phone ? {width:390,height:844} : {width:1440,height:900}
  const page = await browser.newPage({viewport, isMobile:phone, hasTouch:phone})
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  const press = locator => phone ? locator.tap() : locator.click()
  const art = page.frameLocator('#guide-component').locator('#art')
  const fx = page.locator('#guide-viewport')
  const status = page.frameLocator('#guide-viewport').locator('#status')
  const close = page.locator('#guide-viewport-close')
  await page.route('https://guide.test/', route => route.fulfill({
    contentType:'text/html',
    body:'<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1">' +
      '<div id="cover"><header class="running-head"></header>' +
      '<iframe id="guide-component" width="120" height="100" style="border:none" sandbox="allow-scripts"></iframe>' +
      '<a id="chapter" href="#test">Chapter</a></div>'
  }))
  const open = async files => {
    await page.goto('https://guide.test/')
    await page.addScriptTag({content:runtime})
    await page.evaluate(data => window.openArtwork(data), {html,files,finish:{}})
    await art.waitFor()
  }
  await open({})
  await press(art)
  assert.equal(await fx.count(),0)
  await open(files)
  await page.evaluate(() => window.postMessage({type:'guide-tap',x:.5},'*'))
  await press(art)
  await status.filter({hasText:'1/68'}).waitFor()
  assert.equal(await fx.getAttribute('sandbox'),'allow-scripts')
  assert.equal(await fx.evaluate(f=>getComputedStyle(f).pointerEvents),'none')
  assert.deepEqual(await fx.boundingBox(),{x:0,y:0,...viewport})
  await press(page.locator('#chapter'))
  assert.equal(await page.evaluate(()=>location.hash),'#test')
  await open(files)
  await press(art)
  await close.waitFor()
  assert.equal(await page.locator('#cover').evaluate(c=>c.inert),true)
  await page.mouse.click(100,190)
  await status.filter({hasText:'3/100'}).waitFor()
  if (phone) await press(close)
  else await page.keyboard.press('Escape')
  await close.waitFor({state:'detached',timeout:2000})
  assert.equal(await page.locator('#cover').evaluate(c=>c.inert),false)
  // While a film plays, the close button is the only active target. Neither
  // a tap on the film nor a swipe over a chapter can change the guide.
  const cinema = `<p id="status"></p><script>
    const show=s=>document.getElementById('status').textContent=s
    window.GuideMotion={
      tap(){
        const count=GuideFX.getCount()+1
        show('playing '+count)
        if (count===4 || count===6) GuideFX.modal(true,{exclusive:true})
      },
      close(){
        show('closed')
        GuideFX.modal(false)
        GuideFX.idle()
        // Simulate late decoder callbacks from a cancelled film.
        GuideFX.modal(true,{exclusive:true})
      }
    }
    GuideFX.ready()
  </script>`
  await open({'viewport/index.html':'data:text/html;base64,'+Buffer.from(cinema).toString('base64')})
  await page.evaluate(()=>{document.body.style.height='300vh';window.scrollTo(0,4)})
  await press(art)
  await close.waitFor()
  const bounds = await close.boundingBox()
  assert.equal(bounds.width,44)
  assert.equal(bounds.height,44)
  assert.equal(await close.evaluate(e=>document.activeElement===e && getComputedStyle(e).color==='rgb(255, 255, 255)'),true)
  const pressAt = (x,y) => phone ? page.touchscreen.tap(x,y) : page.mouse.click(x,y)
  const link = await page.locator('#chapter').boundingBox()
  await pressAt(link.x+3,link.y+3)
  await pressAt(150,200)
  assert.equal(await close.evaluate(e=>document.activeElement===e),true)
  await page.mouse.wheel(0,220)
  if (phone) {
    const cdp = await page.context().newCDPSession(page)
    const touch = (type,touchPoints) => cdp.send('Input.dispatchTouchEvent',{type,touchPoints})
    await touch('touchStart',[{x:140,y:450}])
    await touch('touchMove',[{x:140,y:320}])
    await touch('touchMove',[{x:140,y:240}])
    await touch('touchEnd',[])
    await cdp.detach()
  }
  await page.keyboard.press('PageDown')
  await page.keyboard.press('Tab')
  assert.equal(await page.evaluate(()=>scrollY),4)
  assert.equal(await page.evaluate(()=>location.hash),'')
  assert.equal(await page.evaluate(()=>localStorage.getItem('guide-drops-v1')),'4')
  assert.equal(await status.textContent(),'playing 4')
  if (phone) await press(close)
  else await page.keyboard.press('Escape')
  await status.filter({hasText:'closed'}).waitFor({state:'attached',timeout:2000})
  await close.waitFor({state:'detached',timeout:2000})
  assert.equal(await page.evaluate(()=>document.activeElement.id),'guide-component')
  assert.equal(await page.evaluate(()=>getComputedStyle(document.documentElement).overflowY),'visible')
  assert.equal(await page.evaluate(()=>scrollY),4)
  assert.equal(await fx.evaluate(e=>e.style.opacity),'0')
  await press(art)
  await status.filter({hasText:'playing 5'}).waitFor()
  assert.equal(await close.count(),0)
  assert.equal(await fx.evaluate(e=>e.style.opacity),'1')
  await press(art)
  await close.waitFor()
  await press(close)
  await close.waitFor({state:'detached',timeout:2000})
  await page.mouse.wheel(0,170)
  await page.waitForFunction(()=>scrollY>4)
  // The reader owns scroll dismissal. A pack cannot read the page position.
  const stacking = `<p id="status"></p><script>
    let pile=0
    const show=s=>document.getElementById('status').textContent=s
    window.GuideMotion={
      untilScroll:true,
      tap(){show('rest '+(++pile));GuideFX.rest()},
      close(){pile=0;show('cleared');GuideFX.idle()}
    }
    GuideFX.ready()
  </script>`
  await open({'viewport/index.html':'data:text/html;base64,'+Buffer.from(stacking).toString('base64')})
  await page.evaluate(()=>document.body.style.height='300vh')
  await press(art)
  await status.filter({hasText:'rest 1'}).waitFor()
  await press(art)
  await status.filter({hasText:'rest 2'}).waitFor()
  assert.equal(await fx.evaluate(e=>e.style.opacity),'1')
  assert.equal(await page.locator('#cover').evaluate(c=>c.inert),false)
  await page.evaluate(()=>window.scrollTo(0,50))
  await status.filter({hasText:'cleared'}).waitFor({state:'attached',timeout:2000})
  assert.equal(await fx.evaluate(e=>e.style.opacity),'0')
  await page.evaluate(()=>window.scrollTo(0,0))
  await press(art)
  await status.filter({hasText:'rest 1'}).waitFor()
  assert.equal(await fx.evaluate(e=>e.style.opacity),'1')
  // Changes to the OS preference reach both sandboxes without a reader toggle.
  const mode = (frame, reduced) => page.frameLocator(frame)
    .locator('html[data-reduced="' + reduced + '"]').waitFor({state:'attached'})
  const both = reduced => Promise.all([mode('#guide-component',reduced), mode('#guide-viewport',reduced)])
  await page.evaluate(()=>localStorage.setItem('guide-drops-v1','3'))
  await page.emulateMedia({reducedMotion:'reduce'})
  await open(files)
  await mode('#guide-component',true)
  assert.equal(await fx.count(),0)
  assert.equal(await page.locator('#guide-motion-toggle').count(),0)
  await press(art)
  await status.filter({hasText:'4/68'}).waitFor()
  assert.equal(await status.getAttribute('data-at-tap'),'true')
  await page.emulateMedia({reducedMotion:'no-preference'})
  await both(false)
  await press(art)
  await status.filter({hasText:'5/68'}).waitFor()
  assert.equal(await status.getAttribute('data-at-tap'),'false')
  // A completion posted for tap four can arrive after the host sent tap five.
  // Use the same source and session and a second posted message as a barrier.
  await page.evaluate(() => window.addEventListener('message', e => {
    if (e.data?.type === 'test-delivered') window.testDelivered = true
  }))
  await status.evaluate(() => {
    parent.postMessage({type:'motion-idle',session:0,count:4},'*')
    parent.postMessage({type:'test-delivered'},'*')
  })
  await page.waitForFunction(()=>window.testDelivered)
  assert.equal(await fx.evaluate(e=>e.style.opacity),'1')
  await page.emulateMedia({reducedMotion:'reduce'})
  await both(true)
  assert.equal(await page.locator('#guide-motion-toggle').count(),0)
  await status.evaluate(()=>GuideFX.idle())
  await page.waitForFunction(()=>document.querySelector('#guide-viewport').style.opacity==='0',null,{timeout:2000})
  assert.deepEqual(errors,[])
  await page.close()
  console.log(viewport.width,'passed')
}
;(async()=>{
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH})
  try { await test(browser,true); await test(browser,false) }
  finally { await browser.close() }
})().catch(error=>{ console.error(error); process.exitCode=1 })
