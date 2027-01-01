// Usage: node scripts/test-orbit.cjs target/orbit (requires playwright-core and Chromium)
const { chromium } = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const http = require('node:http');
const path = require('node:path');
const fs = require('node:fs');
const assert = require('node:assert/strict');
const dir = path.resolve(process.argv[2] || 'target/orbit');
const server = http.createServer((req,res)=>{
  const name = req.url === '/' ? 'index.html' : req.url.slice(1);
  if (!/^[a-zA-Z0-9_.-]+\.(js|html|wasm)$/.test(name) || !fs.existsSync(path.join(dir,name))) {
    res.writeHead(404).end();
    return;
  }
  res.setHeader('Content-Type', {'.js':'text/javascript','.wasm':'application/wasm','.html':'text/html'}[path.extname(name)]);
  fs.createReadStream(path.join(dir,name)).pipe(res);
});
server.listen(0, '127.0.0.1', async()=>{
  let browser;
  try {
    browser = await chromium.launch({headless:true, executablePath:process.env.CHROME_PATH});
    const page = await browser.newPage({viewport:{width:1080,height:800}});
    page.setDefaultTimeout(10000);
    const errors = [];
    page.on('pageerror', e=>errors.push(e.message));
    page.on('console', msg=>{if(msg.type()==='error') console.error(msg.text())});
    await page.addInitScript(()=>{
      window.oscillators=0;
      const create=AudioContext.prototype.createOscillator;
      AudioContext.prototype.createOscillator=function(){
        window.oscillators++;
        return create.call(this);
      };
    });
    if (fs.statSync(dir).isFile()) {
      await page.context().setOffline(true);
      await page.goto(require('node:url').pathToFileURL(dir).href);
    } else {
      await page.goto('http://127.0.0.1:'+server.address().port);
    }
    const click = name=>page.getByRole('button',{name,exact:true}).click();
    await click('Start with sound');
    const canvas = page.locator('#dyro-stage');
    assert.equal(await canvas.count(),1);
    await page.waitForTimeout(500);
    const first=await canvas.screenshot();
    assert(first.length>6000, 'expected a drawn mesh');
    await page.screenshot({path:'target/orbit-preview.png'});
    await click('Crystal');
    await page.waitForTimeout(300);
    assert(!first.equals(await canvas.screenshot()));
    await click('Wireframe');
    await click('Spin');
    await click('Pause');
    await click('Mute');
    await click('Ring');
    assert.equal(await page.evaluate(()=>window.oscillators),2);
    await click('Unmute');
    await click('Knot');
    assert.equal(await page.evaluate(()=>window.oscillators),3);
    assert.deepEqual(errors, []);
    console.log("PASS: Three.js render, mesh changes, UI, Web Audio creation and mute");
  } catch(e) {
    console.error(String(e).slice(0,900));
    process.exitCode=1;
  } finally {
    if(browser) await browser.close();
    server.close();
  }
});
