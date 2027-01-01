// Compare against the supplied HTML. Both shows run with identical time, random seed and viewport.
const fs=require('fs'), path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url');
const {chromium}=require(process.env.PLAYWRIGHT_CORE||'playwright-core');
const files=process.argv.slice(2);
const output=process.env.HARBOUR_PROOF||'target/harbour-proof';
fs.mkdirSync(output,{recursive:true});
function instance(file){
  const html=fs.readFileSync(file,'utf8');
  const wasm=Buffer.from(html.match(/atob\('([A-Za-z0-9+/=]{10000,})'/)[1],'base64');
  return new WebAssembly.Instance(new WebAssembly.Module(wasm),{}).exports;
}
const [a,b]=files.map(instance);
let total=0,worst=0;
function check(name,...args){
  const error=Math.abs(a[name](...args)-b[name](...args));
  assert(error<1e-9,name+' '+args);
  total++;worst=Math.max(worst,error);
}
for(let i=0;i<=90000;i++)check('scene_index',i);
for(let i=0;i<18;i++)check('announcement',i);
for(let i=-1;i<=84;i++){
  check('shell_count',i);
  for(let j=0;j<9;j++)if(i>=0)check('shell_color',i,j);
}
for(let i=-2400;i<=900;i++){
  for(let j=0;j<7;j++)check('camera',i/10,j);
  for(const name of ['film_beat','music_beat','firework_time'])check(name,i/10);
}
for(let i=0;i<=100;i++)check('rocket_time',i/100);
for(const t of [33.5,45.4666666667,57.1666666667])check('firework_time',t);
console.log({total,worst});
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME_PATH,timeout:90000});
  const captures=[], failures=[];
  try {
    for(const [i,file] of files.entries()){
      const p=await browser.newPage({viewport:{width:960,height:540},timezoneId:'UTC',offline:true});
      p.on('pageerror',e=>{failures.push(e.message);console.error(e.message)});
      p.on('request',r=>{if(/^https?:/.test(r.url()))failures.push(r.url())});
      await p.addInitScript(()=>{
        let seed=389;
        Math.random=()=>((seed=Math.imul(1664525,seed)+1013904223>>>0)/4294967296);
        const RealDate=Date;
        const base=RealDate.UTC(2027,0,1);
        window.cursor=-6320000;
        window.Date=class extends RealDate{
          constructor(...args){super(...(args.length?args:[base+window.cursor]))}
          static now(){return base+window.cursor}
        };
        let pending=[];
        window.requestAnimationFrame=fn=>pending.push(fn);
        performance.now=()=>5000;
        window.sample=ms=>{
          window.cursor=ms;
          const batch=pending; pending=[];
          for(const fn of batch)fn(5000+(ms+6320000));
          document.getAnimations().forEach(a=>a.finish());
        };
      });
      await p.goto(pathToFileURL(path.resolve(file)).href,{timeout:90000});
      await p.addStyleTag({content:'*{transition:none!important;animation:none!important}'});
      const shots=[];
      for(const ms of [-6320000,-10000,2000,35000,47000]){
        const state=await p.evaluate(ms=>{
          sample(ms);
          return [document.querySelector('#digits').textContent,document.querySelector('#scene').textContent,document.querySelector('#preview').options.length,document.querySelector('#bay3d').hidden];
        },ms);
        const buffer=await p.screenshot({timeout:60000});
        const name=output+'/'+(i?'dyro':'reference')+ms+'.png';
        fs.writeFileSync(name,buffer);
        shots.push({buffer,state});
        console.log(i,ms,state);
        if(i)assert.deepEqual(state,captures[0][shots.length-1].state);
      }
      captures.push(shots);
      if(i){
        assert.equal(await p.evaluate(()=>failedBay),false);
        const interaction=await p.evaluate(async()=>{
          const results=[];
          for(const id of ['fullShow','midnight','demo','encore','goldPreview']){
            await document.getElementById(id).onclick();
            results.push(mock-Date.now());
          }
          document.getElementById('live').click();
          return [results,mock,document.getElementById('sound').getAttribute('aria-pressed')];
        });
        console.log('controls',interaction);
        assert.deepEqual(interaction,[ [120000,10000,0,-26700,-11400],null,'true']);
      }
      await p.close();
    }
    const diff=await browser.newPage();
    const scores=[];
    for(let i=0;i<captures[0].length;i++){
      const pair=captures.map(list=>list[i].buffer.toString('base64'));
      const result=await diff.evaluate(async pair=>{
        const pic=async data=>{
          const img=new Image();img.src='data:image/png;base64,'+data;await img.decode();
          const c=document.createElement('canvas');c.width=img.width;c.height=img.height;
          const g=c.getContext('2d');g.drawImage(img,0,0);
          return g.getImageData(0,0,c.width,c.height).data;
        };
        const [a,b]=await Promise.all(pair.map(pic));
        let distance=0;
        for(let k=0;k<a.length;k++)distance+=Math.abs(a[k]-b[k]);
        return 100*(1-distance/(a.length*0.75*255));
      },pair);
      scores.push(result);
    }
    console.log('RGB similarity',scores);
    assert.deepEqual(failures,[]);
    fs.writeFileSync(output+'/metrics.json',JSON.stringify({total,worst,scores},null,2));
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
