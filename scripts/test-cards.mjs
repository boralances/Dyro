// Exercise the compiled WASM and its JavaScript event bindings in a minimal DOM.
// This is a behavior test, not a browser layout test.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const dir = process.argv[2] || "target/example-cards";
const load = name => fs.readFileSync(path.join(dir,name));
const {initSync} = await import("data:text/javascript;base64," + load("cards.js").toString("base64"));
const invalid = [];
class Element {
  children = [];
  events = new Map();
  constructor(tag) { this.tag = tag; }
  appendChild(child) {
    if (child === this) {
      invalid.push(this.tag);
      throw Error("Self append");
    }
    this.children.push(child);
    return child;
  }
  set innerHTML(html) {
    assert.equal(html,"");
    this.children = [];
  }
  get text() { return this.children.map(c => c.text).join(""); }
  addEventListener(event, callback) { this.events.set(event,callback); }
  find(text) {
    if (this.tag === "button" && this.text === text) return this;
    for (const child of this.children) {
      const result = child.find?.(text);
      if (result) return result;
    }
  }
}
const root = new Element("div");
globalThis.Window = class Window {
  static [Symbol.hasInstance](value) { return value === globalThis; }
};
globalThis.window = globalThis;
globalThis.document = {
  activeElement:null,
  getElementById:id=>id==="app" ? root : null,
  createElement:tag=>new Element(tag),
  createTextNode:text=>({text}),
};
initSync({module:load("cards_bg.wasm")});
assert.deepEqual(invalid,[],"Nested elements attempted to append themselves");
function click(title) {
  const btn=root.find(title);
  assert(btn,"Missing "+title+" in "+root.text);
  btn.events.get("click")({});
  assert.deepEqual(invalid,[]);
}
for (const perfect of [false,true]) {
  for(const [i,answer] of ["Tokyo","Pacific","Mars","2"].entries()) {
    assert(root.text.includes("Card "+(i+1)+" of 4"),root.text);
    click("Show answer");
    assert(root.text.includes(answer),root.text);
    click(perfect || i%2 ? "I knew it" : "Review later");
  }
  assert(root.text.includes(perfect ? "Correct: 4" : "Correct: 2"),root.text);
  if(perfect) assert(root.text.includes("Perfect round!"),root.text);
  else assert.deepEqual(root.children[0].children.find(c=>c.tag==="ul").children.map(c=>c.text),
    ["The capital of Japan","The red planet"]);
  click("Play again");
  assert(root.text.includes("Card 1 of 4"));
}
console.log("PASS compiled flashcards: 2 rounds, 18 clicks, review list, scoring and reset");
