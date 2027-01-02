# Editors and automation

## Desktop Studio for Windows

Start **Dyro Studio.exe**. The left pane is editable. The right pane shows the latest projection. The lower panel displays diagnostics or program output. Drag either divider to resize. The starter program prints 19 and 22 on separate lines.

| Control | Action |
| --- | --- |
| Ctrl+O | Open UTF-8 .dyh or .dya source |
| Ctrl+S / Ctrl+Shift+S | Save or choose a new path |
| Switch | Project into an untitled document in the other language |
| Ctrl+Shift+F | Format the editable source |
| Ctrl+Enter | Compile and run the current buffer |

Save before switching if the current source matters. An unsaved buffer runs in the process working directory. A saved buffer runs in the file's directory. The executable unpacks its embedded CLI into a temporary folder while running. Projection works offline. Run requires rustc and a linker. Use CLI builds for imports, dependencies and games.

## Browser Studio

Run `dyro studio` and visit http://127.0.0.1:3456/. Choose a sample, edit either pane, then run or preview supported web programs. The browser UI loads Monaco from a CDN. Stop the server with Ctrl+C when finished. Keep it on loopback and run only code you trust.

## VS Code

Use **Extensions → Install from VSIX** for the Windows package or run `code --install-extension release/dyro-0.9.1-win32-x64.vsix`. In this checkout the launcher **Open Dyro in VS Code.cmd** creates or reuses a separate local profile under target. That profile does not inherit your regular extensions.

Open a trusted workspace and a saved source file. The extension launches its bundled compiler with lsp. For another compiler, put an absolute path in user settings, for example:

```json
{ "dyro.binaryPath": "C:/tools/dyro.exe" }
```

Reload the window after changing paths. Click the split icon or press Ctrl+Alt+V for a read-only preview. Fixing an error automatically resumes the preview. Click the Dyro status bar item to format, check, run, build or test a saved source. Ctrl+Alt+R runs it. Ctrl+Alt+D toggles to a matching sibling or an unsaved projection. Use **Format Document**, **Dyro: Run** and **Dyro: Build**. Try the main, forref, matchopt and dytest snippets. On macOS use Cmd instead of Ctrl for Dyro shortcuts. [Extension details](../editors/vscode/README.md).

## Protocols

The LSP server uses Content-Length framing over stdio. It handles document synchronization, diagnostics, formatting, hover and the custom dyro/projectView request. The MCP server uses newline-delimited JSON-RPC over stdio. Give the host the full compiler path with a single mcp argument. See [setup](../MCP_SETUP.md).

Read `dyro://spec` before generating code. Pass a code string and a view of dyh or dya to each tool. The JSON result is encoded in the text of the first content item.

| Tool | Key fields |
| --- | --- |
| dyro_check | ok, diagnostics |
| dyro_project | opposite_view, projected_code |
| dyro_format | formatted_code |
| dyro_ir | ir |
| dyro_run | stdout, stderr, compile_ms, run_ms |

Example tools/call after initialization:

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"dyro_check","arguments":{"view":"dya","code":"fn main() -> void !pure {}"}}}
```

Check ok before reading any success fields. To verify losslessness, collect the original IR, project twice using each returned view, and compare all three IR dumps. Format again to check idempotence. Run only trusted native source. The execution timeout is five seconds and does not sandbox file access.

## Check the same program in an editor and an agent

Use **Dyro: Verify Both Views** in a trusted VS Code folder. The command saves the current source and runs the CLI with --roundtrip. When the current file is the package entry, it checks the project's declared target.

For a single in-memory source, send these arguments to dyro_check on the new MCP server.

~~~json
{"view":"dyh","code":"fn main():\n    print(1)\n","target":"native","roundtrip":true}
~~~

Omit target to perform a portable source check. For local multi-file imports use the CLI from the project root. Restart the MCP host after switching compiler paths to refresh its tool schemas.
