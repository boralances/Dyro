// Exercise the compiled extension against a small editor adapter. The real
// language server protocol is tested separately by scripts/check-lsp.cjs.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const vm = require("node:vm");

function setup(t, exec) {
  const commands = {}, calls = [], updates = [], docs = [];
  let changed, provider;
  class Uri {
    static joinPath(base,name){return new Uri(path.join(base.fsPath,name));}
    constructor(name, scheme="file") { this.path=name; this.scheme=scheme; this.fsPath=name; }
    toString() { return this.scheme + ":" + this.path; }
    with({path,scheme}) { return new Uri(path,scheme); }
  }
  function doc(name) {
    const d={uri:new Uri(name),version:1,languageId:"dyro-human", getText:()=>"fn main():\n    pass\n"};
    docs.push(d);
    return d;
  }
  const workspace = {
    fs:{createDirectory:async()=>{}}, getConfiguration:()=>({get:()=>""}), getWorkspaceFolder:()=>undefined,
    registerTextDocumentContentProvider:(_,p)=>{provider=p;},
    onDidChangeTextDocument:fn=>{changed=fn;}, onDidCloseTextDocument:()=>{},
    textDocuments:docs,
    openTextDocument:async uri=>docs.find(d=>d.uri.toString()===uri.toString()) || {uri}
  };
  const window = {
    withProgress:(_,fn)=>fn(), visibleTextEditors:[], createStatusBarItem:()=>({hide(){},show(){}}),
    onDidChangeActiveTextEditor:()=>{}, showErrorMessage:assert.fail,
    showTextDocument:async (document,opts)=>calls.push({document,opts})
  };
  const editor = {
    Uri, ProgressLocation:{Notification:1},env:{openExternal:async uri=>{calls.push(uri);return true;}},
    CompletionItemKind:{Function:3},CompletionItem:class {},SnippetString:class {value="";appendText(s){this.value+=s;return this;}appendPlaceholder(s){return this.appendText(s);}},
    languages:{registerCompletionItemProvider:(_,p)=>{workspace.completions=p;}}, workspace, window, StatusBarAlignment:{Right:1}, ViewColumn:{Beside:2},
    TaskScope:{Workspace:3}, TaskRevealKind:{Always:1},
    commands:{registerCommand:(name,fn)=>commands[name]=fn},
    EventEmitter:class {fire(uri){updates.push(uri.path);} dispose(){}},
    ProcessExecution:class {constructor(bin,args,opts){Object.assign(this,{bin,args,opts});}},
    Task:class {constructor(def,scope,name,source,execution){this.execution=execution;}},
    tasks:{executeTask:task=>calls.push(task)}
  };
  const server={start:async()=>{},sendRequest:async()=>({ok:false,diagnostics:[{message:"Missing return"}]})};
  const api={};
  vm.runInNewContext(fs.readFileSync(path.join(__dirname,"../out/extension.js"),"utf8"),{
    exports:api, process, setTimeout, clearTimeout,
    require:id=>id==="child_process" && exec?{execFile:exec}:id==="vscode"?editor:id==="vscode-languageclient/node"?
      {LanguageClient:class {constructor(){return server;}}}:require(id)
  });
  api.activate({globalStorageUri:new Uri("/cache"),asAbsolutePath:()=>"",subscriptions:[]});
  t.after(()=>provider.dispose());
  return {workspace,doc,calls,updates,server,provider,window,
    run:(d,action)=>{window.activeTextEditor={document:d};return commands["dyro."+action]();},
    change:d=>{d.version++;changed({document:d,contentChanges:[{}]});},
    preview:d=>{const p={uri:d.uri.with({scheme:"dyro-preview",path:d.uri.path.slice(0,-3)+"dya"})}; docs.push(p); return p;}
  };
}

test("two folders with the same basename refresh independently",async t=>{
  const h=setup(t),a=h.doc("/a/main.dyh"),b=h.doc("/b/main.dyh");
  h.preview(a);h.preview(b);h.change(a);h.change(b);h.change(a);
  await new Promise(resolve=>setTimeout(resolve,260));
  assert.deepEqual(h.updates.sort(),["/a/main.dya","/b/main.dya"]);
});

