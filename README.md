<p align="center"><img src="windows/Assets/PszKod.png" width="72" alt=""></p>
<h1 align="center">PseudoNext</h1>
<p align="center">Write, run and debug Hungarian and English pseudocode.</p>
<p align="center"><a href="docs/build.md">Build</a> · <a href="docs/installers.md">Installers</a> · <a href="docs/compatibility.md">Compatibility</a> · <a href="docs/hu.md">Magyar</a> · <a href="LICENSE">AGPL-3.0-only</a></p>

PseudoNext opens Windows-1250 pseudocode projects with fixed-width declaration tables. A shared Rust interpreter powers the command line, the WinUI 3 editor on Windows and the Qt 6 editor on Linux.

## Run a program

With stable Rust installed, run the included example from the repository root.

```sh
cargo run --locked --release -p pszkod -- examples/debug_en.txt
```

The example prints `Total 16`. Set a breakpoint on the call to `BONUS` in the IDE and step into the procedure to see how its reference parameter changes the caller's score.

## Open the IDE

| Platform | Build | Start |
| --- | --- | --- |
| Windows x64 | Run `.\windows\build.ps1` in PowerShell | Double-click `PseudoNext.bat` or drop project files onto it |
| Linux | Build the CLI and install the pinned Qt binding in a virtual environment | Run `./pseudonext examples/debug_en.txt` |

See [build and test instructions](docs/build.md) for prerequisites, WSLg and automated checks.

The editor shows one routine at a time. Use the structure pane for declarations and **View → Show full file** for the underlying document. **F1** opens searchable help with runnable examples. **F2** previews a rename. **F9** toggles a breakpoint.

## Command line

```sh
cargo build --release --locked
./target/release/pszkod --lang hu --check examples/debug_hu.txt
./target/release/pszkod examples/osszeg.txt 5
./target/release/pszkod --interactive examples/parameters_en.txt
```

Use `pszkod --lsp` for language tooling or `pszkod --dap` for debugging over standard I/O. See [the editor client](examples/editor_client.py) and [the debugger client](examples/debug_client.py) for protocol examples.

## Scope and license

This independent implementation targets teaching and general execution. Compatibility with every historical project is unverified. Read the [implementation history and boundaries](docs/compatibility.md) before contributing fixtures or changing language behavior.

Project code is licensed under the [GNU Affero General Public License, version 3 only](LICENSE). Dependencies retain their [own terms](THIRD_PARTY.md).
