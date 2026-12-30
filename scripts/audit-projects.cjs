// Run from the repository root. Use the actual binary under test, not a long-lived editor server.
const fs = require("node:fs");
const path = require("node:path");
const {execFileSync} = require("node:child_process");
const assert = require("node:assert/strict");
const cli = path.resolve(process.argv[2] || "release/dyro.exe");
const opts = {timeout:30000,encoding:"utf8",maxBuffer:8*1024*1024};
function mcp(tool, code, view="dya") {
  const req = {jsonrpc:"2.0",id:1,method:"tools/call",params:{
    name:"dyro_"+tool,arguments:{code,view}
  }};
  const response=execFileSync(cli,["mcp"],{...opts,input:JSON.stringify(req)+"\n"});
  return JSON.parse(JSON.parse(response).result.content[0].text);
}
function ok(result) {
  assert.equal(result.ok,true,JSON.stringify(result.diagnostics?.[0] || result.stderr));
  return result;
}
function roundtrip(src) {
  ok(mcp("check",src));
  const h=ok(mcp("project",src)).projected_code;
  const a=ok(mcp("project",h,"dyh")).projected_code;
  const original=ok(mcp("ir",src)).ir;
  assert.equal(ok(mcp("ir",h,"dyh")).ir,original);
  assert.equal(ok(mcp("ir",a)).ir,original);
  assert.equal(ok(mcp("format",h,"dyh")).formatted_code,h);
  assert.equal(ok(mcp("format",src)).formatted_code,a);
  assert.equal(ok(mcp("format",a)).formatted_code,a);
}
const read = file => fs.readFileSync(file,"utf8");
for (const name of ["stack","stock","weather","cards","gates"]) {
  const root="examples/projects/"+name;
  const src=read(root+"/views/main.dya");
  roundtrip(src);
  if (!["cards","gates"].includes(name)) {
    const a=ok(mcp("run",src)).stdout;
    const b=ok(mcp("run",read(root+"/src/main.dyh"),"dyh")).stdout;
    assert.equal(a,b);
  }
  console.log("PASS",name);
}
for(const name of ["index","capture","mode","empty","nested"]){
  const src=read("stress-v08/repro/"+name+".dya");
  roundtrip(src);
  assert.equal(ok(mcp("run",src)).stdout,name==="capture"?"a\n":"");
  console.log("PASS original regression",name);
}
for(const [statement,expected] of [
  ["let x = 1;","E0107"],["let x: bool = 3;","E0101"],
  ["print(ref 1);","E0106"],["let x: int = 1; x += 1;","E0103"],
  ["match (ref Some(own 2)) { Some(x: ref int) => {} }","E0109"],
  ["let x: int = missing;","E0102"],
]){
  const result=mcp("check","fn main() -> void !pure { "+statement+" }");
  assert.equal(result.ok,false);
  assert(result.diagnostics.some(d=>d.code===expected),JSON.stringify(result));
  console.log("PASS diagnostic",expected);
}
// Known failures deliberately remain visible. A failure here is a compiler issue,
// not a passing negative test. Run every probe before returning a nonzero status.
for(const name of ["direct-ok","direct-none","closure-body","web-methods"]){
  const file="stress-v08/probes/"+name+".dya";
  const src=read(file);
  ok(mcp("check",src));
  try {
    if(name==="web-methods"){
      const rs=execFileSync(cli,["build",file,"--target","wasm","--emit-rs"],opts);
      assert(rs.includes(".push(") && rs.includes(".len()"),"list operations missing from generated Rust");
    } else roundtrip(src);
    console.log("PASS",name);
  } catch (err) {
    console.error("FAIL",name,err.message.slice(0,220));
    process.exitCode=1;
  }
}
