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
      ["$(play) Run", "dyro.run"],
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

  for (const action of ["check", "run", "build", "test"]) {
    command(action, async doc => {
      if (doc.isDirty && !(await doc.save())) return;
      const file = doc.uri.fsPath;
      const execution = new vscode.ProcessExecution(binary, [action, file], { cwd: path.dirname(file) });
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
