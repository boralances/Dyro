// C04. Same crate name (main) and distinct project roots.
const {execFile}=require("node:child_process");
const {promisify}=require("node:util");
const fs=require("node:fs");
const path=require("node:path");
const assert=require("node:assert/strict");
const bin=path.resolve(process.argv[2] || 'release/dyro.exe');
const { chromium }=require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const dir=fs.mkdtempSync(path.resolve('target/concurrent-'));
async function build(name) {
  const dest=path.join(dir,name+'.html');
  await promisify(execFile)(bin,['build','views/main.dya','--target','html','-o',dest],{cwd:path.resolve('examples/projects',name),timeout:480000});
  return dest;
}
(async()=>{
  const outputs=await Promise.all(['clock_probe','midnight'].map(build));
  const browser=await chromium.launch({executablePath:process.env.CHROME_PATH});
  try {
    for(const [i,file] of outputs.entries()){
      const p=await browser.newPage();
      await p.context().setOffline(true);
      await p.goto(require("node:url").pathToFileURL(file).href);
      await p.waitForSelector("button");
      assert((await p.locator("body").innerText()).includes(i===0?'+1 minute':'Final 10 seconds'));
      await p.close();
    }
    console.log("PASS concurrent main.dya exports",dir);
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
