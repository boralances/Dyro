// Exercise the exported show without HTTP or the network.
const {chromium}=require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const {pathToFileURL}=require('node:url');
const assert=require('node:assert/strict');
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME_PATH});
  try {
    const page=await browser.newPage({timezoneId:'Europe/Istanbul',viewport:{width:1200,height:800}});
    const errors=[];
    page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
    page.on('request',r=>{if(/^https?:/.test(r.url())) errors.push(r.url())});
    await page.context().setOffline(true);
    await page.goto(pathToFileURL(process.argv[2]).href);
    await page.waitForSelector('footer');
    const deadline=Date.UTC(2027,0,1)-3*3600000;
    const seek=async left=>page.evaluate(ms=>dyroClock.seek(ms),deadline-left);
    for(const [left,expected] of [[6320000,'01:45:20'],[3600001,'01:00:01'],[3600000,'01:00:00'],[600001,'00:10:01'],[600000,'00:10:00'],[10001,'00:00:11'],[10000,'10'],[1,'1'],[0,'2027'],[-1,'2027'],[-20000,'2027']]){
      await seek(left);
      assert.equal(await page.locator('section h1').textContent(),expected);
      if (left===6320000) assert.match(await page.locator('section').textContent(), /COUNTDOWN\s+\/\s+22/);
    }
    for (const [left,title] of [[-31000,'FROZEN IN TIME'],[-39000,'REWIND'],[-46000,'HAPPY NEW YEAR']]){
      await seek(left);
      assert.match(await page.locator('section').textContent(),new RegExp(title));
    }
    await seek(0);
    await page.screenshot({path:'target/midnight-preview.png'});
    const button=page.getByText('Final 10 seconds',{exact:true});
    await button.click();
    await seek(-1000);
    assert.equal(await page.locator('section h1').textContent(),'10');
    await page.getByText('Back to live',{exact:true}).click();
    await seek(600000);
    assert.equal(await page.locator('section h1').textContent(),'00:10:00');
    assert.deepEqual(errors,[]);
    console.log('PASS offline Midnight Studio, Istanbul, boundaries, preview and live');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
