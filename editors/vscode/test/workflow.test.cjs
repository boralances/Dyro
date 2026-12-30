// Exercise the compiled extension against a small editor adapter. The real
// language server protocol is tested separately by scripts/check-lsp.cjs.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const vm = require("node:vm");

function setup(t) {
  const commands = {}, calls = [], updates = [], docs = [];
  let changed, provider;
  class Uri {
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
    getConfiguration:()=>({get:()=>""}), getWorkspaceFolder:()=>undefined,
    registerTextDocumentContentProvider:(_,p)=>{provider=p;},
    onDidChangeTextDocument:fn=>{changed=fn;}, onDidCloseTextDocument:()=>{},
    textDocuments:docs,
    openTextDocument:async uri=>docs.find(d=>d.uri.toString()===uri.toString()) || {uri}
  };
  const window = {
    visibleTextEditors:[], createStatusBarItem:()=>({hide(){},show(){}}),
    onDidChangeActiveTextEditor:()=>{}, showErrorMessage:assert.fail,
    showTextDocument:async (document,opts)=>calls.push({document,opts})
  };
  const editor = {
    workspace, window, StatusBarAlignment:{Right:1}, ViewColumn:{Beside:2},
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
    require:id=>id==="vscode"?editor:id==="vscode-languageclient/node"?
      {LanguageClient:class {constructor(){return server;}}}:require(id)
  });
  api.activate({asAbsolutePath:()=>"",subscriptions:[]});
  t.after(()=>provider.dispose());
  return {doc,calls,updates,server,provider,window,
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
