"""Optional user menu entry for the current AppImage."""

import os
from pathlib import Path
from tempfile import NamedTemporaryFile

from PySide6.QtCore import QStandardPaths
from PySide6.QtWidgets import QMessageBox


def store(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        try:
            tmp.write(data)
            tmp.flush()
            os.replace(tmp.name, path)
        finally:
            Path(tmp.name).unlink(missing_ok=True)


def entry(image, icon):
    command = str(image)
    if "\n" in command or "\r" in command:
        raise ValueError(command)
    for char in ("\\", '"', "$", chr(96)):
        command = command.replace(char, "\\" + char)
    command = command.replace("\\", "\\\\").replace("%", "%%")
    return f"""[Desktop Entry]
Type=Application
Name=PseudoNext
Exec="{command}" %F
Icon={icon}
Categories=Development;Education;IDE;
Terminal=false
X-PseudoNext-AppImage=true
""".encode()


def add_action(menu, window, logo):
    base = Path(QStandardPaths.writableLocation(QStandardPaths.GenericDataLocation))
    link = base / "applications/io.github.Has_X.PseudoNext.desktop"
    icon = base / "pseudonext/appimage.png"
    image = Path(os.environ["APPIMAGE"]).resolve()
    action = menu.addAction(
        window.t("Megjelenítés az alkalmazásmenüben", "Show in applications menu")
    )
    action.setCheckable(True)
    action.setChecked(link.is_file())

    def update(enabled):
        try:
            if (
                link.exists()
                and b"X-PseudoNext-AppImage=true" not in link.read_bytes().splitlines()
            ):
                raise FileExistsError(str(link))
            if enabled:
                data = entry(image, icon)
                store(icon, logo.read_bytes())
                store(link, data)
            else:
                link.unlink(missing_ok=True)
                icon.unlink(missing_ok=True)
        except (OSError, ValueError) as error:
            action.setChecked(link.is_file())
            QMessageBox.warning(window, "PseudoNext", str(error))

    action.triggered.connect(update)
    return action
