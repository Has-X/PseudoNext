"""Small scalable action icons for systems without a desktop icon theme."""

from editor import readable
from PySide6.QtCore import Qt
from PySide6.QtGui import QColor, QIcon, QPainter, QPalette, QPixmap
from PySide6.QtSvg import QSvgRenderer
from PySide6.QtWidgets import QApplication

PATHS = {
    "add": "M5 12H19M12 5V19",
    "edit": "M4 20L5 15L17 3L21 7L9 19Z M14 6L18 10",
    "delete": "M4 6H20 M9 6V3H15V6 M6 6L7 21H17L18 6 M10 10V17 M14 10V17",
    "find": "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10 M15 15L21 21",
    "structure": "M3 3H10V9H3Z M13 13H21V20H13Z M6 9V17H13",
    "points": "M3 4H11V21L7 17L3 21Z M15 6H21 M15 12H21 M15 18H21",
    "check": "M4 12L9 17L20 6",
    "input": "M3 12H15 M10 7L15 12L10 17 M13 3H21V21H13",
    "screen": "M2 4H22V17H2Z M12 17V21 M7 21H17",
    "references": "M10 14L14 10 M8 10L5 13A4 4 0 0 0 11 19L14 16 M10 8L13 5A4 4 0 0 1 19 11L16 14",
    "problems": "M12 3L22 21H2Z M12 10V14 M12 17H12.1",
    "close": "M5 5L19 19 M19 5L5 19",
    "bottom": "M3 4H21V20H3Z M3 14H21",
    "help": "M3 12A9 9 0 1 1 21 12A9 9 0 1 1 3 12 M9 9C9 5 16 6 15 10C14 12 12 11 12 14 M12 17H12.1",
    "settings": "M4 6H8 M12 6H20 M4 12H13 M17 12H20 M4 18H6 M10 18H20 M8 4H12V8H8Z M13 10H17V14H13Z M6 16H10V20H6Z",
    "new": "M6 3H14L19 8V21H6Z M14 3V8H19 M9 14H16 M12.5 10.5V17.5",
    "open": "M3 19V5H10L12 7H20V10 M3 19L6 10H22L19 19Z",
    "save": "M4 3H17L21 7V21H4Z M8 3V10H16V3 M8 21V14H17V21",
    "run": "M6 3L21 12L6 21Z",
    "debug": "M7 10Q7 6 12 6Q17 6 17 10V16Q17 21 12 21Q7 21 7 16Z M9 6L7 3 M15 6L17 3 M7 11H17 M12 11V20 M7 10L3 7 M17 10L21 7 M7 14H2 M17 14H22 M7 17L3 20 M17 17L21 20",
    "continue": "M3 4V20 M8 4L21 12L8 20Z",
    "stop": "M5 5H19V19H5Z",
    "pause": "M6 4H9V20H6Z M15 4H18V20H15Z",
    "next": "M3 10C5 1 19 1 20 11 M15 9L20 12L22 6 M10 18H14V21H10Z",
    "stepIn": "M12 2V14 M7 9L12 14L17 9 M10 19H14V21H10Z",
    "stepOut": "M12 14V2 M7 7L12 2L17 7 M10 19H14V21H10Z",
    "break": "M5 12A7 7 0 1 1 19 12A7 7 0 1 1 5 12Z",
    "formatting": "M3 5H20 M9 10H21 M9 15H18 M3 20H20 M3 10L5 12.5L3 15",
    "code": "M7 7L2 12L7 17 M17 7L22 12L17 17 M14 4L10 20",
    "side": "M3 4H21V20H3Z M14 4V20",
}


def icon(name, foreground=None):
    palette = QApplication.palette()
    dark = palette.base().color().lightness() < 128
    green, red = ("#63d6a1", "#ff8086") if dark else ("#087448", "#c12d38")
    ink = palette.color(QPalette.WindowText).name()
    color = {"run": green, "continue": green, "stop": red, "break": red}.get(name, ink)
    color = readable(palette, QColor(color), (palette.color(QPalette.Window),), 3.0).name()
    color = foreground or color
    fill = color if name in ("run", "stop", "break", "pause", "continue") else "none"
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">'
        f'<path d="{PATHS[name]}" stroke="{color}" fill="{fill}" stroke-width="1.8" '
        'stroke-linecap="round" stroke-linejoin="round"/></svg>'
    )
    renderer = QSvgRenderer(svg.encode())
    result = QIcon()
    for size in (16, 20, 24, 32, 40, 48, 64):
        pix = QPixmap(size, size)
        pix.fill(Qt.transparent)
        painter = QPainter(pix)
        renderer.render(painter)
        painter.end()
        result.addPixmap(pix)
    return result