test("preview explains errors, recovers and rejects a superseded response",async t=>{
  const h=setup(t),d=h.doc("/score.dyh"),p=h.preview(d);
  const read=()=>h.provider.provideTextDocumentContent(p.uri,{isCancellationRequested:false});
  assert.match(await read(),/Preview paused: Missing return/);
  h.server.sendRequest=async()=>({ok:true,projected:"current"});
  assert.equal(await read(),"current");
  // Edit only after the server has received the old document snapshot.
  let sent, finish;
  const received=new Promise(resolve=>{sent=resolve;});
  h.server.sendRequest=()=>new Promise(resolve=>{finish=resolve; sent();});
  const old=read();
  await received;
  h.change(d);
  finish({ok:true,projected:'superseded'});
  assert.equal(await old,undefined);
});

test("return from preview reuses the open source editor",async t=>{
  const h=setup(t),d=h.doc("/score.dyh");
  h.window.visibleTextEditors.push({document:d,viewColumn:1});
  await h.run(h.preview(d),"toggleView");
  assert.equal(h.calls[0].document,d);
  assert.equal(h.calls[0].opts.viewColumn,1);
});

test("a cancelled save prevents running and paths remain a single argument",async t=>{
  const h=setup(t),d=h.doc("/a folder/test & scores.dyh");
  d.isDirty=true; d.save=async()=>false;
  await h.run(d,"run");
  assert.equal(h.calls.length,0);
  d.save=async()=>true;
  for(const action of ["run","check","build","test"]){
    await h.run(d,action);
    assert.deepEqual([...h.calls.pop().execution.args],[action,d.uri.fsPath]);
  }
});

test("manifest entry keeps project target and web metadata, other sources stay independent",async t=>{
  const h=setup(t),root=path.resolve(__dirname,"../../../examples/projects/tide");
  h.workspace.getWorkspaceFolder=()=>({uri:{fsPath:root}});
  const doc=h.doc(path.join(root,"src/main.dyh"));
  await h.run(doc,"build");
  const build=h.calls.pop().execution;
  assert.equal(build.opts.cwd,root);
  assert.deepEqual([...build.args],["build"]);
  await h.run(doc,"check");
  assert.deepEqual([...h.calls.pop().execution.args],["check","--target","html"]);
  const ai=h.doc(path.join(root,"views/main.dya"));
  await h.run(ai,"build");
  assert.deepEqual([...h.calls.pop().execution.args],["build",ai.uri.fsPath]);
});

test("preview only opens a successful HTML build",async t=>{
  let args,fail=true;
  const h=setup(t,(_,a,opts,cb)=>{args=a; cb(fail?new Error("invalid shader"):null,"");});
  const doc=h.doc("/folder & space/main.dyh");
  const errors=[];
  h.window.showErrorMessage=e=>errors.push(e);
  await h.run(doc,"previewWeb");
  assert.match(errors[0],/invalid shader/);
  assert.equal(h.calls.length,0);
  fail=false;
  await h.run(doc,"previewWeb");
  assert.deepEqual([...args.slice(0,-1)],["build",doc.uri.fsPath,"--target","html","--dev","-o"]);
  assert.equal(h.calls[0].fsPath,args.at(-1));
});

test("browser completions use compiler modes only in AI view",async t=>{
  const signatures=[["std::three::tile",[["id","ref","str"],["x","own","float"],["y","own","float"]],"void"]];
  const h=setup(t,(_,a,opts,cb)=>cb(null,{stdout:JSON.stringify({media_signatures:signatures})}));
  const d=h.doc("/app.dyh");
  d.lineAt=()=>({text:"std::three::ti"});
  const read=async()=> (await h.workspace.completions.provideCompletionItems(d,{line:0,character:14}))[0];
  assert.equal((await read()).insertText.value,'tile("id", x, y)');
  d.languageId="dyro-ai";
  assert.equal((await read()).insertText.value,'tile(ref "id", own x, own y)');
});

test("verify both views checks the manifest entry and explicit files",async t=>{
  const h=setup(t),root=path.resolve(__dirname,"../../../examples/projects/tide");
  h.workspace.getWorkspaceFolder=()=>({uri:{fsPath:root}});
  await h.run(h.doc(path.join(root,"src/main.dyh")),"verify");
  assert.deepEqual([...h.calls.pop().execution.args],["check","--roundtrip","--target","html"]);
  const ai=h.doc(path.join(root,"views/main.dya"));
  await h.run(ai,"verify");
  assert.deepEqual([...h.calls.pop().execution.args],["check",ai.uri.fsPath,"--roundtrip"]);
});
