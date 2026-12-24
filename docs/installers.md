# Install PseudoNext

Open [Releases](https://github.com/Has-X/PseudoNext/releases) and expand **Assets** on the release you want. Choose the Windows installer or Linux AppImage. The source archives are for [building the project](build.md).

## Windows

1. Download the Windows x64 `.exe` and open it.
2. Choose a language and follow the installer. It includes .NET and WinUI and installs for the current user.
3. Launch **PseudoNext** from Start.

Preview 3 adds three optional tasks. Select a desktop shortcut, a File Explorer command for `.txt` files, or the `pszkod` command for new terminals. The Explorer command leaves your default text editor unchanged. On Windows 11 it may appear under **Show more options**.

Run the installer again to change these choices. It remembers your installation folder and settings. Uninstalling keeps preferences unless you explicitly choose to remove them.

To remove it, open **Settings → Apps → Installed apps**. If switching from the original full preview to the compact build, uninstall the earlier preview first to clear obsolete runtime files.

## Linux

1. Save the x86-64 `.AppImage` somewhere permanent, such as `~/Applications`.
2. Open **Properties → Permissions** and allow execution. Double-click the file.

In Preview 3, select **View → Show in applications menu** to add a launcher for this AppImage. Clear the same checkbox before moving or deleting the file. To upgrade, replace it at the same path.

The AppImage includes Python, Qt and the interpreter. It was tested on Ubuntu 24.04 under WSL. Other desktops need compatible system libraries. If your file manager does not offer a run option, open a terminal in the download directory.

```sh
chmod +x PseudoNext-x86_64.AppImage
./PseudoNext-x86_64.AppImage
```

If the runtime reports a FUSE mount error, use `./PseudoNext-x86_64.AppImage --appimage-extract-and-run`. Replace the file to upgrade or delete it to uninstall. Settings are stored separately.

## Check the installation

Press **F1** and run a help example. To try the debugger, download a [sample project](../examples/) using the raw file download. Open the saved file in PseudoNext. Copying rendered text can change the spacing or encoding.

<details>
<summary>Earlier Linux tar.xz packages</summary>

Extract the archive and run `sh PseudoNext/install.sh`. This installer uses Python with venv and downloads PySide6 unless cached. It prints its installation directory under `~/.local/opt`. Start it with `~/.local/bin/pseudonext`.

</details>
