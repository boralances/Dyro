# Windows release checklist

Build from a trusted checkout on x64 Windows. Install Rust, a linker, the .NET Framework C# compiler, Node.js with npm, VS Code with the code CLI and Windows tar. Install the WASM prerequisites in [Targets](../docs/targets.md) for the full test suite.

```powershell
npm.cmd ci --prefix editors/vscode
cargo test --target-dir target/stress
.\scripts\build-studio.cmd
node scripts/package-vscode.cjs
```

The Studio script builds the release CLI, embeds it into a Windows Forms executable and runs a self-test. A nonzero exit status means the package should be investigated. The VSIX script compiles TypeScript, includes runtime packages from the lockfile and bundles the Windows compiler. It accepts a custom compiler path as its first argument.

Verify the binaries in release. Run the CLI on a known example, open Studio, format and save a copy, then launch **Open Dyro in VS Code.cmd**. If a local profile has an older build with the same version, reinstall the VSIX with --force into that profile. Close any running copies before replacing Windows executables.

Check redistribution rights for included dependencies and arrange signing before public release. This repository does not automatically publish artifacts.
