// Optional browser MCP companion. Only the two trusted, bundled Dyro projects are selectable.
const fs = require('node:fs');
const path = require('node:path');
const {randomUUID} = require('node:crypto');
const {spawn, execFile} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {createInterface} = require('node:readline');
const {chromium} = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');
const root=fs.realpathSync(path.join(__dirname,'..'));
const bin=process.env.DYRO_BIN || path.join(root,'release',process.platform==='win32'?'dyro.exe':'dyro');
const tmp=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'dyro-browser-'));
const jobs=new Map(), sessions=new Map();
const str={type:'string'}, project={type:'string',enum:['clock_probe','midnight']};
const tools=[];
function tool(name,description,properties) {
  tools.push({name:'dyro_'+name,description,inputSchema:{type:'object',properties,required:Object.keys(properties),additionalProperties:false}});
}
tool('build','Compile a trusted bundled project to offline HTML.',{project});
tool('job','Poll or cancel a browser build.',{job:str,action:{type:'string',enum:['poll','cancel']}});
tool('preview','Open a completed artifact in isolated offline Chromium.',{artifact_id:str});
tool('control','Seek relative to UTC midnight 2027, or resume live time. Use 0 for live.',{session:str,action:{type:'string',enum:['seek_ms','live']},value:{type:'integer'}});
tool('screenshot','Capture the current browser viewport as PNG.',{session:str});
tool('browser_diagnostics','Read recent browser errors and console entries.',{session:str});
tool('close','Dispose the preview and close the browser.',{session:str});
const result=data=>({content:[{type:'text',text:JSON.stringify(data)}]});
function status(j) {
  return result({job:j.id,status:j.state,artifact_id:j.state==='ready'?j.id:undefined,bytes:j.bytes,log:j.log});
}
function cancel(j,state) {
  if(j.state!=='building') return;
  j.state=state;
  if(!j.child.pid)return;
  if(process.platform==='win32') execFile('taskkill.exe',['/PID',String(j.child.pid),'/T','/F'],()=>{});
  else {try{process.kill(-j.child.pid,'SIGTERM')}catch{}}
}
function build(name) {
  if(jobs.size>=12) throw Error('Build limit reached. Restart this companion to clear artifacts.');
  const cwd=path.join(root,'examples','projects',name);
  for(const part of [cwd,path.join(cwd,'src'),path.join(cwd,'src','main.dyh'),path.join(cwd,'dyro.toml')]){
    if(fs.realpathSync(part)!==part) throw Error('Linked inputs are not allowed');
  }
  const id=randomUUID(), file=path.join(tmp,id+'.html');
  const child=spawn(bin,['build','--target','html','-o',file],{cwd,windowsHide:true,detached:process.platform!=='win32',stdio:['ignore','ignore','pipe'],env:{...process.env,CARGO_NET_OFFLINE:'true'}});
  const j={id,file,child,state:'building',log:''};
  jobs.set(id,j);
  const timer=setTimeout(()=>cancel(j,'timeout'),480000);
  child.stderr.on('data',data=>{j.log=(j.log+data).slice(-2048)});
  child.on('error',e=>{j.state='failed';j.log=e.code});
  child.on('close',code=>{
    clearTimeout(timer);
    if(j.state!=='building')return;
    j.state='failed';
    if(code===0 && fs.existsSync(file)){
      j.bytes=fs.statSync(file).size;
      if(j.bytes<=16000000)j.state='ready';
    }
  });
  return status(j);
}
async function close(s) {
  sessions.delete(s.id);
  await s.page.evaluate(()=>dyroClock.dispose()).catch(()=>{});
  await s.browser.close();
}
async function preview(j) {
  if(j?.state!=='ready')throw Error('Invalid or unfinished artifact');
  if(sessions.size>=2) throw Error('Close a previous preview first');
  const browser=await chromium.launch({executablePath:process.env.CHROME_PATH,timeout:60000});
  try {
    const page=await browser.newPage({timezoneId:'UTC',viewport:{width:960,height:640},offline:true,serviceWorkers:'block',acceptDownloads:false});
    const s={page,browser,id:randomUUID(),log:[],used:Date.now()};
    const log=x=>{s.log.push(String(x).slice(0,400));if(s.log.length>80)s.log.shift()};
    page.on('pageerror',e=>log(e.message));
    page.on('console',m=>log(m.text()));
    page.on('requestfailed',r=>log(r.failure()?.errorText));
    await page.goto(pathToFileURL(j.file).href);
    await page.waitForFunction(()=>globalThis.dyroClock && document.querySelector('#app button'));
    sessions.set(s.id,s);
    return result({session:s.id,ready:true,timezone:'UTC',log:s.log});
  } catch(e){await browser.close();throw e}
}
async function call({name,arguments:a={}}){
  const tool=tools.find(t=>t.name===name);
  if(!tool || !a || typeof a!=='object')throw Error('Invalid tool or arguments');
  const props=tool.inputSchema.properties;
  if(Object.keys(a).length!==Object.keys(props).length)throw Error('Invalid arguments');
  for(const [key,spec] of Object.entries(props)){
    if(spec.type==='integer'?!Number.isSafeInteger(a[key]):typeof a[key]!=='string'||a[key].length>80)throw Error('Invalid '+key);
    if(spec.enum&&!spec.enum.includes(a[key]))throw Error('Unsupported '+key);
  }
  if(name==='dyro_build')return build(a.project);
  if(name==='dyro_job'){
    const j=jobs.get(a.job);
    if(!j)throw Error('Invalid job');
    if(a.action==='cancel')cancel(j,'cancelled');
    return status(j);
  }
  if(name==='dyro_preview')return preview(jobs.get(a.artifact_id));
  const s=sessions.get(a.session);
  if(!s)throw Error('Invalid session');
  s.used=Date.now();
  if(name==='dyro_close'){await close(s);return result({closed:true})}
  if(name==='dyro_browser_diagnostics')return result({log:s.log});
  if(name==='dyro_control'){
    const now=await s.page.evaluate(({action,value})=>{
      if(action==='live')dyroClock.live();else dyroClock.seek(Date.UTC(2027,0,1)+value);
      return dyroClock.now();
    },a);
    return result({now_ms:now,display:(await s.page.locator('#app').innerText()).slice(0,800)});
  }
  await s.page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))));
  const image=await s.page.screenshot({timeout:15000});
  if(image.length>3000000)throw Error('Screenshot exceeds 3 MB');
  return {content:[{type:'image',mimeType:'image/png',data:image.toString('base64')},{type:'text',text:JSON.stringify({now_ms:await s.page.evaluate(()=>dyroClock.now())})}]};
}
const idle=setInterval(()=>{for(const s of sessions.values())if(Date.now()-s.used>300000)close(s).catch(()=>{})},30000);
async function handle(line){
  let msg;
  try{msg=JSON.parse(line)}catch{return {id:null,error:{code:-32700,message:'Invalid JSON'}}}
  if(!msg || typeof msg.method!=='string')return {id:null,error:{code:-32600,message:'Invalid request'}};
  const {id,method,params}=msg;
  if(id===undefined)return;
  if(method==='initialize')return {id,result:{protocolVersion:params?.protocolVersion || '2024-11-05',capabilities:{tools:{}},serverInfo:{name:'dyro-browser',version:'0.1.0'}}};
  if(method==='ping')return {id,result:{}};
  if(method==='tools/list')return {id,result:{tools}};
  if(method!=='tools/call')return {id,error:{code:-32601,message:'Unknown method'}};
  try{return {id,result:await call(params)}}catch(e){return {id,result:{...result({error:e.message.slice(0,400)}),isError:true}}}
}
(async()=>{
  try {
    for await(const line of createInterface({input:process.stdin})){
      const response=await handle(line);
      if(response)console.log(JSON.stringify({jsonrpc:'2.0',...response}));
    }
  }finally{
    clearInterval(idle);
    for(const j of jobs.values())cancel(j,'cancelled');
    await Promise.allSettled([...sessions.values()].map(close));
    for(const j of jobs.values())fs.rmSync(j.file,{force:true});
    try{fs.rmdirSync(tmp)}catch{}
  }
})();
