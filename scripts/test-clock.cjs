// node scripts/test-clock.cjs target/Clock.html target/clock-wasm target/Shadow.html
const { chromium } = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const {pathToFileURL} = require('node:url');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const http = require('node:http');
const [html, dir, shadow] = process.argv.slice(2);
const server = http.createServer((req,res)=>{
  const name = req.url === '/' ? 'index.html' : req.url.slice(1);
  if (!/^[\w.-]+\.(js|html|wasm)$/.test(name) || !fs.existsSync(path.join(dir,name))) {
    res.writeHead(404).end(); return;
  }
  res.setHeader('Content-Type', {'.js':'text/javascript','.wasm':'application/wasm','.html':'text/html'}[path.extname(name)]);
  fs.createReadStream(path.join(dir,name)).pipe(res);
});
server.listen(0,'127.0.0.1',async()=>{
  let browser;
  try {
    browser=await chromium.launch({executablePath:process.env.CHROME_PATH});
    for (const url of [pathToFileURL(shadow).href,pathToFileURL(html).href,'http://127.0.0.1:'+server.address().port]) {
      const p=await browser.newPage({timezoneId:'UTC'});
      p.setDefaultTimeout(12000);
      const errors=[];
      p.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
      if (url.startsWith('file:')) await p.context().setOffline(true);
      await p.goto(url);
      if (url===pathToFileURL(shadow).href) {
        await p.waitForFunction(()=>document.getElementById('app').textContent==='22');
      } else {
        const button=p.getByText('+1 minute',{exact:true});
        await button.focus();
        await p.evaluate(()=>{window.focused=document.activeElement;dyroClock.seek(Date.UTC(2027,0,1,1,45,20))});
        const display=()=>p.locator('.time span').allTextContents();
        assert.deepEqual(await display(),['1','45','20']);
        const canvas=p.locator('canvas');
        const first=await canvas.screenshot();
        assert(first.length>6000);
        await p.evaluate(()=>dyroClock.seek(dyroClock.now()+1000));
        assert(!first.equals(await canvas.screenshot()));
        assert(await p.evaluate(()=>focused===document.activeElement));
        await p.keyboard.press('Enter');
        assert.deepEqual(await display(),['1','46','21']);
        await p.evaluate(()=>dyroClock.seek(dyroClock.now()-1000));
        assert.deepEqual(await display(),['1','46','20']);
        await p.evaluate(()=>dyroClock.live());
        assert(await p.evaluate(()=>Math.abs(dyroClock.now()-Date.now())<100));
        await p.evaluate(()=>{dyroClock.dispose();dyroClock.dispose()});
        assert(await p.evaluate(()=>!globalThis.dyroDraw));
      }
      assert.deepEqual(errors,[]);
      console.log('PASS',url);
      await p.close();
    }
  } catch(e) {console.error(e);process.exitCode=1}
  finally {if(browser) await browser.close(); server.close()}
});
