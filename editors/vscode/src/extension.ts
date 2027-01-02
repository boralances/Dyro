import { createHash } from "crypto";
import { execFile } from "child_process";
import { promisify } from "util";
import * as path from "path";
import * as fs from "fs";
import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

interface Projection {
  ok: boolean;
  projected: string | null;
  targetView: "dyh" | "dya" | null;
  diagnostics: Array<{ message: string }>;
}

const scheme = "dyro-preview";
let client: LanguageClient | undefined;

function isSource(doc: vscode.TextDocument) {
  return doc.uri.scheme === "file" && /^dyro-(human|ai)$/.test(doc.languageId);
}

function opposite(uri: vscode.Uri, targetScheme: string) {
  const ext = uri.path.endsWith(".dyh") ? ".dya" : ".dyh";
  return uri.with({ scheme: targetScheme, path: uri.path.slice(0, -4) + ext });
}

function visible(uri: vscode.Uri) {
  return vscode.window.visibleTextEditors.find(e => e.document.uri.toString() === uri.toString());
}

function report(error: unknown) {
  void vscode.window.showErrorMessage("Dyro: " + (error instanceof Error ? error.message : String(error)));
}

class Previews implements vscode.TextDocumentContentProvider, vscode.Disposable {
  private readonly updates = new vscode.EventEmitter<vscode.Uri>();
  readonly onDidChange = this.updates.event;
  private readonly timers = new Map<string, NodeJS.Timeout>();

  constructor(private readonly project: (doc: vscode.TextDocument) => Promise<Projection>) {}

  async provideTextDocumentContent(uri: vscode.Uri, token: vscode.CancellationToken) {
    // Derive the source from the URI so restored tabs also work after reload.
    const prefix = uri.path.endsWith(".dya") ? "// " : "# ";
    const notice = (message: string) => prefix + message.replace(/[\r\n]+/g, " ") + "\n";
    try {
      const doc = await vscode.workspace.openTextDocument(opposite(uri, "file"));
      const version = doc.version;
      const result = await this.project(doc);
      if (token.isCancellationRequested || version !== doc.version || doc.isClosed) return;
      if (result.ok && result.projected !== null) return result.projected;
      return notice("Preview paused: " + (result.diagnostics[0]?.message || "See Problems for details."));
    } catch (err) {
      return notice("Preview unavailable: " + String(err));
    }
  }

  changed(doc: vscode.TextDocument) {
    if (!isSource(doc)) return;
    const uri = opposite(doc.uri, scheme);
    const key = uri.toString();
    if (!vscode.workspace.textDocuments.some(d => d.uri.toString() === key)) return;
    this.cancel(uri);
    this.timers.set(key, setTimeout(() => {
      this.timers.delete(key);
      this.updates.fire(uri);
    }, 180));
  }

  cancel(uri: vscode.Uri) {
    const key = uri.toString();
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
  }

  dispose() {
    for (const timer of this.timers.values()) clearTimeout(timer);
    this.timers.clear();
    this.updates.dispose();
  }
}

const execute = promisify(execFile);
type Signature = [string, [string, string, string][], string];

