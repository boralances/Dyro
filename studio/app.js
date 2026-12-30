(() => {
  let dyhEditor = null;
  let dyaEditor = null;
  let activeView = "dyh";
  let isSyncing = false;
  let debounceTimer = null;
  let examples = [];
  let lastDiagnostics = [];

  const exampleSelect = document.getElementById("example-select");
  const btnFormat = document.getElementById("btn-format");
  const btnRun = document.getElementById("btn-run");
  const btnWasm = document.getElementById("btn-wasm");
  const irStatus = document.getElementById("ir-status");
  const consoleOutput = document.getElementById("console-output");
  const timingBadge = document.getElementById("timing-badge");
  const diagCount = document.getElementById("diag-count");
  const diagList = document.getElementById("diag-list");
  const diagJson = document.getElementById("diag-json");
  const toggleRawJson = document.getElementById("toggle-raw-json");
  const wasmFrame = document.getElementById("wasm-frame");

  function switchTab(tabName) {
    document.querySelectorAll(".tab").forEach((t) => {
      t.classList.toggle("active", t.dataset.tab === tabName);
    });
    document.querySelectorAll(".tab-panel").forEach((p) => {
      p.classList.toggle("active", p.id === `tab-${tabName}`);
    });
  }

  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  toggleRawJson.addEventListener("change", () => {
    diagList.classList.toggle("hidden", toggleRawJson.checked);
    diagJson.classList.toggle("hidden", !toggleRawJson.checked);
  });

  function getValue(view) {
    const ed = view === "dyh" ? dyhEditor : dyaEditor;
    return ed ? ed.getValue() : "";
  }

  function setValue(view, val) {
    const ed = view === "dyh" ? dyhEditor : dyaEditor;
    if (!ed) return;
    if (ed.getValue() === val) return;
    isSyncing = true;
    ed.setValue(val);
    isSyncing = false;
  }

  function setMarkers(view, diags) {
    if (!window.monaco) return;
    const ed = view === "dyh" ? dyhEditor : dyaEditor;
    if (!ed || !ed.getModel) return;
    const markers = (diags || []).map((d) => ({
      severity: window.monaco.MarkerSeverity.Error,
      startLineNumber: Math.max(1, d.line || 1),
      startColumn: Math.max(1, d.col || 1),
      endLineNumber: Math.max(1, d.line || 1),
      endColumn: Math.max(2, (d.end_col || d.col || 1) + 1),
      message: `[${d.code}] ${d.message}${d.hint ? ` (hint: ${d.hint})` : ""}`,
    }));
    window.monaco.editor.setModelMarkers(ed.getModel(), "dyro", markers);
  }

  function renderDiagnostics(diags) {
    lastDiagnostics = diags || [];
    diagCount.textContent = String(lastDiagnostics.length);
    diagJson.textContent = JSON.stringify(
      { ok: lastDiagnostics.length === 0, diagnostics: lastDiagnostics },
      null,
      2
    );
    diagList.innerHTML = "";
    if (lastDiagnostics.length === 0) {
      diagList.innerHTML = '<div style="color:#94a3b8;font-size:12.5px;">No diagnostics. Core IR is valid.</div>';
      return;
    }
    for (const d of lastDiagnostics) {
      const div = document.createElement("div");
      div.className = "diag-item";
      div.textContent = `[${d.code}] line ${d.line}:${d.col} — ${d.message}${d.hint ? ` (hint: ${d.hint})` : ""}`;
      div.addEventListener("click", () => {
        const ed = activeView === "dyh" ? dyhEditor : dyaEditor;
        if (ed && ed.revealPositionInCenter) {
          ed.revealPositionInCenter({ lineNumber: d.line, column: d.col });
          ed.setPosition({ lineNumber: d.line, column: d.col });
          ed.focus();
        }
      });
      diagList.appendChild(div);
    }
  }

  async function projectFrom(view) {
    activeView = view;
    const code = getValue(view);
    try {
      const resp = await fetch("/api/project", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ view, code }),
      });
      const data = await resp.json();
      if (data.ok) {
        setValue(data.opposite_view, data.projected_code || "");
        setMarkers("dyh", []);
        setMarkers("dya", []);
        renderDiagnostics([]);
        irStatus.className = "status-pill status-ok";
        irStatus.textContent = `IR Synced · ${data.ir_summary || "ok"}`;
        btnWasm.disabled = !data.has_view;
      } else {
        setMarkers(view, data.diagnostics || []);
        renderDiagnostics(data.diagnostics || []);
        irStatus.className = "status-pill status-err";
        irStatus.textContent = `${(data.diagnostics || []).length} Error(s)`;
      }
    } catch (err) {
      irStatus.className = "status-pill status-err";
      irStatus.textContent = "Server Offline";
    }
  }

  function scheduleProject(view) {
    if (isSyncing) return;
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => projectFrom(view), 250);
  }

  async function handleFormat() {
    const code = getValue(activeView);
    const resp = await fetch("/api/format", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ view: activeView, code }),
    });
    const data = await resp.json();
    if (data.ok && typeof data.formatted_code === "string") {
      setValue(activeView, data.formatted_code);
      await projectFrom(activeView);
    } else {
      renderDiagnostics(data.diagnostics || []);
      switchTab("diagnostics");
    }
  }

  async function handleRun() {
    switchTab("console");
    consoleOutput.textContent = "Compiling natively via rustc -C opt-level=3...";
    timingBadge.textContent = "";
    const resp = await fetch("/api/run", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ view: activeView, code: getValue(activeView) }),
    });
    const data = await resp.json();
    if (data.ok) {
      const out = (data.stdout || "") + (data.stderr ? `\n[stderr]\n${data.stderr}` : "");
      consoleOutput.textContent = out.trim().length > 0 ? out : "(program exited with no output)";
      timingBadge.textContent = `compile: ${data.compile_ms}ms · run: ${data.run_ms}ms`;
    } else {
      consoleOutput.textContent = data.stderr || "Compilation/execution failed.";
      if (data.diagnostics && data.diagnostics.length > 0) {
        renderDiagnostics(data.diagnostics);
      }
    }
  }

  async function handleWasmPreview() {
    switchTab("preview");
    irStatus.textContent = "Building WASM...";
    const resp = await fetch("/api/build-wasm", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ view: activeView, code: getValue(activeView) }),
    });
    const data = await resp.json();
    if (data.ok && data.preview_url) {
      wasmFrame.src = data.preview_url;
      timingBadge.textContent = `wasm build: ${data.build_ms}ms`;
      irStatus.className = "status-pill status-ok";
      irStatus.textContent = "WASM Ready";
    } else {
      switchTab("console");
      consoleOutput.textContent = data.stderr || "WASM build failed.";
      irStatus.className = "status-pill status-err";
      irStatus.textContent = "WASM Error";
    }
  }

  btnFormat.addEventListener("click", handleFormat);
  btnRun.addEventListener("click", handleRun);
  btnWasm.addEventListener("click", handleWasmPreview);

  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      handleRun();
    } else if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      handleFormat();
    }
  });

  // Resizers
  const splitV = document.getElementById("split-v");
  const paneLeft = document.getElementById("pane-left");
  const workspace = document.getElementById("workspace");
  splitV.addEventListener("mousedown", (e) => {
    e.preventDefault();
    const onMove = (ev) => {
      const rect = workspace.getBoundingClientRect();
      const pct = Math.max(20, Math.min(80, ((ev.clientX - rect.left) / rect.width) * 100));
      paneLeft.style.flex = `0 0 ${pct}%`;
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  });

  const splitH = document.getElementById("split-h");
  const drawer = document.getElementById("drawer");
  splitH.addEventListener("mousedown", (e) => {
    e.preventDefault();
    const onMove = (ev) => {
      const h = Math.max(110, Math.min(window.innerHeight - 240, window.innerHeight - ev.clientY - 12));
      drawer.style.height = `${h}px`;
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  });

  async function loadExamples() {
    const resp = await fetch("/api/examples");
    const data = await resp.json();
    examples = data.examples || [];
    exampleSelect.innerHTML = "";
    examples.forEach((ex, idx) => {
      const opt = document.createElement("option");
      opt.value = String(idx);
      opt.textContent = ex.title;
      exampleSelect.appendChild(opt);
    });
    exampleSelect.addEventListener("change", () => {
      const ex = examples[Number(exampleSelect.value)];
      if (ex) {
        setValue("dyh", ex.dyh);
        projectFrom("dyh");
      }
    });
    if (examples.length > 0) {
      setValue("dyh", examples[0].dyh);
      projectFrom("dyh");
    }
  }

  function initFallbackEditors() {
    const makeTa = (mountId, view) => {
      const el = document.getElementById(mountId);
      const ta = document.createElement("textarea");
      ta.className = "fallback-textarea";
      el.appendChild(ta);
      ta.addEventListener("input", () => scheduleProject(view));
      return {
        getValue: () => ta.value,
        setValue: (v) => { ta.value = v; },
      };
    };
    dyhEditor = makeTa("editor-dyh", "dyh");
    dyaEditor = makeTa("editor-dya", "dya");
    loadExamples();
  }

  function initMonaco() {
    if (typeof window.require !== "function") {
      initFallbackEditors();
      return;
    }
    window.require.config({
      paths: { vs: "https://cdn.jsdelivr.net/npm/monaco-editor@0.47.0/min/vs" },
    });
    window.require(
      ["vs/editor/editor.main"],
      () => {
        monaco.languages.register({ id: "dyro-human" });
        monaco.languages.register({ id: "dyro-ai" });

        const makeTokens = (commentRegex, extraKw) => ({
          tokenizer: {
            root: [
              [commentRegex, "comment"],
              [/"([^"\\]|\\.)*"/, "string"],
              [/!(pure|io|dom|async)\b/, "annotation"],
              [new RegExp(`\\b(fn|async|await|struct|enum|match|import|use|extern|crate|from|state|style|view|el|text|if|elif|else|for|in|while|return|and|or|not|true|false|${extraKw})\\b`), "keyword"],
              [/\b(int|float|bool|str|void|list|Map|Option|Result|Some|None|Ok|Err)\b/, "type"],
              [/\b(own|ref|mutref|mut|let)\b/, "storage"],
              [/\b\d+(\.\d+)?\b/, "number"],
            ],
          },
        });

        monaco.languages.setMonarchTokensProvider("dyro-human", makeTokens(/#.*$/, "import"));
        monaco.languages.setMonarchTokensProvider("dyro-ai", makeTokens(/\/\/.*$/, "use"));

        monaco.editor.defineTheme("dyro-glass", {
          base: "vs-dark",
          inherit: true,
          rules: [
            { token: "keyword", foreground: "38bdf8", fontStyle: "bold" },
            { token: "type", foreground: "a78bfa" },
            { token: "storage", foreground: "f472b6" },
            { token: "annotation", foreground: "34d399", fontStyle: "bold" },
            { token: "string", foreground: "fbbf24" },
            { token: "number", foreground: "fb923c" },
            { token: "comment", foreground: "64748b", fontStyle: "italic" },
          ],
          colors: {
            "editor.background": "#0b112000",
          },
        });

        const opts = {
          theme: "dyro-glass",
          fontFamily: "'JetBrains Mono', Consolas, monospace",
          fontSize: 13.5,
          minimap: { enabled: false },
          automaticLayout: true,
          scrollBeyondLastLine: false,
          padding: { top: 10 },
        };

        dyhEditor = monaco.editor.create(document.getElementById("editor-dyh"), {
          ...opts,
          language: "dyro-human",
          value: "",
        });
        dyaEditor = monaco.editor.create(document.getElementById("editor-dya"), {
          ...opts,
          language: "dyro-ai",
          value: "",
        });

        dyhEditor.onDidChangeModelContent(() => scheduleProject("dyh"));
        dyaEditor.onDidChangeModelContent(() => scheduleProject("dya"));
        loadExamples();
      },
      () => initFallbackEditors()
    );
  }

  initMonaco();
})();
