// Run with node scripts/test-tide.cjs target/Tide.html or pass a URL for the WASM version.
const {chromium}=require(process.env.PLAYWRIGHT_CORE||'playwright-core');
const assert=require('node:assert/strict');
const input=process.argv[2]||'target/Tide.html';
const url=input.startsWith('http:')?input:require('node:url').pathToFileURL(input).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME_PATH,timeout:60000});
 try{
  for(const fallback of [false,true]){
   const page=await browser.newPage({offline:url.startsWith('file:'),viewport:{width:1024,height:680},reducedMotion:'reduce'});
   page.setDefaultTimeout(20000);
   const errors=[];
   page.on('pageerror',e=>{console.error(e.message.slice(0,1600));errors.push(e.message)});
   page.on('console',m=>{if(m.type()==='error'||/GL_INVALID|INVALID_OPERATION|not renderable|feedback loop/i.test(m.text())){console.error(m.text().slice(0,1100));errors.push(m.text())}});
   await page.addInitScript(fallback=>{
     window.stats={draws:0,points:0,trace:[],buffers:0,deletes:0};
     const gl=WebGL2RenderingContext.prototype;
     if(fallback){
       const ext=gl.getExtension;
       gl.getExtension=function(name){return name.toLowerCase()==='ext_color_buffer_float'?null:ext.call(this,name)};
     }
     const ids=new WeakMap();
     for(const method of ['createFramebuffer','deleteFramebuffer','drawElements','drawArrays','linkProgram']){
       const orig=gl[method];
       gl[method]=function(...args){
         const out=orig.apply(this,args);
         if(method==='linkProgram'&&!this.getProgramParameter(args[0],this.LINK_STATUS))console.error(this.getProgramInfoLog(args[0]));
         if(method==='createFramebuffer')ids.set(out,++stats.buffers);
         if(method==='deleteFramebuffer')stats.deletes++;
         if(method.startsWith('draw')){
           stats.draws++;
           if(args[0]===this.POINTS&&args[2]===4096)stats.points++;
           if(stats.trace.length<300)stats.trace.push([ids.get(this.getParameter(this.FRAMEBUFFER_BINDING))||0,this.drawingBufferWidth,this.getParameter(this.VIEWPORT)[2]]);
         }
         return out;
       };
     }
   },fallback);
   await page.goto(url,{timeout:60000});
   await page.waitForFunction(()=>window.stats.points>=2 && globalThis.dyroMedia?.dyro_three_texture_ready('stone'));
   const api=await page.evaluate(()=>[dyroMedia.dyro_three_simulation_supported(),dyroMedia.dyro_three_texture_ready('stone'),stats.points]);
   console.log('fallback, float targets, texture, particle draws',fallback,...api);
   assert.deepEqual(api.slice(0,2),[!fallback,true]);
   assert(api[2]>=2);
   const click=async name=>{await page.getByRole('button',{name,exact:true}).click();await settle()};
   const settle=()=>page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r()))));
   const canvas=()=>page.locator('canvas').screenshot({style:'main { visibility:hidden!important }'});
   await settle();
   if(!fallback){
     await page.screenshot({path:'target/tide.png'});
     const initial=await canvas();
     await click('Glacier');
     const glacier=await canvas();
     assert(!initial.equals(glacier));
     await click('Nebula');
     const violet=await canvas();
     assert(!initial.equals(violet)&&!glacier.equals(violet));
     await click('Solstice');
     assert(initial.equals(await canvas()),'preset did not restore original scene');
     await page.setViewportSize({width:390,height:844});
     await settle();
     await click('Nebula');
     await page.screenshot({path:'target/tide-mobile.png'});
     await click('Solstice');
     await page.setViewportSize({width:1024,height:680});
     await settle();
     await click('Water on');
     const dry=await canvas();
     assert(!initial.equals(dry),'water did not affect the framebuffer');
     await click('Water off');
     await click('Bloom on');
     const dark=await canvas();
     assert(!dark.equals(initial),'bloom did not affect the framebuffer');
     await click('Texture 1x');
     assert(!dark.equals(await canvas()),'texture tiling did not change');
     await click('Texture 3x');
     await click('Reset');
     const reset=await canvas();
     const trace=await page.evaluate(()=>{
       stats.trace.length=0;
       for(let i=0;i<4;i++)dyroMedia.dyro_three_step('sparks',0.1,0.8);
       return stats.trace.map(row=>row[0]);
     });
     console.log('simulation framebuffer sequence',trace);
     assert.equal(trace.length,4);assert(trace[0]&&trace[1]&&trace[0]!==trace[1]);
     assert.equal(trace[0],trace[2]);assert.equal(trace[1],trace[3]);
     await settle();
     assert(!reset.equals(await canvas()),'simulation had no visible effect');
     await click('Reset');
     assert(reset.equals(await canvas()),'reset was not deterministic');
     await page.evaluate(()=>{
       const c=document.createElement('canvas');c.width=4;c.height=4;
       const g=c.getContext('2d');g.fillStyle='lime';g.fillRect(0,0,4,4);
       dyroMedia.dyro_three_texture('stone',c.toDataURL());
     });
     await page.waitForFunction(()=>dyroMedia.dyro_three_texture_ready('stone'));
     await settle();
     assert(!reset.equals(await canvas()),'texture replacement not visible');
     await page.evaluate(()=>dyroMedia.dyro_three_drop_texture('stone'));
     assert.equal(await page.evaluate(()=>dyroMedia.dyro_three_texture_ready('stone')),false);
     await click('Bloom off');await click('Play');await page.waitForTimeout(200);await click('Pause');
   }
   console.log('resources',await page.evaluate(()=>{dyroClock.dispose();return [stats.draws,stats.buffers,stats.deletes]}));
   assert.deepEqual(errors,[]);
   await page.close();
  }
  console.log('PASS Tide');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
