// Rebuild either Dyro view and link its scalar functions to the supplied renderer.
const fs=require('node:fs'), path=require('node:path');
const run=require('node:child_process').execFileSync;
process.chdir(__dirname);
const installed=path.resolve('../../../release/dyro.exe');
const dyro=process.env.DYRO_BIN || (fs.existsSync(installed)?installed:'dyro');
const read=p=>fs.readFileSync(p,'utf8');
const base64=p=>fs.readFileSync(p).toString('base64');
const source=process.argv.includes('--ai')?'views/main.dya':'src/main.dyh';
const build=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'harbour-'));
const compile=(...args)=>run(dyro,args,{encoding:'utf8'});
try {
  compile('check',source);
  const converted=path.join(build,'auto.dya');
  compile('convert','src/main.dyh','-o',converted);
  if(process.argv.includes('--sync'))fs.copyFileSync(converted,'views/main.dya');
  const rust=compile('build',source,'--emit-rs');
  if(compile('build','views/main.dya','--emit-rs')!==compile('build','src/main.dyh','--emit-rs'))
    throw Error('Sources disagree. Run node build.cjs --sync after editing Human View.');
  const exports=['seconds_left','year_for','scene_time','scene_index','quarter','colour','announcement',
    'voice_window','preview_offset','music_beat','film_beat','shell_count','shell_color','rocket_time',
    'firework_time','letterbox','hide_title','camera'];
  const declarations=read(converted).split(/\r?\n/);
  const wrappers=exports.map(name=>{
    const signature=declarations.find(line=>line.startsWith('fn '+name+'('));
    if(!signature?.endsWith('!pure {'))throw Error('Expected pure scalar function '+name);
    const params=signature.split('(')[1].split(')')[0].split(', ');
    const args=params.map((param,i)=>{
      const type=param.split(': ref ')[1];
      if(!['int','float'].includes(type))throw Error('Unexpected parameter '+param);
      return type==='int'?'&(x'+i+' as i64)':'&x'+i;
    });
    return '#[export_name="'+name+'"] pub extern "C" fn bridge_'+name+'('+params.map((_,i)=>'x'+i+':f64').join(',')+') -> f64 { '+name+'('+args.join(',')+') as f64 }';
  });
  const src=path.join(build,'harbour.rs'),wasm=path.join(build,'harbour.wasm');
  fs.writeFileSync(src,rust+'\n'+wrappers.join('\n'));
  run('rustc',['--edition=2021','--crate-type=cdylib','--target','wasm32-unknown-unknown','-C','opt-level=3','-C','strip=symbols','harbour.rs','-o',wasm],{cwd:build,stdio:'inherit'});
  const api=new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(wasm)),{}).exports;
  for(const name of exports)if(typeof api[name]!=='function')throw Error(name);
  const data={wasm:base64(wasm),css:read('assets/midnight.css'),renderer:read('assets/renderer.bundle.js'),
    effects:read('assets/browser-fx.js'),license:read('assets/THREE-LICENSE.txt')};
  for(const id of ['pcm','theme','stadium'])data[id]=base64('assets/'+id+'.bin');
  const page=read('src/page.html').replace(/\{\{(\w+)\}\}/g,(_,key)=>data[key].replace(/<\/script/gi,'<\\/script'));
  const out=process.env.HARBOUR_OUTPUT||'Midnight-Harbour.html';
  fs.writeFileSync(out,page);
  console.log(source,'->',out,fs.statSync(out).size,'bytes');
} finally {
  for(const file of ['auto.dya','harbour.rs','harbour.wasm']) fs.rmSync(path.join(build,file),{force:true});
  fs.rmdirSync(build);
}
