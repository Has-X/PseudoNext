<p align="center"><img src="windows/Assets/PszKod.png" width="116" alt=""></p>
<h1 align="center">PseudoNext</h1>
<p align="center">Write pseudocode in Hungarian or English. Step through it on Windows or Linux.</p>
<p align="center"><a href="https://github.com/Has-X/PseudoNext/releases/tag/v0.1.0-preview.1"><b>Download preview</b></a> · <a href="docs/hu.md">Magyar</a> · <a href="docs/build.md">Build</a> · <a href="docs/compatibility.md">Compatibility</a> · <a href="LICENSE">AGPL-3.0-only</a></p>

PseudoNext pairs a visual editor for declarations with a code editor for each routine. The Windows app uses WinUI 3 and the Linux app uses Qt 6. Both run the same Rust interpreter as the command line.

![Windows and Linux running the same scoring example in WinUI 3 and Qt 6](docs/desktop.png)

<details>
<summary>Explore records, functions and the debugger</summary>

![Two teams compete over three rounds. The Qt editor shows a score matrix, nested loops and a change of leader.](docs/structures-en.png)

[Inventory](examples/stock_en.txt) uses a record array and a function to calculate line totals. The running total is passed by reference.

![The light editor showing ADDITEM and COST alongside the inventory output](docs/stock-en.png)

![Qt debugger paused in BONUS after changing N to 11, with DELTA set to 5](docs/ide-en.png)

</details>

## Desktop preview

[**Windows x64**](https://github.com/Has-X/PseudoNext/releases/download/v0.1.0-preview.1/PseudoNext-0.1.0-windows-x64.exe) · Open the installer and follow the prompts.

[**Linux x86-64**](https://github.com/Has-X/PseudoNext/releases/download/v0.1.0-preview.1/PseudoNext-x86_64.AppImage) · Allow execution in file properties, then double-click the AppImage.

See the [installation guide](docs/installers.md) for prerequisites and removal, or [build from source](docs/build.md).

## Follow a value through a call

Open [debug_en.txt](examples/debug_en.txt). The main program starts with four lines.

```text
SCORE <- 10
BONUS(SCORE)
SCORE <- SCORE + 1
Write: "Total", SCORE
```

Press **F9** on `BONUS(SCORE)`, start debugging and step into the procedure. Its parameter `N` refers to `SCORE`. Adding five to `N` changes the caller’s score to 15. The last increment brings it to 16.

To reproduce the screenshot, change `SCORE` to 11 in the debugger before stepping into the call. The same program now prints `Total 17`.

## Explore the editor

- **Structure** edits declarations, arrays and records. **View → Show full file** reveals the Windows-1250 document and its fixed-width tables.
- **F2** previews a rename across references. Try it on a field in [structures_en.txt](examples/structures_en.txt).
- **F1** opens searchable help with runnable examples.

## Command line

With stable Rust installed, run the same example from the repository root.

```sh
cargo run --locked --release -p pszkod -- examples/debug_en.txt
```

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
