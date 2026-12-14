// Use the same Playwright and CHROMIUM_PATH as guide.cjs. No personal artwork required.
const { chromium } = require('playwright')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const runtime = fs.readFileSync(path.join(__dirname,
  '../../app/neue/src/commonMain/composeResources/files/guide/component.js'), 'utf8')
const html = '<button id="art" onclick="parent.postMessage({type: \'guide-tap\', x: .5}, \'*\')">Start</button>'
const effect = `<p id="status"></p><script>
  window.GuideMotion = {
    tap(x) {
      const count = GuideFX.getCount()+1
      document.querySelector('#status').textContent = count + '/' + x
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
  await close.waitFor({state:'detached'})
  assert.equal(await page.locator('#cover').evaluate(c=>c.inert),false)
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
  assert.deepEqual(errors,[])
  await page.close()
  console.log(viewport.width,'passed')
}
;(async()=>{
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH})
  try { await test(browser,true); await test(browser,false) }
  finally { await browser.close() }
})().catch(error=>{ console.error(error); process.exitCode=1 })
