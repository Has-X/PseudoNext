# Build and test

Use the repository root as the working directory. Install stable Rust with Cargo and a linker for your target. The workspace uses the Rust 2024 edition. Use the checked-in dependency locks when building and testing.

## Interpreter and command line

```sh
cargo build --release --locked
cargo run --release --locked -p pszkod -- --check examples/debug_en.txt
cargo run --release --locked -p pszkod -- examples/osszeg.txt 5
```

The last command prints `15`. The executable is `target/release/pszkod` (`pszkod.exe` on Windows). The [Rust library](../core/src/lib.rs) implements language behavior. The [CLI](../cli/src/main.rs) also hosts the editor services over standard input and output. See the [LSP client](../examples/editor_client.py) for `--lsp` and the [debugger client](../examples/debug_client.py) for `--dap`.

## Windows x64

Install the .NET 10 SDK, the Windows SDK targeting 10.0.26100, the corresponding MSVC build tools and the Windows App Runtime required by the [WinUI project](../windows/PszKod.csproj). Use PowerShell on an interactive Windows desktop.

```powershell
.\windows\build.ps1
.\PseudoNext.bat examples\debug_hu.txt
```

Close the built app before rebuilding. The build script compiles the Rust engine, restores NuGet packages in locked mode and copies the CLI and examples into the release directory. The launcher expects this directory beside the sources.

Run `.\windows\test.ps1` after building. It launches the desktop app in each language and checks its self-test log. Use `-Capture` to collect screenshots locally under the build output.

### Windows installer

With Inno Setup 7 installed, run `.\packaging\windows.ps1`. Pass `-Compiler` with a full path to ISCC.exe for a portable toolchain. Output goes to `target/installers`.

The installer uses a separate [dependency lock](../windows/packages.compact.lock.json) for the .NET linker. The tested toolchain is .NET SDK 10.0.405 and Inno Setup 7.1.1. Review trim warnings after upgrades. The IDE assembly is preserved because the protocol clients serialize anonymous objects. Check a disposable installation with `.\windows\test.ps1 -InstallDir "path-to-installation"` on an interactive desktop.

## Linux

Use Python 3.11 or newer with venv support and a graphical environment with the system libraries required by Qt 6. The test scripts also require Xvfb and xauth.

```sh
cargo build --release --locked
python3 -m venv .venv-ide
.venv-ide/bin/python -m pip install -r ide/requirements.txt
./pseudonext examples/debug_hu.txt
sh ide/check
```

### AppImage

Build on x86-64 Linux. The build downloads and checks a pinned AppImage runtime. Install curl and squashfs-tools with Zstandard support. In the virtual environment above, run

```sh
. .venv-ide/bin/activate
python -m pip install PyInstaller==6.22.3
sh packaging/appimage.sh
./target/installers/PseudoNext-x86_64.AppImage --lang en examples/structures_en.txt
```

Run the program with **Ctrl+F5**. The blue team should win 8 to 6. The reference build uses Ubuntu 24.04 and Python 3.12. Test on the oldest distribution you intend to support.

### WSLg

For WSLg, build from the checkout inside your default WSL distribution. Keep the Linux build output and virtual environment on the Linux filesystem.

```sh
prefix="$HOME/.local/share/pseudonext"
cargo build --release --locked --target-dir "$prefix/target"
python3 -m venv "$prefix/venv"
"$prefix/venv/bin/python" -m pip install -r ide/requirements.txt
```

From Windows, run `windows\start-qt.cmd`. To use another Linux installation directory, set `PSEUDONEXT_WSL_HOME` in the Linux environment.

## Checks

Run the Python checks inside a virtual environment.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python -m pip install ruff==0.17.8
python -m ruff check ide examples
python -m ruff format --check ide examples
```

Seven compatibility tests require separately supplied projects. To run them, point `PSEUDONEXT_SAMPLES` at a local fixture directory and run `cargo test --locked --workspace -- --include-ignored`. See [the fixture helper](../cli/tests/support/mod.rs). Keep external projects outside the repository.
