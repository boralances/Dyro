// Browser ABI 1. The same driver runs directory and single-file builds.
(() => {
  let app, raf, first, previous, virtual = null, closed = false;
  const events = new AbortController();
  const options = {signal: events.signal};
  const api=globalThis.dyroMedia ??= {};
  const keys=new Set();
  let px=0.5,py=0.5;
  addEventListener('pointermove',e=>{
    px=e.clientX/Math.max(1,innerWidth);
    py=e.clientY/Math.max(1,innerHeight);
  },options);
  addEventListener('keydown',e=>keys.add(e.code),options);
  addEventListener('keyup',e=>keys.delete(e.code),options);
  addEventListener('blur',()=>keys.clear(),options);
  Object.assign(api,{
    dyro_web_pointer_x:()=>px,
    dyro_web_pointer_y:()=>py,
    dyro_web_key_down:code=>keys.has(code),
    dyro_web_reduced_motion:()=>matchMedia('(prefers-reduced-motion: reduce)').matches,
    dyro_web_fullscreen(enter){
      const change=enter ? document.documentElement.requestFullscreen?.()
        : document.fullscreenElement && document.exitFullscreen?.();
      if(change)change.catch(e=>console.warn(e.message));
    },
    dyro_web_title(value){document.title=value;},
    dyro_web_local_get(key){try{return localStorage.getItem(key)??'';}catch{return '';}},
    dyro_web_local_set(key,val){try{localStorage.setItem(key,val);}catch{}},
    dyro_web_local_remove(key){try{localStorage.removeItem(key);}catch{}},
    dyro_web_pathname(){return location.pathname||'';},
    dyro_web_hash(){return location.hash||'';},
    dyro_web_query_param(key){try{return new URLSearchParams(location.search).get(key)??'';}catch{return '';}},
    dyro_web_push_state(path){try{history.pushState({},'',path);}catch{}},
    dyro_web_copy_text(val){try{navigator.clipboard?.writeText(val);}catch{}},
    dyro_web_focus(id){document.getElementById(id)?.focus();},
    dyro_web_scroll_to(x,y){window.scrollTo(x,y);},
    dyro_web_js_call(fnName,argJson){
      try{
        const fn=globalThis.dyroInterop?.[fnName];
        if(typeof fn!=='function')return '';
        const arg=argJson?JSON.parse(argJson):null;
        const res=fn(arg);
        return res===undefined?'':(typeof res==='string'?res:JSON.stringify(res));
      }catch(e){console.warn('dyroInterop error:',e);return '';}
    },
    dyro_web_sse_poll(url){
      const map=globalThis.__dyroSse ??= new Map();
      let entry=map.get(url);
      if(!entry){
        entry={last:''};
        try{
          const es=new EventSource(url);
          es.onmessage=e=>{entry.last=String(e.data??'');};
          entry.es=es;
        }catch{}
        map.set(url,entry);
      }
      const v=entry.last;
      entry.last='';
      return v;
    },
    async dyro_web_fetch_get(url){
      const t0=performance.now();
      try{
        const r=await fetch(url);
        const t=await r.text();
        globalThis.__dyroDev?.onFetch?.('GET',url,r.status,performance.now()-t0,t);
        return r.ok?('OK:'+t):('ERR:HTTP '+r.status+' '+t);
      }catch(e){
        globalThis.__dyroDev?.onFetch?.('GET',url,'ERR',performance.now()-t0,e?.message||String(e));
        return 'ERR:'+(e?.message||String(e));
      }
    },
    async dyro_web_fetch_post(url,body,contentType){
      const t0=performance.now();
      try{
        const r=await fetch(url,{method:'POST',headers:{'Content-Type':contentType||'application/json'},body});
        const t=await r.text();
        globalThis.__dyroDev?.onFetch?.('POST',url,r.status,performance.now()-t0,t);
        return r.ok?('OK:'+t):('ERR:HTTP '+r.status+' '+t);
      }catch(e){
        globalThis.__dyroDev?.onFetch?.('POST',url,'ERR',performance.now()-t0,e?.message||String(e));
        return 'ERR:'+(e?.message||String(e));
      }
    }
  });
  const now = () => virtual ?? Date.now();
  const patch = (live, next) => {
    if (live.nodeName !== next.nodeName || live.nodeType !== next.nodeType) {
      live.replaceWith(next);
      return;
    }
    if (live.nodeType === Node.TEXT_NODE) {
      if (live.data !== next.data) live.data = next.data;
      return;
    }
    for (const key of live.getAttributeNames()) if (!next.hasAttribute(key)) live.removeAttribute(key);
    for (const {name, value} of next.attributes)
      if (live.getAttribute(name) !== value) live.setAttribute(name, value);
    if (live instanceof HTMLInputElement && live.value !== next.value) live.value = next.value;
    for (const event of ['onclick','onsubmit','oninput']) live[event] = next[event];
    const nodes = Array.from(next.childNodes);
    const hasKeys = nodes.some(n => n.nodeType === Node.ELEMENT_NODE && n.hasAttribute('data-dyro-key'));
    if (hasKeys) {
      const keyed = new Map();
      for (const child of Array.from(live.childNodes)) {
        if (child.nodeType === Node.ELEMENT_NODE && child.hasAttribute('data-dyro-key')) {
          keyed.set(child.getAttribute('data-dyro-key'), child);
        }
      }
      nodes.forEach((node, i) => {
        const key = node.nodeType === Node.ELEMENT_NODE ? node.getAttribute('data-dyro-key') : null;
        let target = key != null ? keyed.get(key) : null;
        if (target) {
          keyed.delete(key);
          const cur = live.childNodes[i];
          if (cur !== target) live.insertBefore(target, cur || null);
          patch(target, node);
        } else {
          const cur = live.childNodes[i];
          if (cur && !(cur.nodeType === Node.ELEMENT_NODE && cur.hasAttribute('data-dyro-key'))) {
            patch(cur, node);
          } else {
            live.insertBefore(node, cur || null);
          }
        }
      });
      while (live.childNodes.length > nodes.length) live.lastChild.remove();
    } else {
      nodes.forEach((node, i) => {
        if (live.childNodes[i]) patch(live.childNodes[i], node);
        else live.append(node);
      });
      while (live.childNodes.length > nodes.length) live.lastChild.remove();
    }
  };
  globalThis.dyroPatch = root => {
    const t0 = performance.now();
    patch(document.getElementById('app'), root);
    const keyed = document.querySelectorAll('#app [data-dyro-key]').length;
    globalThis.__dyroDev?.onPatch?.(performance.now() - t0, keyed);
  };
  globalThis.dyroEvent = (node, key, callback) => { node['on'+key] = callback; };
  globalThis.dyroNow = () => BigInt(now());
  function draw(t) {
    if (closed || document.hidden || !app) return;
    const wall = now();
    const local = new Date(wall);
    const civil = wall - local.getTimezoneOffset()*60000;
    const elapsed = virtual === null ? t-first : virtual-origin;
    const dt = previous == null ? 0 : Math.max(0,Math.min(0.1,(elapsed-previous)/1000));
    previous = elapsed;
    app.dyro_frame?.(BigInt(wall), elapsed, dt, BigInt(civil));
    globalThis.dyroDraw?.(elapsed, dt);
    if (virtual === null && (app.dyro_frame || globalThis.dyroDraw)) raf = requestAnimationFrame(draw);
  }
  let origin;
  function reset() {
    cancelAnimationFrame(raf);
    previous = null;
    draw(performance.now());
  }
  function dispose() {
    if (closed) return;
    closed = true;
    events.abort();
    cancelAnimationFrame(raf);
    app?.dyro_dispose?.();
    globalThis.dyroAudioRelease?.();
    globalThis.dyroMedia?.dyro_audio_stop?.();
    globalThis.dyroRelease?.();
    app = null;
  }
  globalThis.dyroClock = {
    start(exports) {
      if (closed || app) return;
      app = exports;
      globalThis.__dyroApp = exports;
      first = performance.now();
      origin = Date.now();
      const resize = () => app.dyro_resize?.(BigInt(innerWidth),BigInt(innerHeight));
      addEventListener('resize', resize, options);
      addEventListener('pagehide', e => { if (!e.persisted) dispose(); }, options);
      document.addEventListener('visibilitychange', () => {
        app.dyro_visibility?.(!document.hidden);
        reset();
      }, options);
      resize();
      reset();
    },
    seek(ms) {
      if (!Number.isSafeInteger(ms) || Math.abs(ms)>8640000000000000 || closed) throw new RangeError('Invalid virtual time');
      globalThis.dyroMedia?.dyro_audio_stop?.();
      virtual = ms;
      reset();
    },
    live() {
      globalThis.dyroMedia?.dyro_audio_stop?.();
      virtual = null;
      reset();
    },
    now, dispose
  };
})();
