const fs = require("node:fs");
const path = require("node:path");
process.chdir(path.join(__dirname, ".."));
const files = ["README.md", "CONTRIBUTING.md", "MCP_SETUP.md", "editors/vscode/README.md", "examples/projects/README.md", "stress-v08/PROJECT-AUDIT.md"];
for (const dir of ["docs", "wiki"]) {
  for (const name of fs.readdirSync(dir)) if (name.endsWith(".md")) files.push(path.join(dir, name));
}
let links = 0;
for (const file of files) {
  const text = fs.readFileSync(file, "utf8");
  const linksInMarkdown = text.matchAll(/\[[^\]]*\]\(([^)]+)\)/g);
  const linksInHtml = text.matchAll(/<(?:a|img|source)\b[^>]*?\s(?:href|src|srcset)="([^"]+)"/gi);
  for (const [, url] of [...linksInMarkdown, ...linksInHtml]) {
    if (/^https?:|^#/.test(url)) continue;
    const target = path.resolve(path.dirname(file), decodeURIComponent(url.split("#")[0]));
    if (!fs.existsSync(target)) throw Error(file + " links to missing file " + target);
    links++;
  }
  for (const [, json] of text.matchAll(/```json\r?\n([\s\S]*?)```/g)) JSON.parse(json);
}
console.log(files.length + " guides checked, " + links + " local links resolved.");
