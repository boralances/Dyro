// Offline browser integration. Observe the actual WebGL and Web Audio calls.
const {chromium}=require(process.env.PLAYWRIGHT_CORE||'playwright-core');
const assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH});
 try {
  const p=await browser.newPage({viewport:{width:1080,height:730},offline:true,reducedMotion:'no-preference'});
  p.setDefaultTimeout(25000);
  const errors=[];
  p.on('pageerror',e=>errors.push(e.message));
  p.on('console',m=>{if(m.type()==='error')errors.push(m.text().slice(0,700))});
  await p.addInitScript(()=>{
    window.stats={points:{},clips:[],programs:0};
    const gl=WebGL2RenderingContext.prototype;
    const draw=gl.drawArrays;
    gl.drawArrays=function(mode,start,count){
      if(mode===this.POINTS)stats.points[count]=(stats.points[count]||0)+1;
      return draw.apply(this,arguments);
    };
    const link=gl.linkProgram;
    gl.linkProgram=function(program){
      link.call(this,program);
      if(this.getProgramParameter(program,this.LINK_STATUS))stats.programs++;
      else console.error(this.getProgramInfoLog(program));
    };
    const play=AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start=function(time){
      stats.clips.push([time,this.buffer.duration]);
      return play.apply(this,arguments);
    };
  });
  await p.goto(pathToFileURL(process.argv[2]||'target/Nova.html').href);
  const click=name=>p.getByRole('button',{name,exact:true}).click();
  await p.waitForFunction(()=>stats.points[48000]>1&&stats.points[14000]>1);
  assert.equal(await p.title(),'Nova / Dyro');
  await click('Pause');
  await p.screenshot({path:'target/nova.png'});
  const before=await p.locator('canvas').screenshot();
  await click('Burst');
  await p.waitForFunction(()=>stats.clips.length>0);
  assert.equal(await p.evaluate(()=>stats.clips[0][1]),0.4);
  assert(!before.equals(await p.locator('canvas').screenshot()));
  await click('Reverse');
  await p.getByText('Forward',{exact:true}).waitFor();
  await p.keyboard.down('b');
  await p.waitForFunction(()=>stats.clips.length===2);
  await p.keyboard.up('b');
  await click('Mute');await click('Burst');await p.waitForTimeout(400);
  assert.equal(await p.evaluate(()=>stats.clips.length),2);
  await click('Unmute');
  await p.mouse.move(270,365);
  const state=await p.evaluate(()=>[dyroMedia.dyro_web_pointer_x(),dyroMedia.dyro_web_pointer_y(),dyroMedia.dyro_audio_ready('spark')]);
  assert.deepEqual(state,[0.25,0.5,true]);
  await p.evaluate(()=>dyroClock.dispose());
  assert.equal(await p.evaluate(()=>dyroMedia.dyro_audio_ready('spark')),false);
  assert.deepEqual(errors,[]);
  console.log('PASS',await p.evaluate(()=>stats));
 } finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
