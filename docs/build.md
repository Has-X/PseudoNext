# Build and test

Use the repository root as the working directory. Install stable Rust with Cargo and a linker for your target. The workspace uses the Rust 2024 edition. Use the checked-in dependency locks when building and testing.

## Windows x64

Install the .NET 10 SDK, the Windows SDK targeting 10.0.26100, the corresponding MSVC build tools and the Windows App Runtime required by the [WinUI project](../windows/PszKod.csproj). Use PowerShell on an interactive Windows desktop.

```powershell
.\windows\build.ps1
.\PseudoNext.bat examples\debug_hu.txt
```

Close the built app before rebuilding. The build script compiles the Rust engine, restores NuGet packages in locked mode and copies the CLI and examples into the release directory. The launcher expects this directory beside the sources.

Run `.\windows\test.ps1` after building. It launches the desktop app in each language and checks its self-test log. Use `-Capture` to collect screenshots locally under the build output.

## Linux

Use Python 3.11 or newer with venv support and a graphical environment with the system libraries required by Qt 6. The test scripts also require Xvfb and xauth.

```sh
cargo build --release --locked
python3 -m venv .venv-ide
.venv-ide/bin/python -m pip install -r ide/requirements.txt
./pseudonext examples/debug_hu.txt
sh ide/check
```

For WSLg, build from the checkout inside your default WSL distribution. Keep the Linux build output and virtual environment on the Linux filesystem.

```sh
prefix="$HOME/.local/share/pseudonext"
cargo build --release --locked --target-dir "$prefix/target"
python3 -m venv "$prefix/venv"
"$prefix/venv/bin/python" -m pip install -r ide/requirements.txt
```

From Windows, run `windows\start-qt.cmd`. To use another Linux installation directory, set `PSEUDONEXT_WSL_HOME` in the Linux environment.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
ruff check ide examples
ruff format --check ide examples
```

Seven compatibility tests require separately supplied projects. To run them, point `PSEUDONEXT_SAMPLES` at a local fixture directory and run `cargo test --locked --workspace -- --include-ignored`. See [the fixture helper](../cli/tests/support/mod.rs). Keep external projects outside the repository.
