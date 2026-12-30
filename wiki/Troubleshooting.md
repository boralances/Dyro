# Troubleshooting

| Symptom | What to check |
| --- | --- |
| dyro is unknown | Use an absolute executable path. In PowerShell, invoke a quoted path with the call operator & |
| Access denied replacing dyro.exe | An editor or MCP process may hold it open. Build with --target-dir target/stress and point the client at the new file |
| VS Code shows only syntax colors | Trust the workspace if appropriate, open a saved Dyro file and check the Dyro Language Server output |
| Changes appear in the wrong editor profile | The local launcher uses target/code-profile and target/code-extensions. Install the VSIX separately for your normal profile |
| Projection looks stale | Correct the first source error. Live previews can retain the last valid output |
| Desktop Run fails | Check rustc and the linker in the environment inherited by Studio. Use CLI builds for dependencies |
| Browser Studio is blank | Check access to the Monaco CDN, or use desktop Studio |
| WASM compilation fails | Verify the target, wasm-bindgen version and Cargo registry access |
| Ledger HTML opens without the app | Serve the folder over HTTP and inspect the browser console |
| A game times out via MCP | Use dyro run from a terminal for an interactive frame loop |

For a fully populated Cargo cache, temporarily set `$env:CARGO_NET_OFFLINE = "true"` in a fresh PowerShell session. Offline mode cannot download missing packages. Close that session afterward.
