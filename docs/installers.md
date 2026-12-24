# Desktop preview

These are local x64 demo builds. Install the package on the presentation machine before the demo. Keep a working copy of the examples outside the install directory.

## Windows

Run `PseudoNext-0.1.0-windows-x64.exe`. Select Hungarian or English. Setup installs for the current user, adds a Start menu entry and registers an uninstaller. The package includes .NET 10 and the WinUI runtime. Use Windows Settings → Apps to remove it.

To build from a checkout, use the [Windows build prerequisites](build.md) and Inno Setup 7.1.1.

```powershell
.\packaging\windows.ps1
```

Pass `-Compiler` with the full path to ISCC.exe for a portable toolchain. The script publishes under a unique target directory so a running development session can stay open. It includes the compiled XAML and resource index explicitly. To check a disposable installation on an interactive desktop, run `.\windows\test.ps1 -InstallDir "path-to-installation"` and check for PASS in both logs.

### Compact Windows build

The packaging script enables .NET trimming for the installer only. Use .NET SDK 10.0.405 for the checked-in linker version. The packaging restore uses `windows/packages.compact.lock.json` so regular development builds keep their original dependency graph. When upgrading the SDK, review the linker version and refresh the packaging lock separately.

The IDE assembly is preserved because the LSP and DAP transports serialize anonymous objects. Check IL2026 and IL2104 warnings after SDK changes. Exercise preferences, terminal input, completion, file dialogs and debugging on the installed build in both languages. Compare sizes on a fresh install. Uninstall the earlier preview before switching to the compact build so obsolete runtime files do not remain in the application folder.

## Linux AppImage

Download `PseudoNext-x86_64.AppImage`, enable execution in the file properties and double-click it. No administrator access or Python installation is needed. Remove the file to uninstall. Settings are stored separately.

Built on Ubuntu 24.04 x86-64. Use a graphical session with compatible glibc and Qt platform libraries. If FUSE is unavailable, run `./PseudoNext-x86_64.AppImage --appimage-extract-and-run`.

Build on Linux with Rust, curl, squashfs-tools and a Python 3.12 virtual environment containing `ide/requirements.txt` and `PyInstaller==6.22.3`. Run `sh packaging/appimage.sh`. The build verifies the pinned runtime and tests extraction before copying the file to `target/installers`.

## Earlier Linux archive

Use a graphical x86-64 Linux session with Python 3.11–3.14, venv, pip and the Qt platform libraries. The installer downloads PySide6 Essentials and Shiboken unless cached. It does not need root.

```sh
tar -xf PseudoNext-0.1.0-linux-x64.tar.xz
sh PseudoNext/install.sh
~/.local/bin/pseudonext
```

The installer sets up a desktop entry and a private environment under `~/.local/opt/pseudonext.*`. It prints the installation path. Upgrades leave the previous environment available for rollback. To remove an installation, verify the path printed by the installer and remove that directory. For the active version also remove `~/.local/bin/pseudonext` and `~/.local/share/applications/PseudoNext.desktop`.

To build on Linux with Rust and xz, run `sh packaging/linux.sh`. Both build scripts write to `target/installers`.

## Presentation check

1. Open a copy of `examples/debug_hu.txt`. Run and verify `Összesen 16`.
2. Break at `BONUS(SCORE)`, step into the routine, inspect the parameters and continue.
3. Switch the interface language and run `examples/debug_en.txt`. Expect `Total 16`.
4. Demonstrate completion and an interactive input prompt. Verify focus on the actual projector display.

Before external distribution, review third-party notices, sign the Windows installer and repeat installation, upgrade and removal tests on clean machines.
