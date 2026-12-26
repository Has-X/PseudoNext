"""Native Qt Widgets front end. All program semantics live in the Rust processes."""

import argparse
import os
import re
import shlex
import sys
import tempfile
from pathlib import Path

import desktop_entry
import structure
import terminal
from debugger import DebugPanel
from editor import Editor
from icons import icon
from PySide6.QtCore import QEvent, QIODevice, QSaveFile, QSettings, QSize, Qt, QTimer
from PySide6.QtGui import QAction, QFontDatabase, QIcon, QKeySequence, QTextCursor
from PySide6.QtWidgets import (
    QApplication,
    QComboBox,
    QFileDialog,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QMenuBar,
    QMessageBox,
    QPlainTextEdit,
    QSplitter,
    QTabBar,
    QTabWidget,
    QToolBar,
    QToolButton,
    QVBoxLayout,
    QWidget,
)
from workspace import Workspace

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"


def mono():
    font = QFontDatabase.systemFont(QFontDatabase.FixedFont)
    font.setPointSize(11)
    return font


class Window(Workspace, QMainWindow):
    def __init__(self, executable, lang, path=None, empty=False):
        super().__init__()
        self.lang = lang
        self.executable = str(executable)
        self.path = None
        self.original = None
        self.snapshot = None
        self.runner = None
        self.state = "idle"
        self._ui_state = None
        self.asking_close = False
        self.actions = {}
        area = self.screen().availableGeometry()
        self.resize(min(1220, area.width()), min(810, max(400, area.height() - 48)))
        self.setWindowIcon(QIcon(str(ROOT / "windows/Assets/PszKod.png")))
        self.settings = QSettings("PszKod", "Next")
        self.setAcceptDrops(True)
        self.build_widgets()
        self.build_actions()
        self.terminal = terminal.install(self)
        self.structure = structure.install(self)
        self.structure.sourceChanged.connect(self.update_input)
        self.side.insertTab(0, self.structure, self.t("Szerkezet", "Structure"))
        self.side.setCurrentIndex(0)
        self.tabs.addTab(self.input_page, self.t("Bemenet", "Input"))
        self.needs_input = False
        self.tabs.currentChanged.connect(self.focus_input)
        self.setup_workspace()
        self.split.splitterMoved.connect(lambda *_: self.adapt_width())
        self.adapt_width()
        self._running_ui = QTimer(self)
        self._running_ui.setSingleShot(True)
        self._running_ui.timeout.connect(self.ensure_running_ui)
        self.debug.phase.connect(self.debug_phase)
        self.debug.input_requested.connect(self.debug_input)
        self.debug.output.connect(self.append_output)
        self.debug.location.connect(lambda line: self.editor.set_execution_line(line))
        self.debug.status.connect(self.message)
        self.phase("idle")
        self.suggested = "program.txt"
        if not empty:
            if path:
                self.open_files(path if isinstance(path, (list, tuple)) else [path])
            if not self.documents.count():
                self.new()

    def t(self, hu, en):
        return hu if self.lang == "hu" else en

    def message(self, text):
        self.statusBar().showMessage(str(text), 6500)

    def build_widgets(self):
        t = self.t
        self.documents = QTabWidget()
        self.documents.setDocumentMode(False)
        self.documents.setElideMode(Qt.ElideMiddle)
        self.section = QTabBar()
        self.section.setAccessibleName(t("Kódrész", "Code section"))
        self.section.setDocumentMode(True)
        self.section.setDrawBase(False)
        self.section.setExpanding(False)
        self.section.setUsesScrollButtons(True)
        self.section.currentChanged.connect(self.show_section)
        self.documents.setCornerWidget(self.section)
        self.section.setElideMode(Qt.ElideRight)

        self.editor = None
        self.output = QPlainTextEdit()
        self.output.setReadOnly(True)
        self.output.setFont(mono())
        self.output.setLineWrapMode(QPlainTextEdit.NoWrap)
        self.errors, self.refs = QListWidget(), QListWidget()
        for view in (self.errors, self.refs):
            view.itemActivated.connect(self.jump)
            view.itemClicked.connect(self.jump)
        self.tabs = QTabWidget()
        self.hidden_tabs = 0
        self.tabs.currentChanged.connect(self.refresh_tabs)
        self.tabs.setDocumentMode(False)
        self.tabs.addTab(self.output, t("Kimenet", "Output"))
        self.tabs.addTab(self.errors, t("Hibák", "Problems"))
        self.tabs.addTab(self.refs, t("Hivatkozások", "References"))
        self.inputs = QLineEdit()
        self.inputs.setClearButtonEnabled(True)
        self.inputs.setPlaceholderText(
            t("Szóközzel elválasztott értékek", "Space-separated values")
        )
        self.input_page = QWidget()
        form = QVBoxLayout(self.input_page)
        self.inputs.setAccessibleName(t("Kezdőértékek", "Initial input"))
        form.addWidget(self.inputs)
        form.addStretch()
        self.bottom = bottom = QWidget()
        layout = QVBoxLayout(bottom)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.addWidget(self.tabs)
        vertical = self.vertical = QSplitter(Qt.Vertical)
        vertical.addWidget(self.documents)
        vertical.addWidget(bottom)
        vertical.setSizes([535, 190])
        vertical.setChildrenCollapsible(False)
        left = QWidget()
        body = QVBoxLayout(left)
        body.setContentsMargins(0, 0, 4, 0)
        self.search = QLineEdit()
        self.search.setClearButtonEnabled(True)
        self.search.setPlaceholderText(t("Keresés a forrásban (F3)", "Find in source (F3)"))
        self.search.returnPressed.connect(self.find_next)
        self.search.hide()
        body.addWidget(self.search)
        body.addWidget(vertical)
        self.debug = DebugPanel(self.lang)
        self.side = QTabWidget()
        self.side.setDocumentMode(False)
        self.side.setMinimumWidth(290)
        self.side.tabBar().setExpanding(True)
        self.points = QListWidget()
        self.points.itemClicked.connect(self.jump)
        self.points.itemActivated.connect(self.jump)
        self.side.addTab(self.debug, t("Hibakereső", "Debugger"))
        self.point_page = QWidget()
        points_layout = QVBoxLayout(self.point_page)
        points_layout.setContentsMargins(8, 8, 8, 8)
        self.no_points = QLabel(
            t(
                "Nincs töréspont.\n\nF9 – töréspont beállítása a kijelölt sorban\nShift+F9 – feltétel szerkesztése",
                "No breakpoints.\n\nF9 – toggle a breakpoint on the current line\nShift+F9 – edit its condition",
            )
        )
        self.no_points.setWordWrap(True)
        self.no_points.setAlignment(Qt.AlignCenter)
        points_layout.addWidget(self.no_points)
        points_layout.addWidget(self.points)
        self.side.addTab(self.point_page, t("Töréspontok", "Breakpoints"))
        self.points.setAccessibleName(t("Töréspontok", "Breakpoints"))
        split = self.split = QSplitter(Qt.Horizontal)
        split.addWidget(left)
        split.addWidget(self.side)
        split.setSizes([880, 320])
        split.setStretchFactor(0, 1)
        split.setChildrenCollapsible(False)
        split.setHandleWidth(7)
        vertical.setHandleWidth(7)
        container = QWidget()
        outer = QVBoxLayout(container)
        outer.setContentsMargins(10, 7, 10, 3)
        outer.addWidget(split)
        self.setCentralWidget(container)
        self.documents.setObjectName("files")
        self.section.setObjectName("routines")
        self.side.setObjectName("inspector")
        self.tabs.setObjectName("console")
        self.tabs.tabBar().setObjectName("results")
        self.output.setPlaceholderText(
            t("Itt jelenik meg a program kimenete.", "Program output appears here.")
        )
        self.output.document().setDocumentMargin(12)
        for view in (self.output, self.refs, self.errors, self.points):
            view.setFrameShape(view.Shape.NoFrame)
        for field in self.findChildren(QLineEdit) + self.findChildren(QComboBox):
            field.setMinimumHeight(28)
        self.indicator = QLabel()
        self.pos = QLabel()
        self.statusBar().addWidget(self.indicator)
        for label in (self.pos, QLabel("Windows-1250"), QLabel(self.lang.upper())):
            label.setMargin(4)
            self.statusBar().addPermanentWidget(label)

    def build_actions(self):
        t = self.t
        header = QWidget()
        row = QHBoxLayout(header)
        row.setContentsMargins(12, 6, 12, 6)
        row.setSpacing(10)
        brand = QLabel()
        brand.setPixmap(self.windowIcon().pixmap(28, 28))
        brand.setAccessibleName("PseudoNext")
        row.addWidget(brand)
        bar = QMenuBar()
        bar.setNativeMenuBar(False)
        row.addWidget(bar, 0, Qt.AlignVCenter)
        self.setMenuWidget(header)
        file = bar.addMenu(t("&Fájl", "&File"))
        edit = bar.addMenu(t("S&zerkesztés", "&Edit"))
        search = bar.addMenu(t("&Keresés", "&Search"))
        view = self.view_menu = bar.addMenu(t("&Nézet", "&View"))

        run = bar.addMenu(t("&Program", "&Program"))

        def add(menu, key, label, shortcut, slot, glyph=None):
            action = QAction(label, self)
            action.setObjectName(key)
            if glyph:
                action.setIcon(icon(glyph))
            if shortcut:
                action.setShortcut(QKeySequence(shortcut))
                action.setToolTip(f"{label} ({shortcut})")
            action.triggered.connect(lambda checked=False: slot())
            self.actions[key] = action
            menu.addAction(action)

        add(file, "new", t("Új", "New"), "Ctrl+N", self.new, "new")
        add(file, "open", t("Megnyitás", "Open"), "Ctrl+O", self.choose, "open")
        add(file, "save", t("Mentés", "Save"), "Ctrl+S", self.save, "save")
        add(
            file,
            "saveAs",
            t("Mentés másként…", "Save as…"),
            "Ctrl+Shift+S",
            lambda: self.save(True),
        )
        file.addSeparator()
        add(file, "quit", t("Kilépés", "Quit"), "Ctrl+Q", self.close)
        for key, label, shortcut in [
            ("undo", t("Visszavonás", "Undo"), "Ctrl+Z"),
            ("redo", t("Újra", "Redo"), "Ctrl+Shift+Z"),
            ("cut", t("Kivágás", "Cut"), "Ctrl+X"),
            ("copy", t("Másolás", "Copy"), "Ctrl+C"),
            ("paste", t("Beillesztés", "Paste"), "Ctrl+V"),
            ("selectAll", t("Összes kijelölése", "Select all"), "Ctrl+A"),
        ]:
            add(edit, key, label, None, lambda k=key: self.edit_command(k))
            self.actions[key].setText(label + "\t" + shortcut)
        for key, label, shortcut in [
            ("completion", t("Kódkiegészítés", "Complete"), "Ctrl+Space"),
            ("signatureHelp", t("Paramétersúgó", "Parameter info"), "Ctrl+Shift+Space"),
            ("definition", t("Ugrás a definícióra", "Go to definition"), "F12"),
            ("references", t("Hivatkozások", "Find references"), "Shift+F12"),
            ("rename", t("Átnevezés…", "Rename…"), "F2"),
            ("formatting", t("Formázás", "Format"), "Ctrl+Shift+I"),
        ]:
            add(
                search if key in ("definition", "references") else edit,
                key,
                label,
                shortcut,
                lambda k=key: self.language.action(k),
                key if key == "formatting" else None,
            )
        add(search, "find", t("Keresés", "Find"), "Ctrl+F", self.find_text)
        add(search, "nextMatch", t("Következő találat", "Find next"), "F3", self.find_next)
        add(
            search,
            "prevMatch",
            t("Előző találat", "Find previous"),
            "Shift+F3",
            lambda: self.find_next(True),
        )
        add(search, "hideSearch", t("Kereső bezárása", "Close search"), "Escape", self.hide_search)
        self.actions["hideSearch"].setEnabled(False)
        for key, hu, en in (
            ("indent", "Behúzás", "Indent"),
            ("unindent", "Behúzás csökkentése", "Unindent"),
            ("comment", "Megjegyzésbe", "Comment lines"),
            ("uncomment", "Megjegyzés feloldása", "Uncomment lines"),
        ):
            add(edit, key, t(hu, en), None, lambda k=key: self.lines(k))
        add(run, "check", t("Ellenőrzés", "Check"), "Ctrl+F9", self.check_source)
        add(run, "run", t("Futtatás", "Run"), "Ctrl+F5", self.run, "run")
        add(run, "debug", t("Hibakeresés", "Debug"), "F5", self.debug_or_resume, "debug")
        add(run, "stop", t("Leállítás", "Stop"), "Shift+F5", self.stop, "stop")
        run.addSeparator()
        add(
            run,
            "break",
            t("Töréspont", "Toggle breakpoint"),
            "F9",
            lambda: self.editor.toggle_breakpoint(),
            "break",
        )
        add(
            run,
            "condition",
            t("Feltételes töréspont", "Conditional breakpoint"),
            "Shift+F9",
            lambda: self.editor.edit_condition(),
        )
        for key, label, shortcut in [
            ("pause", t("Szünet", "Pause"), "F6"),
            ("next", t("Átlépés", "Step over"), "F10"),
            ("stepIn", t("Belépés", "Step into"), "F11"),
            ("stepOut", t("Kilépés a hívásból", "Step out"), "Shift+F11"),
        ]:
            add(run, key, label, shortcut, lambda k=key: self.debug.command(k), key)
        add(
            view,
            "full",
            t("Teljes fájl", "Full file"),
            None,
            lambda: self.show_section(0 if self.editor.section < 0 else -1),
            "code",
        )
        self.actions["full"].setCheckable(True)
        add(
            view,
            "bottom",
            t("Alsó panel", "Bottom panel"),
            "Ctrl+J",
            lambda: self.show_bottom(self.bottom.isHidden()),
            "bottom",
        )
        add(
            view,
            "side",
            t("Oldalsáv", "Sidebar"),
            "Ctrl+B",
            lambda: self.show_side(self.side.isHidden()),
            "side",
        )
        add(view, "problems", t("Hibák", "Problems"), "Ctrl+Shift+M", lambda: self.reveal_tab(1))
        add(
            file,
            "closeTab",
            t("Fül bezárása", "Close tab"),
            "Ctrl+W",
            lambda: self.close_tab(self.documents.currentIndex()),
        )
        add(view, "settings", t("Beállítások…", "Settings…"), "Ctrl+,", self.preferences)
        if getattr(sys, "frozen", False) and os.environ.get("APPIMAGE"):
            desktop_entry.add_action(view, self, ROOT / "windows/Assets/PszKod.png")
        help_menu = bar.addMenu(t("&Súgó", "&Help"))
        add(help_menu, "help", t("Súgó", "Help"), "F1", self.help)
        toolbar = QToolBar("PseudoNext", self)
        toolbar.setObjectName("tools")
        toolbar.setMovable(False)
        toolbar.setIconSize(QSize(18, 18))
        toolbar.setMinimumHeight(36)
        self.brand = brand
        row.addWidget(toolbar, 1)
        for name in ("run", "debug"):
            toolbar.addAction(self.actions[name])
            toolbar.widgetForAction(self.actions[name]).setToolButtonStyle(
                Qt.ToolButtonTextBesideIcon
            )
        toolbar.widgetForAction(self.actions["run"]).setObjectName("primary")

        spacer = QWidget()
        from PySide6.QtWidgets import QSizePolicy

        spacer.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Preferred)
        self.spacer = toolbar.addWidget(spacer)
        self.toolbar = toolbar
        for key in ("bottom", "side", "help", "settings"):
            toolbar.addAction(self.actions[key])
            toolbar.widgetForAction(self.actions[key]).setToolButtonStyle(Qt.ToolButtonIconOnly)
        for button in toolbar.findChildren(QToolButton):
            if not button.defaultAction():
                continue
            button.setMinimumHeight(32)
            button.setMinimumWidth(36)
        # Document identity is tied to the editor widget even after drag reorder.
        self.documents.setMovable(True)
        self.documents.setUsesScrollButtons(True)

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if hasattr(self, "structure"):
            self.adapt_width()

    def show_side(self, visible):
        self.side.setVisible(visible)
        self.adapt_width()

    def adapt_width(self):
        max_section = max(140, min(self.documents.width() // 2, self.width() // 3))
        if self.section.maximumWidth() != max_section:
            self.section.setMaximumWidth(max_section)
        # Retain names for the sidebar. On narrow consoles only the two
        # secondary result tabs switch to icons with accessible names.
        self.navigation_icons()
        compact = self.width() < 910
        show_brand = self.width() >= 780
        if self.brand.isVisible() != show_brand:
            self.brand.setVisible(show_brand)
        if compact != getattr(self, "_compact_header", None):
            self._compact_header = compact
            self.toolbar.setStyleSheet(
                """
                QToolBar { spacing: 1px; }
                QToolBar QToolButton, QToolBar QToolButton#primary:enabled {
                    padding: 0 3px; min-width: 20px; }
            """
                if compact
                else ""
            )
            for button in self.toolbar.findChildren(QToolButton):
                if button.defaultAction():
                    button.setMinimumWidth(28 if compact else 36)
            style = Qt.ToolButtonIconOnly if compact else Qt.ToolButtonTextBesideIcon
            for key in ("run", "debug"):
                self.toolbar.widgetForAction(self.actions[key]).setToolButtonStyle(style)

    def navigation_icons(self, force=False):
        if not hasattr(self, "structure"):
            return
        wide = self.side.width() >= 380
        compact = self.tabs.width() < 560
        key = (wide, compact, self.errors.count())
        if not force and getattr(self, "_nav", None) == key:
            return
        self._nav = key
        for i, glyph in enumerate(("structure", "debug", "points")):
            self.side.setTabIcon(i, icon(glyph) if wide else QIcon())
        labels = [
            self.t("Kimenet", "Output"),
            self.t("Hibák", "Problems"),
            self.t("Hivatkozások", "References"),
            "40 × 80",
            self.t("Bemenet", "Input"),
        ]
        if self.errors.count():
            labels[1] += f" ({self.errors.count()})"
        for i, glyph in enumerate(("code", "problems", "references", "screen", "input")):
            self.tabs.setTabIcon(i, QIcon() if compact else icon(glyph))
            self.tabs.setTabText(
                i, self.t("Találatok", "Refs") if compact and i == 2 else labels[i]
            )
            self.tabs.setTabToolTip(i, labels[i] if i != 3 else self.t("Képernyő", "Screen"))
            self.tabs.tabBar().setAccessibleTabName(i, labels[i])

    def show_bottom(self, visible):
        self.bottom.setVisible(visible)

    def refresh_tabs(self, *_):
        for i in range(1, self.tabs.count()):
            visible = not (self.hidden_tabs & (1 << i)) or i == self.tabs.currentIndex()
            self.tabs.setTabVisible(i, visible and (i != 4 or self._ui_state == "idle"))

    def reveal_tab(self, index):
        self.tabs.setTabVisible(index, True)
        self.show_bottom(True)
        self.tabs.setCurrentIndex(index)

    def update_input(self, source):
        # The runtime can still request live input even if static detection misses it.
        code = re.sub(r"""(?s)/\*.*?\*/|"(?:[^"\n]|"")*"|'[^'\n]*'""", " ", source)
        needs_input = re.search(
            r"(?im)^\s*(?:(?:Be|Read)\s*:|(?:WAIT|VÁRAKOZÁS|VARAKOZAS)\b)"
            r"|\b(?:JELBE|BILLBE|READCHAR|READKEY)\s*\(",
            code,
        )
        self.needs_input = bool(needs_input)

    def focus_input(self, index):
        if index == 4 and self.state == "idle":
            self.inputs.setFocus()

    def edit_command(self, command):
        focus = QApplication.focusWidget()
        getattr(focus if isinstance(focus, (QPlainTextEdit, QLineEdit)) else self.editor, command)()

    def title(self):
        name = self.path.name if self.path else self.suggested
        marker = " *" if self.editor.document().isModified() else ""
        self.documents.setTabText(self.documents.currentIndex(), name + marker)
        self.documents.setTabToolTip(self.documents.currentIndex(), str(self.path or name))

        self.setWindowTitle(f"{name}{marker} — PseudoNext")

    def position(self):
        cursor = self.editor.textCursor()
        self.pos.setText(
            f"{self.t('Sor', 'Ln')} {self.editor.display_line(cursor.blockNumber() + 1)}   {self.t('Oszlop', 'Col')} {cursor.positionInBlock() + 1}"
        )

    def confirm(self, pending=None):
        if pending is None:
            pending = [self.documents.currentIndex()] if self.editor.document().isModified() else []
        if not pending:
            return True
        t = self.t
        many = len(pending) > 1
        self.stash()
        names = []
        for i in pending:
            path, label = self.documents.widget(i).saved_state[:2]
            names.append((path.name if path else label, str(path or label)))
        q = QMessageBox(
            QMessageBox.Question,
            "PseudoNext",
            t("Mented a módosításokat?", "Save your changes?"),
            parent=self,
        )
        q.setTextFormat(Qt.PlainText)
        q.setInformativeText(
            "\n".join(
                full if sum(n == label for n, _ in names) > 1 else label for label, full in names
            )
        )
        save = q.addButton(
            t("Mind mentése", "Save all") if many else t("Mentés", "Save"), QMessageBox.AcceptRole
        )
        discard = q.addButton(
            t("Mind elvetése", "Discard all") if many else t("Elvetés", "Discard"),
            QMessageBox.DestructiveRole,
        )
        q.addButton(t("Mégse", "Cancel"), QMessageBox.RejectRole)
        q.setDefaultButton(save)
        q.exec()
        if q.clickedButton() != save:
            return q.clickedButton() == discard
        for i in pending:
            self.documents.setCurrentIndex(i)
            if not self.save():
                return False
        return True

    def replace(self, text, path=None, suggested="program.txt", args=""):
        self.add_tab(Editor(self.lang))
        self.terminal.display.clear()
        self.path, self.suggested = path, suggested
        self.newline = "\r\n" if "\r\n" in text else "\n"
        self.original = text
        self.editor.reset_breakpoints()
        self.editor.setPlainText(text)
        self.editor.document().setModified(False)
        self.inputs.setText(args)
        self.terminal.last_frame = None
        self.output.clear()
        self.tabs.setCurrentIndex(0)
        self.show_errors([])
        self.language.open_document(str(path or ""))
        self.structure.refresh()
        self.breakpoints(set())
        self.title()
        self.position()
        self.editor.setFocus()

    def new(self):
        if self.state == "idle":
            header = self.t(
                "Funkció         Azonosító       Típus           Jelleg",
                "Description     Identifier      Type            Nature",
            )
            self.replace(header + "\r\n" + "_" * 56 + "\r\n\r\n")
            self.editor.blank_project = True
            self.position()
            self.show_errors([])

    def show_section(self, index):
        self.structure.refresh()
        self.editor.project(
            self.structure.outline, index if 0 <= index < len(self.editor.regions) else -1
        )
        self.editor.setFocus()

    def sample(self, key):
        if self.state != "idle":
            return
        path = EXAMPLES / f"{key}_{self.lang}.txt"
        if self.load(path, sample=True):
            self.editor.setFocus()

    def _file_event(self, event):
        if not event.mimeData().hasUrls():
            return False
        urls = event.mimeData().urls()
        if self.state != "idle" or self.asking_close or not any(u.isLocalFile() for u in urls):
            event.ignore()
            return True
        if not event.possibleActions() & Qt.CopyAction:
            event.ignore()
            return True
        event.setDropAction(Qt.CopyAction)
        event.accept()
        if event.type() == QEvent.Drop:
            self.open_files([Path(u.toLocalFile()) for u in urls if u.isLocalFile()])
        return True

    def eventFilter(self, watched, event):
        if event.type() in (QEvent.DragEnter, QEvent.DragMove, QEvent.Drop) and self._file_event(
            event
        ):
            return True
        return super().eventFilter(watched, event)

    def dragEnterEvent(self, event):
        if not self._file_event(event):
            event.ignore()

    def dropEvent(self, event):
        if not self._file_event(event):
            event.ignore()

    def choose(self):
        if self.state != "idle":
            return
        paths, _ = QFileDialog.getOpenFileNames(
            self,
            self.t("Megnyitás", "Open"),
            str(self.path or Path.cwd()),
            "PseudoNext (*.txt *.TXT)",
        )
        self.open_files(paths)

    def load(self, path, sample=False):
        return self.open_files([path], sample)

    def open_files(self, paths, sample=False):
        if self.state != "idle" or self.asking_close:
            return False
        opened = {}
        for i in range(self.documents.count()):
            page = self.documents.widget(i)
            opened[self.path if page is self.editor else page.saved_state[0]] = page
        seen, failures, batch = set(), [], []
        for raw in paths:
            try:
                path = Path(raw).resolve()
                if path in seen:
                    continue
                seen.add(path)
                if not sample and path in opened:
                    batch.append((path, None))
                    continue
                if path.suffix.lower() != ".txt" or not path.is_file():
                    raise ValueError(
                        self.t("Elérhető .txt fájl szükséges", "Expected an accessible .txt file")
                    )
                text = path.read_bytes().decode("cp1250")
                if "\0" in text:
                    raise ValueError(self.t("Bináris adat", "Binary data"))
                batch.append((path, text))
            except (OSError, ValueError, RuntimeError) as error:
                failures.append(f"{Path(raw).name} – {error}")
        for i, (path, text) in enumerate(batch):
            if text is None:
                if i == len(batch) - 1:
                    self.documents.setCurrentWidget(opened[path])
            elif i < len(batch) - 1:
                page = Editor(self.lang)
                # Preserve the snapshot even if the file changes before activation.
                page.pending_source = text
                page.document().setModified(False)
                page.saved_state = (
                    path,
                    path.name,
                    "\r\n" if "\r\n" in text else "\n",
                    text,
                    "",
                    (None, 0),
                    "",
                )
                self.add_tab(page, background=True)
            else:
                key = path.stem.rsplit("_", 1)[0] if sample else ""
                args = {"parameters": "5", "inspect": "3", "screen": "SPACE A F1"}.get(key, "")
                self.replace(text, None if sample else path, path.name, args)
        if failures:
            self.message(
                self.t("Kihagyva", "Skipped") + f" ({len(failures)}) – " + ", ".join(failures[:3])
            )
        return bool(batch)

    def encoded(self):
        text = self.editor.document().toRawText().replace("\u2029", "\n")
        if self.original is not None and text == self.original.replace("\r\n", "\n"):
            return self.original.encode("cp1250")
        return text.replace("\n", self.newline).encode("cp1250")

    def save(self, choose=False):
        path = self.path
        if not path or choose:
            value, _ = QFileDialog.getSaveFileName(
                self,
                self.t("Mentés másként", "Save as"),
                str(path or Path.cwd() / self.suggested),
                "PseudoNext (*.txt)",
            )
            if not value:
                return False
            path = Path(value).resolve()
        if any(
            self.documents.widget(i) is not self.editor
            and self.documents.widget(i).saved_state[0] == path
            for i in range(self.documents.count())
        ):
            self.message(
                self.t(
                    "A fájl már nyitva van egy másik fülön.", "This file is open in another tab."
                )
            )
            return False
        try:
            data = self.encoded()
            target = QSaveFile(str(path))
            if (
                not target.open(QIODevice.WriteOnly)
                or target.write(data) != len(data)
                or not target.commit()
            ):
                raise OSError(target.errorString())
        except (OSError, UnicodeError) as error:
            QMessageBox.warning(self, "PseudoNext", str(error))
            return False
        if self.path != path:
            self.path = path
            self.language.open_document(str(path))
        self.original = data.decode("cp1250")
        self.editor.document().setModified(False)
        self.title()
        self.message(self.t("Mentve", "Saved"))
        return True

    def jump(self, item):
        line, column = item.data(Qt.UserRole)
        if self.structure.select_declaration(line - 1):
            return
        self.editor.goto(line, column)
        self.editor.setFocus()

    def rows(self, widget, values):
        while widget.count() > len(values):
            widget.takeItem(widget.count() - 1)
        for i, (row, col, label) in enumerate(values):
            item = widget.item(i) or QListWidgetItem(widget)
            item.setText(f"{row}:{col}    {label}")
            if item.data(Qt.UserRole) != (row, col):
                item.setData(Qt.UserRole, (row, col))

    def show_errors(self, items):
        if (
            self.path is None
            and not self.editor.document().isModified()
            and getattr(self.editor, "blank_project", False)
        ):
            items = []
        if self.editor.run_problems:
            items = list(items)
            for problem in self.editor.run_problems:
                if not any(d["range"]["start"] == problem["range"]["start"] for d in items):
                    items.append(problem)
        self.editor.set_diagnostics(items)
        self.rows(
            self.errors,
            [
                (
                    d["range"]["start"]["line"] + 1,
                    d["range"]["start"]["character"] + 1,
                    d["message"],
                )
                for d in items
            ],
        )
        self.navigation_icons()

    def show_refs(self, items):
        rows = []
        for ref in items:
            p = ref["range"]["start"]
            label = self.editor.document().findBlockByNumber(p["line"]).text().strip()
            rows.append((p["line"] + 1, p["character"] + 1, label))
        self.rows(self.refs, rows)
        self.reveal_tab(2)

    def breakpoints(self, lines):
        conditions = self.editor.conditions()

        def label(i):
            line = self.editor.document().findBlockByNumber(i - 1).text().strip()
            return f"[{conditions[i]}]  {line}" if i in conditions else line

        self.no_points.setVisible(not lines)
        self.points.setVisible(bool(lines))
        self.rows(self.points, [(i, 1, label(i)) for i in sorted(lines)])
        self.side.setTabToolTip(
            2, self.t("Töréspontok", "Breakpoints") + (f" ({len(lines)})" if lines else "")
        )
        self.debug.update_breakpoints(lines, conditions)

    def append_output(self, text):
        cursor = self.output.textCursor()
        cursor.movePosition(QTextCursor.End)
        cursor.insertText(text)
        self.output.setTextCursor(cursor)

    def begin_run(self):
        self.state = "running"
        if self.editor is not None:
            self.editor.setReadOnly(True)
        self._running_ui.start(140)

    def ensure_running_ui(self):
        if self.state == "running" and self._ui_state != "running":
            self._running_ui.stop()
            self.phase("running")

    def debug_phase(self, state):
        # During single-stepping, avoid toggling the entire toolbar between
        # Continue and Debug while the next stack frame is already in transit.
        self._running_ui.stop()
        if state == "running" and self.state == "paused":
            self.state = "running"
            self._running_ui.start(120)
        elif state != self.state:
            self.phase(state)

    def debug_input(self):
        self.ensure_running_ui()
        self.show_side(True)
        self.side.setCurrentWidget(self.debug)

    def phase(self, state):
        self._running_ui.stop()
        self.state = state
        idle, paused = state == "idle", state == "paused"
        if self.editor is not None:
            self.editor.setReadOnly(not idle)
        if self._ui_state == state:
            if idle and self.editor is not None:
                self.editor.set_execution_line(0)
                if self.snapshot:
                    self.snapshot.cleanup()
                    self.snapshot = None
            return
        self._ui_state = state
        self.documents.tabBar().setEnabled(idle)

        self.actions["check"].setEnabled(idle)
        self.actions["bottom"].setEnabled(idle or self.runner is None)
        for button in (self.structure.change, self.structure.remove):
            button.setEnabled(idle)
        self.structure.add.setEnabled(idle and bool(self.structure.outline.scopes))
        self.inputs.setEnabled(idle)
        self.refresh_tabs()
        for key in ("stop", "pause", "next", "stepIn", "stepOut"):
            action = self.actions[key]
            visible = not idle and (key == "stop" or self.runner is None)
            if visible and action not in self.toolbar.actions():
                self.toolbar.insertAction(self.spacer, action)
                self.toolbar.widgetForAction(action).setMinimumSize(30, 32)
            elif not visible and action in self.toolbar.actions():
                self.toolbar.removeAction(action)
        for key in (
            "settings",
            "closeTab",
            "new",
            "open",
            "save",
            "saveAs",
            "run",
            "rename",
            "formatting",
            "completion",
        ):
            self.actions[key].setEnabled(idle)
        for key in ("next", "stepIn", "stepOut"):
            self.actions[key].setEnabled(paused)
        self.actions["stop"].setEnabled(not idle)
        self.actions["pause"].setEnabled(state == "running" and self.runner is None)
        debug = self.actions["debug"]
        debug.setEnabled(idle or paused)
        debug.setText(self.t("Folytatás", "Continue") if paused else self.t("Hibakeresés", "Debug"))
        debug.setIcon(icon("continue" if paused else "debug"))
        debug.setToolTip(debug.text() + " (F5)")
        self.indicator.setText(
            {
                "idle": self.t("Kész", "Ready"),
                "running": self.t("Fut", "Running"),
                "paused": self.t("Megállítva", "Paused"),
            }[state]
        )
        if idle and self.editor is not None:
            self.editor.set_execution_line(0)
            if self.snapshot:
                self.snapshot.cleanup()
                self.snapshot = None

    def prepare(self, interactive=False):
        self.structure.refresh()
        self.clear_run_problems()
        self.terminal.last_frame = None
        self.terminal.display.clear()
        self.reveal_tab(0)
        self.output.clear()
        try:
            args = [] if interactive or not self.needs_input else shlex.split(self.inputs.text())
            data = self.encoded()
            if self.snapshot:
                self.snapshot.cleanup()
                self.snapshot = None
            self.snapshot = tempfile.TemporaryDirectory(prefix="pszkod-")
            path = Path(self.snapshot.name) / (self.path.name if self.path else self.suggested)
            path.write_bytes(data)
            return str(path), args
        except (ValueError, OSError) as exc:
            self.append_output(self.t("Nem indítható el", "Cannot start") + f" — {exc}\n")
            self.phase("idle")
            return None

    def run(self):
        self.terminal.start(False)

    def clear_run_problems(self):
        if self.editor.run_problems:
            self.editor.run_problems = []
            self.show_errors(self.editor.problems)

    def run_finished(self, process, code):
        if process is not self.runner:
            return
        err = bytes(process.readAllStandardError()).decode(errors="replace")
        if code == -1:
            err = process.errorString()
        if err:
            # Preserve program output. Navigation uses the physical source location.
            for line, col, message in re.findall(r"^.*?:(\d+):(\d+): (.+)$", err, re.M):
                start = {"line": max(0, int(line) - 1), "character": max(0, int(col) - 1)}
                self.editor.run_problems.append(
                    {
                        "range": {
                            "start": start,
                            "end": dict(start, character=start["character"] + 1),
                        },
                        "message": message,
                    }
                )
            if self.editor.run_problems:
                self.show_errors(self.editor.problems)
                self.reveal_tab(1)
            else:
                cleaned = err
                if self.snapshot:
                    for prefix in (
                        "\\\\?\\" + self.snapshot.name + os.sep,
                        self.snapshot.name + os.sep,
                        self.snapshot.name + "/",
                    ):
                        cleaned = cleaned.replace(prefix, "")
                self.append_output(cleaned)
        self.runner = None
        process.deleteLater()
        self.phase("idle")
        self.message(self.t("Kilépési kód", "Exit code") + f" {code}")

    def debug_or_resume(self):
        if self.state == "paused":
            self.debug.command("continue")
        elif self.state == "idle":
            prepared = self.prepare()
            if prepared:
                path, args = prepared
                self.show_side(True)
                self.side.setCurrentWidget(self.debug)
                self.debug.start(
                    self.executable, path, args, self.editor.breakpoints(), self.editor.conditions()
                )

    def stop(self):
        if self.runner:
            self.runner.kill()
        else:
            self.debug.close_session()

    def closeEvent(self, event):
        if self.editor is None:
            if getattr(self, "guide", None):
                self.guide.close()
            event.accept()
            return
        if self.state != "idle" and any(
            self.documents.widget(i).document().isModified() for i in range(self.documents.count())
        ):
            self.stop()
            event.ignore()
            self.message(self.t("Leállítás után zárd be újra.", "Close again after stopping."))
            return
        if self.asking_close:
            event.ignore()
            return
        pending = [
            i
            for i in range(self.documents.count())
            if self.documents.widget(i).document().isModified()
        ]
        self.asking_close = True
        try:
            if pending and not self.confirm(pending):
                event.ignore()
                return
        finally:
            self.asking_close = False
        if getattr(self, "guide", None):
            self.guide.close()
        self.store_layout()
        if self.runner:
            runner = self.runner
            runner.kill()
            runner.waitForFinished(1000)
        self.debug.close_session()
        for i in range(self.documents.count()):
            self.documents.widget(i).bridge.shutdown()
        event.accept()


def main():
    parser = argparse.ArgumentParser(description="PseudoNext · Qt 6")
    parser.add_argument("--lang", choices=["hu", "en"])
    parser.add_argument("--engine", type=Path, default=ROOT / "target/release/pszkod")
    parser.add_argument("file", type=Path, nargs="*")
    args = parser.parse_args()
    if not args.engine.is_file():
        parser.error(f"{args.engine} — cargo build --locked --release")
    app = QApplication([sys.argv[0]])
    app.setApplicationName("PseudoNext")
    app.setApplicationVersion("0.1.0-preview.5")
    window = Window(
        args.engine.resolve(),
        args.lang or QSettings("PszKod", "Next").value("language", "hu"),
        args.file,
    )
    window.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
