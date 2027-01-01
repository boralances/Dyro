// Dyro v1.0 Built-in Browser DevTools Inspector (--dev / Ctrl+Shift+D)
(() => {
  const state = { open: false, tab: 'state', renders: 0, lastMs: 0, keyedCount: 0, net: [] };
  globalThis.__dyroDev = {
    onPatch(ms, keyedCount) {
      state.renders++;
      state.lastMs = ms;
      state.keyedCount = keyedCount;
      if (state.open) render();
    },
    onFetch(method, url, status, ms, preview) {
      state.net.unshift({ method, url, status, ms: Math.round(ms), preview: String(preview || '').slice(0, 120) });
      if (state.net.length > 30) state.net.pop();
      if (state.open) render();
    },
    sources: globalThis.__dyroDevSources || { dyh: '', dya: '' }
  };

  const pill = document.createElement('button');
  pill.textContent = 'DYRO DEV';
  Object.assign(pill.style, {
    position: 'fixed', right: '14px', bottom: '14px', zIndex: '99999',
    background: 'rgba(10,18,38,0.92)', color: '#67e8f9', border: '1px solid #22d3ee',
    borderRadius: '999px', padding: '7px 14px', font: '700 11px system-ui,sans-serif',
    letterSpacing: '0.12em', cursor: 'pointer', boxShadow: '0 8px 24px rgba(0,0,0,0.45)'
  });

  const panel = document.createElement('div');
  Object.assign(panel.style, {
    position: 'fixed', right: '14px', bottom: '54px', width: '420px', maxWidth: '92vw',
    maxHeight: '62vh', zIndex: '99998', display: 'none', flexDirection: 'column',
    background: 'rgba(7,13,28,0.95)', color: '#e2e8f0', border: '1px solid rgba(56,189,248,0.4)',
    borderRadius: '14px', font: '12px/1.5 ui-monospace,Consolas,monospace',
    boxShadow: '0 20px 50px rgba(0,0,0,0.65)', overflow: 'hidden', backdropFilter: 'blur(12px)'
  });

  function render() {
    panel.style.display = state.open ? 'flex' : 'none';
    if (!state.open) return;
    const tabs = ['state', 'perf', 'net', 'dyh', 'dya'];
    const nav = tabs.map(t =>
      `<button data-t="${t}" style="background:${state.tab===t?'#0e7490':'transparent'};color:${state.tab===t?'#fff':'#94a3b8'};border:0;padding:6px 10px;border-radius:6px;cursor:pointer;font:700 11px system-ui;text-transform:uppercase">${t}</button>`
    ).join('');
    let body = '';
    if (state.tab === 'state') {
      let s = '{}';
      try { s = globalThis.__dyroApp?.dyro_debug_state?.() || '(no reactive state)'; } catch (e) { s = String(e); }
      body = `<pre style="margin:0;white-space:pre-wrap;word-break:break-word;color:#a5f3fc">${esc(s)}</pre>`;
    } else if (state.tab === 'perf') {
      body = `<div>Renders: <b>${state.renders}</b></div><div>Last patch: <b>${state.lastMs.toFixed(2)} ms</b></div><div>Keyed nodes: <b>${state.keyedCount}</b></div>`;
    } else if (state.tab === 'net') {
      body = state.net.length ? state.net.map(n =>
        `<div style="padding:6px 0;border-bottom:1px solid #1e293b"><b>${esc(n.method)}</b> ${esc(n.url)} <span style="color:#34d399">${esc(n.status)}</span> (${n.ms}ms)<div style="color:#94a3b8">${esc(n.preview)}</div></div>`
      ).join('') : '<div style="color:#64748b">No fetch calls yet.</div>';
    } else if (state.tab === 'dyh') {
      body = `<pre style="margin:0;white-space:pre-wrap;color:#cbd5e1">${esc(globalThis.__dyroDev.sources.dyh || '')}</pre>`;
    } else {
      body = `<pre style="margin:0;white-space:pre-wrap;color:#fde68a">${esc(globalThis.__dyroDev.sources.dya || '')}</pre>`;
    }
    panel.innerHTML = `<div style="display:flex;gap:4px;padding:8px 10px;border-bottom:1px solid #1e293b;align-items:center;justify-content:space-between"><div>${nav}</div><span style="color:#64748b;font:10px system-ui">Ctrl+Shift+D</span></div><div style="padding:10px 12px;overflow:auto;flex:1">${body}</div>`;
    panel.querySelectorAll('button[data-t]').forEach(b => {
      b.onclick = () => { state.tab = b.dataset.t; render(); };
    });
  }
  function esc(s) { return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }
  function toggle() { state.open = !state.open; render(); }
  pill.onclick = toggle;
  addEventListener('keydown', e => {
    if (e.ctrlKey && e.shiftKey && e.code === 'KeyD') { e.preventDefault(); toggle(); }
  });
  document.body.append(panel, pill);
})();
