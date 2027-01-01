// One context per application. Public scheduling times use AudioContext seconds.
const api = globalThis.dyroMedia ??= {};
let context, master, volume = 0.6, muted = false, speaking=false;
const voices = new Map(), buses = new Map(), clips = new Map();
const limit = (x, lo, hi) => Number.isFinite(x) ? Math.max(lo, Math.min(hi,x)) : lo;
function unlock(){
  if(!globalThis.AudioContext)return false;
  if(!context){
    context=new AudioContext();
    master=context.createGain();
    master.gain.value=muted?0:volume;
    const limiter=context.createDynamicsCompressor();
    master.connect(limiter).connect(context.destination);
  }
  if(context.state==='suspended')context.resume().catch(e=>console.warn(e.message));
  return true;
}
function bus(id){
  if(!buses.has(id)){
    if(buses.size>=32 || !unlock())return;
    const gain=context.createGain(),analyser=context.createAnalyser();
    analyser.fftSize=256;
    gain.connect(analyser).connect(master);
    buses.set(id,{gain,analyser,samples:new Float32Array(256)});
  }
  return buses.get(id);
}
function update(){
  if(master)master.gain.setTargetAtTime(muted?0:volume,context.currentTime,0.008);
}
function track(src,id,env,pan,destination){
  const spatial=context.createStereoPanner();
  spatial.pan.value=limit(pan,-1,1);
  src.connect(env).connect(spatial).connect(destination);
  voices.set(src,id);
  src.onended=()=>{
    voices.delete(src);
    src.disconnect();env.disconnect();spatial.disconnect();
  };
}
function cancel(id){
  for(const [source,key] of voices)if(id===undefined||key===id){
    source.stop();voices.delete(source);
  }
}
function stop(){
  cancel();
  if(speaking)globalThis.speechSynthesis?.cancel();
  speaking=false;
}
Object.assign(api,{
  dyro_audio_unlock:unlock,
  dyro_audio_clock:()=>context?.currentTime??0,
  dyro_audio_volume(value){volume=limit(value,0,1);update()},
  dyro_audio_mute(value){muted=value;if(value)stop();update()},
  dyro_audio_stop:stop,
  dyro_audio_bus(id,value){
    bus(id)?.gain.gain.setTargetAtTime(limit(value,0,1),context.currentTime,0.01);
  },
  dyro_audio_level(id){
    const b=buses.get(id);
    if(!b || muted)return 0;
    b.analyser.getFloatTimeDomainData(b.samples);
    let sum=0;
    for(const x of b.samples)sum+=x*x;
    return Math.min(1,Math.sqrt(sum/b.samples.length));
  },
  dyro_audio_load(id,data){
    if(!unlock() || data.length>24000000 || (!clips.has(id)&&clips.size>=48))return console.warn("Audio unavailable or clip limit reached");
    const ticket={};
    clips.set(id,ticket);
    const fail=()=>{if(clips.get(id)===ticket){clips.delete(id);console.warn("Unable to decode audio clip",id)}};
    try{
      const bytes=Uint8Array.from(atob(data),c=>c.charCodeAt(0));
      context.decodeAudioData(bytes.buffer).then(buffer=>{ticket.buffer=buffer},fail);
    }catch{fail()}
  },
  dyro_audio_ready:id=>!!clips.get(id)?.buffer,
  dyro_audio_play(id,busName,when,offset,gain,pan,repeat){
    const buffer=clips.get(id)?.buffer;
    if(!buffer||muted||voices.size>=48)return;
    const output=bus(busName);
    if(!output)return;
    const src=context.createBufferSource(),env=context.createGain();
    src.buffer=buffer;src.loop=repeat;
    env.gain.value=limit(gain,0,1);
    track(src,id,env,pan,output.gain);
    src.start(Math.max(context.currentTime,Number.isFinite(when)?when:0),limit(offset,0,buffer.duration));
  },
  dyro_audio_cancel:cancel,
  dyro_audio_release(id){cancel(id);clips.delete(id)},
  dyro_audio_speak(words,rate){
    if(muted || !globalThis.speechSynthesis || !globalThis.SpeechSynthesisUtterance)return;
    if(speaking)speechSynthesis.cancel();
    const message=new SpeechSynthesisUtterance(words);
    message.rate=limit(rate,0.5,2);message.volume=volume;
    speaking=true;speechSynthesis.speak(message);
  },
  dyro_audio_tone(hz,seconds,gain,pan){
    if(muted || !gain || seconds<=0 || voices.size>=12 || !unlock())return;
    const src=context.createOscillator(),env=context.createGain();
    const t=context.currentTime,end=t+limit(seconds,0.02,5);
    src.frequency.value=limit(hz,20,16000);
    env.gain.setValueAtTime(0,t);
    env.gain.linearRampToValueAtTime(limit(gain,0.0001,1),t+0.006);
    env.gain.exponentialRampToValueAtTime(0.0001,end);
    track(src,null,env,pan,master);
    src.start(t);src.stop(end+0.01);
  }
});
function visibility(){if(document.hidden)stop()}
document.addEventListener('visibilitychange',visibility);
globalThis.dyroAudioRelease=()=>{
  document.removeEventListener('visibilitychange',visibility);
  stop();clips.clear();buses.clear();
  context?.close().catch(()=>{});
  delete globalThis.dyroAudioRelease;
};
