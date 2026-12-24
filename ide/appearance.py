"""Palette-based styling shared by navigation and dialogs."""

from editor import blend, readable
from PySide6.QtWidgets import QApplication, QTabWidget


def dress(window):
    palette = QApplication.palette()
    window.setPalette(palette)
    for panel in window.findChildren(QTabWidget):
        panel.setPalette(palette)
    base, ink = palette.base().color(), palette.text().color()
    canvas = palette.window().color()
    accent = palette.highlight().color()
    line = blend(base, ink, 0.18).name()
    edge = blend(canvas, ink, 0.13).name()
    inactive = blend(canvas, ink, 0.09).name()
    active = blend(base, accent, 0.22 if base.lightness() < 128 else 0.14).name()
    stripe = readable(palette, accent, (base, canvas), 3).name()
    style = f"""
        QToolBar {{ border: none; spacing: 4px; }}
        QMenuBar {{ background: transparent; padding: 2px 0; }}
        QMenuBar::item {{ padding: 6px; border-radius: 5px; }}
        QMenuBar::item:selected, QToolBar QToolButton:hover {{ background: {inactive}; }}
        QToolBar QToolButton {{ border-radius: 6px; border: 1px solid transparent; padding: 0 6px; }}
        QToolButton#closeTab {{ border: none; border-radius: 4px; background: transparent; }}
        QToolButton#closeTab:hover {{ background: {edge}; }}
        QToolBar QToolButton:pressed {{ background: {edge}; }}
        QToolBar QToolButton:focus, QPushButton:focus {{ border: 1px solid {stripe}; }}
        QTabWidget::pane {{ border: 1px solid {line}; border-radius: 8px; background: palette(base); padding: 5px; }}
        QTabBar::tab {{ color: palette(window-text); background: {inactive}; border: 1px solid {edge};
            border-radius: 6px; margin: 0 3px 6px 0; padding: 6px 9px; min-height: 22px; }}
        QTabBar::tab:!selected:hover {{ background: {edge}; border-color: {stripe}; }}
        QTabBar::tab:selected {{ background: {active}; color: palette(text); border: 1px solid {stripe}; }}
        QTabWidget#inspector > QTabBar::tab {{ padding: 6px 6px; }}
        QTabBar#results::tab {{ padding: 6px; }}
        QTabBar#routines::tab {{ padding: 5px 8px; margin: 0 3px 7px 3px; min-height: 20px; }}
        QTabBar::tab:disabled {{ color: palette(window-text); }}
        QSplitter::handle {{ background: transparent; }}
        QSplitter::handle:hover {{ background: {stripe}; border-radius: 3px; }}
        QLineEdit, QComboBox, QSpinBox {{ background: palette(base); color: palette(text);
            border: 1px solid {line}; border-radius: 6px; min-height: 27px; padding: 1px 7px; }}
        QLineEdit:focus, QComboBox:focus, QSpinBox:focus {{ border-color: {stripe}; }}
        QComboBox QLineEdit, QSpinBox QLineEdit {{ border: none; padding: 0; min-height: 0; }}
        QPushButton {{ padding: 5px 10px; min-height: 18px; border-radius: 6px;
            border: 1px solid {line}; background: palette(button); color: palette(button-text); }}
        QPushButton:hover {{ background: {inactive}; border-color: {stripe}; }}
        QPushButton:checked, QPushButton:pressed {{ background: {active}; color: palette(text); }}
        #primary:enabled {{ background: palette(highlight); color: palette(highlighted-text);
            border: 1px solid transparent; padding-left: 12px; padding-right: 12px; font-weight: 600; }}
        #primary:hover, #primary:focus {{ border-color: palette(highlighted-text); }}
        QTreeWidget, QListWidget {{ border: none; outline: 0; }}
        QTreeWidget::item, QListWidget::item {{ padding: 5px 3px; border-radius: 4px; }}
        QTreeWidget::item {{ border-radius: 0; }}
        QTreeWidget::item:selected, QListWidget::item:selected {{ background: palette(highlight); color: palette(highlighted-text); }}
        QTreeWidget::item:hover:!selected, QListWidget::item:hover:!selected {{ background: {active}; }}
        QHeaderView::section {{ background: {inactive}; color: palette(window-text);
            padding: 6px 4px; border: none; border-bottom: 1px solid {line}; }}
        QDialog QPlainTextEdit, QDialog QTableWidget {{ border-radius: 7px; border: 1px solid {line}; }}
        QStatusBar::item {{ border: none; }}
    """
    if window.styleSheet() != style:
        window.setStyleSheet(style)