function resolveEntry(doc: vscode.TextDocument) {
  const file = doc.uri.fsPath;
  const root = vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath;
  let cwd = path.dirname(file);
  while (root && !path.relative(root, cwd).startsWith("..")) {
    const manifest = path.join(cwd, "dyro.toml");
    if (fs.existsSync(manifest)) {
      const pkg = fs.readFileSync(manifest, "utf8").split(/^\s*\[package\].*$/m)[1]?.split(/^\s*\[/m)[0] || "";
      const entry = pkg.match(/^\s*entry\s*=\s*["']([^"']+)["']/m)?.[1];
      if (entry && path.relative(path.resolve(cwd, entry), file) === "") {
        const target = pkg.match(/^\s*target\s*=\s*["'](\w+)["']/m)?.[1] || "native";
        return { cwd, inputs: [] as string[], target };
      }
      break;
    }
    if (cwd === root || path.dirname(cwd) === cwd) break;
    cwd = path.dirname(cwd);
  }
  return { cwd: path.dirname(file), inputs: [file], target: "" };
}

export function activate(context: vscode.ExtensionContext) {
  const exe = context.asAbsolutePath("bin/dyro.exe");
  const bundled = process.platform === "win32" && fs.existsSync(exe) ? exe : "dyro";
  const binary = vscode.workspace.getConfiguration("dyro").get<string>("binaryPath") || bundled;
  const server = new LanguageClient("dyroLsp", "Dyro Language Server",
    { command: binary, args: ["lsp"] },
    { documentSelector: [
      { scheme: "file", language: "dyro-human" },
      { scheme: "file", language: "dyro-ai" },
    ] });
  client = server;
  const ready = server.start();
  ready.catch(report);

  async function project(doc: vscode.TextDocument) {
    await ready;
    return server.sendRequest<Projection>("dyro/projectView", {
      uri: doc.uri.toString(), text: doc.getText(),
    });
  }

  let signatures: Promise<Signature[]> | undefined;
  context.subscriptions.push(vscode.languages.registerCompletionItemProvider(
    ["dyro-human", "dyro-ai"], {
      async provideCompletionItems(doc, pos) {
        const prefix = doc.lineAt(pos.line).text.slice(0, pos.character);
        const match = prefix.match(/\b(std::(?:three|audio|web)::)(\w*)$/);
        if (!match) return;
        signatures ??= execute(binary, ["capabilities", "--json"], { timeout: 10000, windowsHide: true })
          .then(({ stdout }) => JSON.parse(stdout).media_signatures || [])
          .catch(() => { signatures = undefined; return []; });
        const ai = doc.languageId === "dyro-ai";
        const items: vscode.CompletionItem[] = [];
        for (const [full, args, result] of await signatures!) {
          if (!full.startsWith(match[0])) continue;
          const name = full.slice(match[1].length);
          const item = new vscode.CompletionItem(name, vscode.CompletionItemKind.Function);
          const mode = (m: string) => ai ? m + " " : "";
          item.detail = full + "(" + args.map(([n,m,t]) => n + ": " + mode(m) + t).join(", ") + ") -> " + result + " !dom";
          const call = new vscode.SnippetString().appendText(name + "(");
          args.forEach(([n,m,t], i) => {
            call.appendText((i ? ", " : "") + mode(m));
            call.appendPlaceholder(t === "str" ? '"' + n + '"' : n);
          });
          item.insertText = call.appendText(")");
          items.push(item);
        }
        return items;
      }
    }, ":"
  ));

  const previews = new Previews(project);
  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 100);
  function updateStatus(editor?: vscode.TextEditor) {
    if (!editor || (!isSource(editor.document) && editor.document.uri.scheme !== scheme)) {
      status.hide();
      return;
    }
    const preview = editor.document.uri.scheme === scheme;
    const view = editor.document.languageId === "dyro-human" ? "Human" : "AI";
    status.text = preview ? "$(arrow-left) Dyro: Return to Source" : "$(symbol-method) Dyro: " + view;
    status.command = preview ? "dyro.toggleView" : "dyro.actions";
    status.tooltip = preview ? "Focus the editable source" : "Dyro actions\nCompiler: " + binary;
    status.show();
  }

  context.subscriptions.push(
    previews, status,
    vscode.workspace.registerTextDocumentContentProvider(scheme, previews),
    vscode.workspace.onDidChangeTextDocument(e => {
      if (e.contentChanges.length) previews.changed(e.document);
    }),
    vscode.workspace.onDidCloseTextDocument(doc => previews.cancel(doc.uri)),
    vscode.window.onDidChangeActiveTextEditor(updateStatus)
  );
  updateStatus(vscode.window.activeTextEditor);

  function command(id: string, handler: (doc: vscode.TextDocument) => Promise<void>) {
    context.subscriptions.push(vscode.commands.registerCommand("dyro." + id, async () => {
      const doc = vscode.window.activeTextEditor?.document;
      if (!doc || !(isSource(doc) || (id === "toggleView" && doc.uri.scheme === scheme))) {
        void vscode.window.showWarningMessage("Open a saved .dyh or .dya source file first.");
        return;
      }
      try { await handler(doc); } catch (error) { report(error); }
    }));
  }

  command("actions", async () => {
    const items = [
      ["$(split-horizontal) Open Live Dual View", "dyro.openDualView"],
      ["$(arrow-swap) Toggle Human/AI View", "dyro.toggleView"],
      ["$(symbol-keyword) Format Document", "editor.action.formatDocument"],
      ["$(check) Check", "dyro.check"],
      ["$(verified) Verify Both Views", "dyro.verify"],
      ["$(play) Run", "dyro.run"],
      ["$(open-preview) Preview in Browser", "dyro.previewWeb"],
      ["$(export) Export HTML", "dyro.exportHtml"],
      ["$(tools) Build", "dyro.build"],
      ["$(beaker) Test File", "dyro.test"],
    ].map(([label, id]) => ({ label, id }));
    const choice = await vscode.window.showQuickPick(items, { placeHolder: "Dyro actions" });
    if (choice) await vscode.commands.executeCommand(choice.id);
  });

  command("openDualView", async doc => {
    const uri = opposite(doc.uri, scheme);
    if (visible(uri)) return;
    const preview = await vscode.workspace.openTextDocument(uri);
    await vscode.window.showTextDocument(preview, {
      viewColumn: vscode.ViewColumn.Beside, preserveFocus: true, preview: false,
    });
  });

  command("toggleView", async doc => {
    if (doc.uri.scheme === scheme) {
      const source = opposite(doc.uri, "file");
      const editor = visible(source);
      await vscode.window.showTextDocument(editor?.document || await vscode.workspace.openTextDocument(source),
        { viewColumn: editor?.viewColumn, preview: false });
      return;
    }
    const version = doc.version;
    const result = await project(doc);
    if (doc.version !== version || doc.isClosed) return;
    if (!result.ok || !result.targetView || result.projected === null) {
      throw new Error(result.diagnostics[0]?.message || "Fix source errors before switching views.");
    }
    const sibling = opposite(doc.uri, "file");
    if (fs.existsSync(sibling.fsPath)) {
      const other = await vscode.workspace.openTextDocument(sibling);
      if (other.getText().replace(/\r/g, "") === result.projected.replace(/\r/g, "")) {
        await vscode.window.showTextDocument(other);
        return;
      }
    }
    // A different file on disk (or unsaved sibling) must never be overwritten.
    const copy = await vscode.workspace.openTextDocument({
      content: result.projected, language: result.targetView === "dya" ? "dyro-ai" : "dyro-human",
    });
    await vscode.window.showTextDocument(copy);
  });

  async function html(doc: vscode.TextDocument, preview: boolean) {
    const { cwd, inputs } = resolveEntry(doc);
    const output = preview
      ? vscode.Uri.joinPath(context.globalStorageUri, createHash("sha256").update(doc.uri.toString()).digest("hex") + ".html")
      : await vscode.window.showSaveDialog({
          defaultUri: vscode.Uri.file(doc.uri.fsPath.slice(0, -4) + ".html"),
          filters: { "HTML": ["html"] }, saveLabel: "Export HTML"
        });
    if (!output) return;
    if (!/\.html$/i.test(output.fsPath)) throw new Error("Choose an .html file.");
    if (preview) await vscode.workspace.fs.createDirectory(context.globalStorageUri);
    const args = ["build", ...inputs, "--target", "html", ...(preview ? ["--dev"] : []), "-o", output.fsPath];
    await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: "Building Dyro HTML" },
      () => execute(binary, args, { cwd, windowsHide: true, maxBuffer: 4194304 }));
    if (preview) {
      if (!await vscode.env.openExternal(output)) throw new Error("Could not open " + output.fsPath);
    } else {
      void vscode.window.showInformationMessage("Exported " + output.fsPath);
    }
  }

  for (const action of ["check", "verify", "run", "build", "test", "previewWeb", "exportHtml"]) {
    command(action, async doc => {
      if (doc.isDirty && !(await doc.save())) return;
      const file = doc.uri.fsPath;
      const { cwd, inputs, target } = resolveEntry(doc);
      if (action === "previewWeb" || action === "exportHtml" ||
          (action === "run" && ["html", "wasm"].includes(target))) {
        return html(doc, action !== "exportHtml");
      }
      const args = action === "verify" ? ["check", ...inputs, "--roundtrip"] :
        action === "test" ? [action, file] : [action, ...inputs];
      if ((action === "check" || action === "verify") && target) args.push("--target", target);
      const execution = new vscode.ProcessExecution(binary, args, { cwd });
      const task = new vscode.Task({ type: "dyro", action, file },
        vscode.workspace.getWorkspaceFolder(doc.uri) || vscode.TaskScope.Workspace,
        action + " " + path.basename(file), "Dyro", execution);
      task.presentationOptions = { reveal: vscode.TaskRevealKind.Always, clear: true };
      await vscode.tasks.executeTask(task);
    });
  }
}

export function deactivate() {
  return client?.stop();
}
