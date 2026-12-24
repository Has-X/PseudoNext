<p align="center"><img src="windows/Assets/PszKod.png" width="104" alt=""></p>
<h1 align="center">PseudoNext</h1>
<p align="center">Write, run and debug pseudocode in Hungarian or English.</p>
<p align="center"><a href="https://github.com/Has-X/PseudoNext/releases"><b>Download</b></a> · <a href="docs/installers.md">Install</a> · <a href="docs/language.md">Language</a> · <a href="docs/build.md">Build</a> · <a href="docs/hu.md">Magyar</a></p>

![The same three-round scoring program in WinUI on Windows and Qt on Linux](docs/desktop-en-light.png#gh-light-mode-only)
![The same three-round scoring program in WinUI on Windows and Qt on Linux](docs/desktop-en-dark.png#gh-dark-mode-only)

[Light theme](docs/desktop-en-light.png) · [Dark theme](docs/desktop-en-dark.png)

## Start the desktop app

Choose a file under **Assets** on the [releases page](https://github.com/Has-X/PseudoNext/releases).

- **Windows x64** · Run the `.exe`. The installer lets you add a desktop shortcut, open `.txt` files from Explorer and use `pszkod` in new terminals. Your default text editor stays the same.
- **Linux x86-64** · Save the AppImage, allow execution and double-click it. Choose **View → Show in applications menu** to add a launcher.

See the [installation guide](docs/installers.md) for upgrades, removal and the Linux launch fallback.

## Your first breakpoint

Open [debug_en.txt](examples/debug_en.txt). Press **F9** on `BONUS(SCORE)` and start debugging. Step into the procedure and watch `N` change from 10 to 15. When you return, `SCORE` is already 15. The procedure updated it through a reference.

```text
SCORE <- 10
BONUS(SCORE)
SCORE <- SCORE + 1
Write: "Total", SCORE
```

Run it again and change `SCORE` to 11 before the call. Can you predict the output?

<details>
<summary>See the paused program and the answer</summary>

![The debugger shows N at 11 and DELTA at 5](docs/ide-en.png)

The original run prints `Total 16`. The edited run prints `Total 17`.

</details>

## Choose an example

| Program | What to try |
| --- | --- |
| [Scoreboard](examples/structures_en.txt) | Change a cell in a two-dimensional array and follow the lead after each round. |
| [Inventory](examples/stock_en.txt) | Inspect the item record and step through the cost function. |
| [Target practice](examples/parameters_en.txt) | Compare inputs 5 and 6 to see how set membership changes the score. |

Press **F1** for searchable help with runnable examples. The [language guide](docs/language.md) explains the declaration tables, control flow and file format.

## Run without the editor

The command line and both desktop editors use the same Rust interpreter. From a checkout with stable Rust installed, run

```sh
cargo run --locked --release -p pszkod -- examples/debug_en.txt
```

See [build and test](docs/build.md) for desktop builds, packaging and protocol clients. Read [compatibility and provenance](docs/compatibility.md) before contributing a test project.

## License

[GNU Affero General Public License, version 3 or later](NOTICE) · [Full text](LICENSE) · [Third-party components](THIRD_PARTY.md)
