const assert=require('node:assert/strict');
const {spawn}=require('node:child_process');
const {createInterface}=require('node:readline');
const child=spawn(process.execPath,[require.resolve('./dyro-browser-mcp.cjs')],{stdio:['pipe','pipe','inherit']});
const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
let id=0;
async function request(method,params){
  child.stdin.write(JSON.stringify({jsonrpc:'2.0',id:++id,method,params})+'\n');
  const r=JSON.parse((await lines.next()).value);
  assert.equal(r.id,id);
  return r.result;
}
async function call(name,args,bad=false){
  const result=await request('tools/call',{name:'dyro_'+name,arguments:args});
  assert.equal(!!result.isError,bad,JSON.stringify(result).slice(0,400));
  if(result.content[0].type==='image'){
    const image=Buffer.from(result.content[0].data,'base64');
    assert(image.length>5000 && image.toString('ascii',1,4)==='PNG');
    require('node:fs').writeFileSync('target/mcp-midnight.png',image);
    return JSON.parse(result.content[1].text);
  }
  return JSON.parse(result.content[0].text);
}
(async()=>{
  await request('initialize',{protocolVersion:'2024-11-05'});
  assert.equal((await request('tools/list',{})).tools.length,7);
  await call('build',{project:'../invalid'},true);
  await call('close',{session:'invalid'},true);
  const cancel=await call('build',{project:'clock_probe'});
  assert.equal((await call('job',{job:cancel.job,action:'cancel'})).status,'cancelled');
  let job=await call('build',{project:'midnight'});
  while(job.status==='building'){
    await new Promise(r=>setTimeout(r,500));
    job=await call('job',{job:job.job,action:'poll'});
  }
  assert.equal(job.status,'ready',job.log);
  console.log('Build ready',job.bytes);
  const {session}=await call('preview',{artifact_id:job.artifact_id});
  const state=await call('control',{session,action:'seek_ms',value:-6320000});
  assert.match(state.display,/01:45:20/);
  assert.equal((await call('screenshot',{session})).now_ms,state.now_ms);
  const logs=await call('browser_diagnostics',{session});
  assert(!logs.log.some(x=>/uncaught|typeerror|referenceerror/i.test(x)));
  assert((await call('close',{session})).closed);
  await call('close',{session},true);
  console.log('PASS MCP build, cancel, preview, control, PNG, logs, cleanup and invalid handles');
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>child.stdin.end());
