# Dependencies

The source distribution contains dependency declarations and lockfiles. Building the applications downloads packages under their respective licenses.

| Component | Dependency records | Notices |
| --- | --- | --- |
| Rust engine and CLI | [Cargo.lock](Cargo.lock) | Run `cargo metadata --locked --format-version 1` for package versions, repositories and license expressions. The encoding library includes BSD-3-Clause terms. |
| Windows desktop | [NuGet lockfile](windows/packages.lock.json) | Review the license and notice files for the Windows App SDK, .NET runtime and components included in the chosen distribution. |
| Linux desktop | [Python requirements](ide/requirements.txt) | PySide6 Essentials, Shiboken and Qt have separate license options. Keep their license files with any redistributed components. |

Before shipping a binary, inventory the files in the actual package and include the corresponding third-party notices. The project license covers the project's own contributions.
