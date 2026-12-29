const {chromium} = require('playwright')
const {spawn} = require('node:child_process')
const fs = require('node:fs')
const assert = require('node:assert/strict')
const {once} = require('node:events')
const output = 'dist/site'
const proofs = 'dist/site-proofs'
const sizes = [[1536,1024],[1440,900],[1024,768],[768,1024],[390,844],[320,640]]
const pages = ['/', '/how-it-works/', '/getting-started/', '/guides/', '/publishers/',
  '/aggregators/', '/protocol/', '/examples/', '/404.html']

async function fits(p) {
  await p.evaluate(() => document.fonts.ready)
  assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    'overflow ' + p.url() + ' at ' + p.viewportSize().width)
}

async function verify(browser, base) {
  const ctx = await browser.newContext({baseURL:base, colorScheme:'light', reducedMotion:'reduce'})
  const p = await ctx.newPage()
  const errors = [], plates = []
  p.on('pageerror', err => errors.push(err.message))
  p.on('response', response => {
    if (response.status() >= 400 && response.url() !== base+'missing/') errors.push(response.url())
  })
  p.on('requestfailed', r => errors.push([r.url(), r.failure().errorText]))
  p.on('request', r => { if (r.url().endsWith('.webp')) plates.push(r.url()) })
  fs.mkdirSync(proofs, {recursive:true})
  for (const [width,height] of sizes) {
    await p.setViewportSize({width,height})
    await p.goto('/')
    for (const mode of ['day','night']) {
      await p.mouse.move(0,0)
      await fits(p)
      assert.equal(await p.locator('html').getAttribute('data-mode'), mode)
      await p.evaluate(async () => {
        const img = new Image()
        img.src = '/assets/' + document.documentElement.dataset.mode + '.webp'
        await img.decode()
      })
      if (width === 1536 && mode === 'day') assert(plates.every(u => u.endsWith('day.webp')))
      await p.screenshot({path:proofs+'/'+mode+'-'+width+'.png'})
      if (width === 390 || width === 1536)
        await p.screenshot({path:proofs+'/'+mode+'-'+width+'-full.png',fullPage:true})
      await p.locator('#theme').click()
    }
  }
  // The root must tile the paper outside the width-constrained body.
  await p.setViewportSize({width:2560,height:1800})
  for (const mode of ['day','night']) {
    const paper = await p.evaluate(() => {
      const style = getComputedStyle(document.documentElement)
      return [style.backgroundImage, style.backgroundRepeat]
    })
    assert(await p.evaluate(() => {
      const body = document.body.getBoundingClientRect()
      const sheet = document.querySelector('.sheet').getBoundingClientRect()
      return body.width === document.documentElement.clientWidth && body.height >= innerHeight &&
        sheet.width === 1920 && getComputedStyle(document.body).backgroundImage !== 'none'
    }))
    assert(paper[0].includes(mode+'-paper.png'))
    assert.equal(paper[1], 'repeat')
    await p.mouse.move(0,0)
    await p.screenshot({path:proofs+'/'+mode+'-wide.png'})
    await p.locator('#theme').click()
  }
  const css = fs.readFileSync(output+await p.locator('link[rel=stylesheet]').getAttribute('href'),'utf8')
  for (const [,asset] of css.matchAll(/url\(([^)]+)\)/g))
    assert(fs.existsSync(output+'/assets/'+asset),asset)
  const titles = new Set(), descriptions = new Set(), destinations = new Set()
  const files = fs.readdirSync(output,{recursive:true}).filter(f=>fs.statSync(output+'/'+f).isFile())
  for (const file of files) {
    const path = ('/'+file).replace(/index\.html$/,'')
    if (path.endsWith('/') || path.endsWith('.html')) assert(pages.includes(path),path)
    assert.equal((await ctx.request.get(path)).status(),200,path)
  }
  for (const path of pages) {
    await p.goto(path)
    await fits(p)
    assert.equal((await p.reload()).status(),200)
    await fits(p)
    titles.add(await p.title())
    descriptions.add(await p.locator('meta[name=description]').getAttribute('content'))
    assert.equal(await p.locator('link[rel=canonical]').getAttribute('href'),'https://yhteys.getmoist.dev'+path)
    assert.equal(await p.locator('h1').count(),1)
    assert.equal(await p.locator('a[aria-current=page]').count(),path==='/404.html'?0:1)
    for (const href of await p.locator('a,link,[src]').evaluateAll(nodes=>nodes.map(n=>n.getAttribute('href')??n.getAttribute('src')))) {
      assert(href && !href.includes('#'),href)
      if (href.startsWith('https://')) continue
      assert(/^\/(?!\/)/.test(href),href)
      destinations.add(href)
      assert(files.includes(href.slice(1)+(href.endsWith('/')?'index.html':'')),href)
    }
    await p.setViewportSize({width:768,height:512})
    await fits(p)
    if (path==='/guides/') await p.screenshot({path:proofs+'/guides.png',fullPage:true})
    await p.setViewportSize({width:320,height:640})
  }
  assert.equal(titles.size,pages.length)
  assert.equal(descriptions.size,pages.length)
  for (const path of pages.slice(0,-1)) assert(destinations.has(path),path)
  assert.equal((await p.goto('/missing/')).status(),404)
  assert.equal(await p.locator('h1').innerText(),'Connection lost.')
  await p.goto('/')
  await p.keyboard.press('Tab')
  assert(await p.locator('.brand:focus').count())
  await p.keyboard.press('Tab')
  await p.keyboard.press('Enter')
  await p.waitForURL('**/how-it-works/')
  await fits(p)
  await p.goBack()
  assert.equal(p.url(),base)
  await fits(p)
  await p.goForward()
  await p.locator('#theme').focus()
  await p.keyboard.press('Enter')
  await p.locator('header a[href="/guides/"]').click()
  await fits(p)
  await p.reload()
  assert.equal(await p.locator('html').getAttribute('data-mode'),'night')
  await p.goto('/protocol/')
  const code = p.locator('pre').first()
  await code.focus()
  await p.keyboard.press('ArrowRight')
  await p.waitForFunction(()=>document.querySelector('pre').scrollLeft > 0)
  await ctx.grantPermissions(['clipboard-write','clipboard-read'])
  const copy = p.getByRole('button',{name:'Copy code'}).first()
  await copy.click()
  await p.getByText('Copied',{exact:true}).waitFor()
  assert.equal(await p.evaluate(()=>navigator.clipboard.readText()),await p.locator('pre').first().textContent())
  await p.evaluate(()=>Object.defineProperty(navigator,'clipboard',{value:null}))
  await copy.click()
  await p.getByText('Select and copy manually').waitFor()
  const denied = await browser.newPage({colorScheme:'light'})
  await denied.addInitScript(()=>Object.defineProperty(window,'localStorage',{get(){throw Error('denied')}}))
  await denied.goto(base)
  await denied.emulateMedia({colorScheme:'dark'})
  await denied.locator('html[data-mode=night]').waitFor()
  await denied.locator('#theme').click()
  assert.equal(await denied.locator('html').getAttribute('data-mode'),'day')
  const plain = await browser.newPage({javaScriptEnabled:false,colorScheme:'dark'})
  await plain.goto(base)
  assert.match(await plain.locator('.hero').evaluate(el=>getComputedStyle(el).backgroundImage),/night.webp/)
  await plain.locator('.cta').click()
  assert(await plain.locator('pre').first().isVisible())
  assert(await plain.locator('#theme').isHidden())
  assert.deepEqual(errors,[])
  console.log(pages.length+' pages, '+files.length+' files, both themes and browser checks passed')
}

async function run() {
  const server = spawn('python3',['-B','site/serve.py','0'],{stdio:['ignore','pipe','inherit']})
  let browser
  try {
    const [message] = await Promise.race([once(server.stdout,'data'),once(server,'exit').then(()=>{throw Error('Preview failed')})])
    browser = await chromium.launch()
    await verify(browser,message.toString().trim())
  } finally {
    await browser?.close()
    server.kill()
  }
}
run().catch(err=>{console.error(err);process.exitCode=1})
