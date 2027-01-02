// Run the actual WASM client with deterministic, offline HTTP responses.
const {chromium} = require(process.env.PLAYWRIGHT_CORE || "playwright-core");
const assert = require("node:assert/strict");
(async()=>{
 const browser = await chromium.launch({executablePath:process.env.CHROME_PATH});
 try {
  const page = await browser.newPage();
  page.setDefaultTimeout(12000);
  const errors=[], posts=[];
  page.on('pageerror', e=>{console.error(e.message.slice(0,600));errors.push(e.message)});
  await page.route("**/*", route=>{
   const path=new URL(route.request().url()).pathname;
   if(path==="/")return route.fulfill({path:process.argv[2],contentType:"text/html"});
   if(path==="/api/missions"){
    if(route.request().method()==="POST"){
     posts.push(route.request().postData());
     return route.fulfill({status:posts.length===1?500:200,json:{ok:posts.length>1}});
    }
    return route.fulfill({json:posts.length>1?[{name:"VEGA"}]:[]});
   }
   return route.fulfill({status:404});
  });
  await page.goto("https://chronos.test/");
  await page.waitForFunction(()=>!!globalThis.dyroClock && !!document.querySelector("canvas"));
  const input=page.getByPlaceholder("Mission callsign...");
  const name='VEGA "7" \\ A';
  await input.fill(name);
  const submit=()=>page.getByRole('button',{name:'Launch',exact:true}).click();
  await submit();
  await page.getByText(/Save failed/).waitFor();
  assert.equal(await input.inputValue(),name);
  await submit();
  await page.getByText("Mission saved.").waitFor();
  await page.getByText("VEGA",{exact:true}).waitFor();
  assert.equal(await input.inputValue(),"");
  assert.deepEqual(posts.map(s=>JSON.parse(s)),[{name},{name}]);
  assert.deepEqual(errors,[]);
  console.log("PASS Chronos failed save, quoted draft, retry and resync");
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
