const { spawn } = require("node:child_process");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const cli = process.argv[2] || "release/dyro.exe";
const child = spawn(cli, ["lsp"], {stdio:["pipe", "pipe", "inherit"]});
const timer = setTimeout(() => child.kill(), 15000);
const file = path.resolve("examples/sum_even.dyh");
const uri = pathToFileURL(file).href;
const text = fs.readFileSync(file, "utf8");
const messages = [
  {id:1, method:"initialize",params:{capabilities:{}}},
  {method:"initialized",params:{}},
  {method:"textDocument/didOpen",params:{textDocument:{uri,languageId:"dyro-human",version:1,text}}},
  {id:2,method:"dyro/projectView",params:{uri,text}},
  {id:3,method:"textDocument/formatting",params:{textDocument:{uri},options:{tabSize:4,insertSpaces:true}}},
  {id:4,method:"shutdown",params:null},
  {method:"exit",params:null}
];
let output = Buffer.alloc(0);
child.stdout.on("data", chunk => {output=Buffer.concat([output,chunk]);});
child.on("close", code => {
  clearTimeout(timer);
  assert.equal(code,0);
  const responses = new Map();
  while (output.length) {
    const split = output.indexOf("\r\n\r\n");
    assert.ok(split > 0);
    const length = +output.subarray(0,split).toString().match(/Content-Length: (\d+)/i)[1];
    const obj = JSON.parse(output.subarray(split+4,split+4+length).toString());
    responses.set(obj.id,obj);
    output=output.subarray(split+4+length);
  }
  assert.ok(responses.get(1).result.capabilities.hoverProvider);
  assert.equal(responses.get(2).result.targetView,"dya");
  assert.match(responses.get(2).result.projected,/fn main\(\) -> void !io/);
  assert.ok(Array.isArray(responses.get(3).result));
  console.log("PASS LSP initialization, projection, formatting and shutdown");
});
for (const msg of messages) {
  const body=JSON.stringify({jsonrpc:"2.0",...msg});
  child.stdin.write("Content-Length: "+Buffer.byteLength(body)+"\r\n\r\n"+body);
}
child.stdin.end();
