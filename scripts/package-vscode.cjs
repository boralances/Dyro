const fs = require("node:fs");
const path = require("node:path");
const {execFileSync} = require("node:child_process");
process.chdir(path.join(__dirname, ".."));
const src = path.resolve("editors/vscode");
const {version} = require(src + "/package.json");
const {packages} = require(src + "/package-lock.json");
const run = (bin, args) => execFileSync(bin, args, {stdio: "inherit"});
run(process.execPath, [src + "/node_modules/typescript/bin/tsc", "-p", src]);
fs.mkdirSync("target", {recursive:true});
const dir = fs.mkdtempSync("target/vsix-");
const ext = dir + "/extension/";
fs.mkdirSync(ext + "bin", {recursive:true});
fs.copyFileSync(process.argv[2] || "target/stress/release/dyro.exe", ext + "bin/dyro.exe");
const files = ["README.md","package.json","out/extension.js","snippets","syntaxes",
  "language-configuration-dya.json","language-configuration-dyh.json"];
for (const [key, pkg] of Object.entries(packages)) if (key && !pkg.dev) files.push(key);
for (const file of files) fs.cpSync(path.join(src, file), ext + file, {recursive:true});
fs.writeFileSync(dir + "/extension.vsixmanifest", `<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
<Metadata><Identity Language="en-US" Id="dyro-vscode" Version="${version}" Publisher="dyro" TargetPlatform="win32-x64"/>
<DisplayName>Dyro</DisplayName><Description xml:space="preserve">Human and AI views with the Dyro compiler</Description>
<Categories>Programming Languages,Formatters</Categories>
<Properties><Property Id="Microsoft.VisualStudio.Code.Engine" Value="^1.85.0"/></Properties></Metadata>
<Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation><Dependencies/>
<Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
<Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/></Assets>
</PackageManifest>`);
fs.writeFileSync(dir + "/[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="vsixmanifest" ContentType="text/xml"/><Default Extension="json" ContentType="application/json"/><Default Extension="js" ContentType="application/javascript"/><Default Extension="md" ContentType="text/markdown"/><Default Extension="exe" ContentType="application/octet-stream"/></Types>');
fs.mkdirSync("release",{recursive:true});
const base = "release/dyro-" + version + "-win32-x64";
run("tar.exe", ["-a","-cf",base+".zip","-C",dir,"extension.vsixmanifest","[Content_Types].xml","extension"]);
fs.renameSync(base+".zip",base+".vsix");
fs.rmSync(dir,{recursive:true,force:true});
