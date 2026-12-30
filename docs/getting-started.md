# Installation and first project

## Windows release

Extract the distribution to a writable folder. The files are unsigned local builds. The CLI is `dyro.exe`. The desktop editor embeds a separate copy of the same compiler. Its Windows Forms interface needs .NET Framework 4.8 on x64 Windows. The VSIX also includes a compiler. These three copies can be updated independently.

For native execution install stable Rust with rustup and a matching linker. On Windows with the MSVC toolchain, install Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. Open a fresh terminal and check `rustc -V` and `cargo -V`.

```powershell
.\dyro.exe --help
.\dyro.exe new welcome --template cli --view dyh
.\dyro.exe check welcome/src/main.dyh
.\dyro.exe run welcome/src/main.dyh -- Ada
```

The CLI template reads its first argument and should print `Ada`. If running from the repository root after packaging, use `.\release\dyro.exe` instead.

## Source builds

Run `cargo build --release` at the root. Cargo places the compiler in `target/release`. Use an absolute path in editor and agent settings. A plain `dyro` command in this manual assumes the directory is on PATH. The compiler crate has no third-party Rust dependencies. Generated projects can fetch crates.

## Your first edit

Replace the generated main file with the following program.

```dyh
fn main():
    values = [3, 5, 8]
    total = 0
    for n in values:
        total += n
    print(total)
```

Run `dyro run welcome/src/main.dyh` for `16`. Convert to a temporary output with `dyro convert welcome/src/main.dyh -o welcome-preview.dya`. Find the mutable accumulator, borrowed loop variable and I/O effect in that output. Change the accumulator declaration from `mut` to `let` in the preview and check it to see E0103.

## Which editor?

Choose desktop Studio for a single file, VS Code for working in a folder or browser Studio for web previews. Follow [tool setup](tooling.md). For other templates and native dependencies continue to [projects](cli.md).
