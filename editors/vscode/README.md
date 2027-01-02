# Dyro for Visual Studio Code

Edit a Dyro program on the left and follow the other representation on the right. The Windows x64 VSIX bundles a local compiler. Opening a trusted folder and a saved `.dyh` or `.dya` file starts `dyro lsp`. No AI account or API key is required.

## Verify a program

Choose **Dyro: Verify Both Views** to save the active source and check the typed program through both formatters. The compiler verifies imported modules without overwriting either view. When editing a project entry, this command also checks its build target. The bundled compiler supports this command. Older custom compilers may lack the --roundtrip flag.

## Web projects

Open a trusted project folder and its entry file. Build reads the nearest `dyro.toml` for the target and page metadata. Check validates the entry against that target. Run previews HTML and WASM entries as a standalone development page.

- Press **Ctrl+Alt+P** (**Cmd+Alt+P** on macOS) to build and open the current program in your browser. Re-run after edits. **Ctrl+Shift+D** toggles Dyro DevTools in the page.
- Choose **Dyro: Export HTML** for a standalone build without developer tools.
- Type `std::three::`, `std::audio::` or `std::web::` for compiler-provided calls. Tab through arguments. AI View inserts ownership modes. Add the module import in your source.

Local HTML builds need Cargo, the wasm32-unknown-unknown target and matching wasm-bindgen CLI. If a custom compiler lacks media_signatures, switch to the bundled compiler and reload the window.

## Try it in a minute

1. Open `examples/sum_even.dyh` in the Dyro repository.
2. Click the **split icon** in the editor title or press **Ctrl+Alt+V**. The other pane is a read-only preview. Changes in the source update it before you save.
3. Change the final 6 in the list to 8. The preview should reflect the new number. Undo the edit to keep the example unchanged.
4. Click **Run** or press **Ctrl+Alt+R**. The saved example prints 12 in the task terminal. Native execution requires Rust and a linker.

Click the **Dyro** status bar item for quick actions. From a preview, click **Return to Source** to resume editing.

| Action | Result |
| --- | --- |
| Ctrl+Alt+V | Open Live Dual View alongside the current source |
| Ctrl+Alt+D | Open a matching sibling or an unsaved editable copy. In a preview, return to the source |
| Ctrl+Alt+R | Save and run the current file |
| Format Document | Regenerate the current view from typed IR |
| Check | Save and check the current file with import resolution |
| Build | Save and compile the file |
| Test File | Run parameterless test_* functions in the selected file |
| Hover / Problems | Inspect declarations and compiler diagnostics |

On macOS use Cmd instead of Ctrl for Dyro shortcuts. Type `main`, `forref`, `matchopt` or `dytest` and choose the corresponding snippet from suggestions.

The preview pauses on invalid source and shows the first error. Correct the source to resume. Toggle creates an independent document when the sibling differs. Save the copy explicitly if you want to keep it. Only run trusted code.

## Configuration

Set `dyro.binaryPath` in user settings to an absolute compiler path and reload the window. When empty, the extension uses the Windows bundle or searches PATH for dyro. The LSP sees one open buffer at a time for projection. Use **Dyro: Check** for file-based import resolution.

## Development

Run `npm ci` and `npm test` here. From the repository root, run `node scripts/package-vscode.cjs release/dyro.exe` to package a Windows compiler with the extension. Run `node scripts/check-lsp.cjs release/dyro.exe` for a protocol smoke test.
