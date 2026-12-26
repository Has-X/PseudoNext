"""Document ownership and native Qt workspace preferences."""

from language import Language
from PySide6.QtCore import QObject, QSignalBlocker
from PySide6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QGridLayout,
    QGroupBox,
    QPlainTextEdit,
    QSpinBox,
)


def apply_theme(theme):
    from PySide6.QtGui import QColor, QPalette

    app = QApplication.instance()
    if not hasattr(app, "desktop_palette"):
        app.desktop_palette = app.palette()
    from editor import contrast, readable

    # Some Qt backends (notably plain XCB) ignore the OS color-scheme hint.
    dark = theme == 2
    palette = QPalette(app.desktop_palette)
    if theme and (palette.base().color().lightness() < 128) != dark:
        for roles, day, night in (
            ((QPalette.Window, QPalette.Button, QPalette.AlternateBase), "#f2f4f6", "#292d33"),
            ((QPalette.Base, QPalette.ToolTipBase), "#ffffff", "#1c2026"),
            (
                (QPalette.Text, QPalette.ButtonText, QPalette.WindowText, QPalette.ToolTipText),
                "#20252a",
                "#edf0f4",
            ),
            ((QPalette.Highlight, QPalette.Accent, QPalette.Link), "#165C9C", "#78BEFF"),
            ((QPalette.HighlightedText,), "#ffffff", "#112229"),
            ((QPalette.PlaceholderText, QPalette.Mid), "#606873", "#9da8b4"),
            ((QPalette.Light, QPalette.Midlight), "#fcfcfc", "#3b4149"),
            ((QPalette.Dark, QPalette.Shadow), "#adb7be", "#13161a"),
        ):
            for role in roles:
                palette.setColor(role, QColor(night if dark else day))
        for role in (QPalette.Text, QPalette.ButtonText, QPalette.WindowText):
            palette.setColor(QPalette.Disabled, role, QColor("#8995a0" if dark else "#6e767d"))
    # Native themes may use translucent placeholders. Only adjust pairs
    # below threshold and preserve the user's chosen background / accent.
    for group in (QPalette.Active, QPalette.Inactive):
        for role, fills in (
            (QPalette.Text, (QPalette.Base, QPalette.AlternateBase)),
            (QPalette.WindowText, (QPalette.Window,)),
            (QPalette.ButtonText, (QPalette.Button,)),
            (QPalette.PlaceholderText, (QPalette.Base,)),
            (QPalette.HighlightedText, (QPalette.Highlight,)),
        ):
            backgrounds = [palette.color(group, fill) for fill in fills]
            fg = palette.color(group, role)
            if fg.alpha() < 255 or any(contrast(fg, bg) < 4.5 for bg in backgrounds):
                palette.setColor(group, role, readable(palette, fg, backgrounds))
    if palette != app.palette():
        app.setPalette(palette)


class Workspace:
    def setup_workspace(self):
        self.documents.currentChanged.connect(self.switch)
        self.documents.tabCloseRequested.connect(self.close_tab)
        self.profile = max(0, min(2, self.settings.value("profile", 0, type=int)))
        self.apply_layout()

    def stash(self):
        if self.editor is not None:
            self.editor.saved_state = (
                self.path,
                self.suggested,
                self.newline,
                self.original,
                self.inputs.text(),
                (self.terminal.last_frame, self.tabs.currentIndex()),
                self.output.toPlainText(),
            )

    def add_tab(self, page, *, background=False):
        if not background:
            self.stash()
        page.viewport().installEventFilter(self)
        page.setFrameShape(page.Shape.NoFrame)
        page.lang = self.lang
        page.setAccessibleName(self.t("Forráskód", "Source code"))
        page.gutter.setToolTip(
            self.t("Jobb kattintással feltételt állíthatsz be.", "Right-click to set a condition.")
        )
        self.style_page(page)
        with QSignalBlocker(self.documents):
            slot = self.documents.addTab(page, page.saved_state[1] if background else "…")
            if not background:
                self.documents.setCurrentIndex(slot)
        from icons import icon
        from PySide6.QtCore import QSize
        from PySide6.QtWidgets import QHBoxLayout, QTabBar, QToolButton, QWidget

        holder = QWidget()
        holder.setFixedSize(28, 22)
        layout = QHBoxLayout(holder)
        layout.setContentsMargins(1, 0, 9, 6)
        close = QToolButton()
        layout.addWidget(close)
        close.setObjectName("closeTab")
        close.setIcon(icon("close"))
        close.setFixedSize(16, 16)
        close.setIconSize(QSize(14, 14))
        close.setToolTip(self.t("Fül bezárása", "Close tab"))
        close.setAccessibleName(close.toolTip())
        close.clicked.connect(lambda: self.close_tab(self.documents.indexOf(page)))
        self.documents.tabBar().setTabButton(
            self.documents.indexOf(page), QTabBar.RightSide, holder
        )
        bridge = page.bridge = Language(self.executable, self.lang, page, page, deferred=background)
        if not background:
            self.editor, self.language = page, bridge
        bridge.preview = lambda edits: self.review_rename(page, edits)
        bridge.declaration = lambda row: (
            page is self.editor and self.structure.select_declaration(row)
        )
        page.problems = []
        page.run_problems = getattr(page, "run_problems", [])

        def diagnostics(items):
            page.problems = items
            if self.editor is page:
                self.show_errors(items)

        page.connections = []

        def connect(signal, callback):
            def forward(*args):
                if self.editor is page:
                    callback(*args)

            page.connections.append(signal.connect(forward))

        connect(bridge.status, self.message)
        connect(bridge.references, self.show_refs)
        connect(page.breakpointsChanged, self.breakpoints)
        connect(page.cursorPositionChanged, self.position)
        connect(page.document().modificationChanged, lambda modified: self.title())
        connect(page.textChanged, self.refs.clear)
        connect(page.textChanged, self.clear_run_problems)
        connect(page.sectionChanged, self.sync_section)
        page.connections.append(bridge.diagnostics.connect(diagnostics))
        if background:
            bridge.open_document(str(page.saved_state[0]))
        elif hasattr(page, "saved_state"):
            self.restore_page(page)
            bridge.open_document(str(self.path or ""))

    def sync_section(self):
        names = [(self.t("Főprogram", "Main program"), 0)] if self.editor.regions else []
        names.extend(
            (name, index) for index, (start, end, name) in enumerate(self.editor.regions) if index
        )
        with QSignalBlocker(self.section):
            if names != getattr(self, "_sections", None):
                self._sections = names
                while self.section.count():
                    self.section.removeTab(0)
                for title, index in names:
                    self.section.addTab(title)
                    self.section.setTabToolTip(index, title)
            self.section.setVisible(len(names) > 1 and self.editor.section >= 0)
            self.section.setCurrentIndex(self.editor.section)
        self.actions["full"].setChecked(self.editor.section < 0)
        self.position()

    def restore_page(self, page):
        self.editor, self.language = page, page.bridge
        self.path, self.suggested, self.newline, self.original, args, screen, text = (
            page.saved_state
        )
        if hasattr(page, "pending_source"):
            page.setPlainText(page.pending_source)
            page.document().setModified(False)
            del page.pending_source
        self.language.activate()
        self.inputs.setText(args)
        frame, tab = screen
        self.terminal.last_frame = frame
        if frame:
            self.terminal.paint(frame, activate=False)
        else:
            self.terminal.display.clear()
        self.output.setPlainText(text)
        self.refs.clear()
        self.show_errors(page.problems)
        self.breakpoints(page.breakpoints())
        self.title()
        self.structure.refresh()
        self.sync_section()
        self.tabs.setCurrentIndex(tab if tab != 2 and self.tabs.isTabVisible(tab) else 0)
        page.setFocus()

    def switch(self, index):
        if index < 0 or self.editor is self.documents.widget(index):
            return
        if self.state != "idle":
            with QSignalBlocker(self.documents):
                self.documents.setCurrentWidget(self.editor)
            return
        self.stash()
        self.restore_page(self.documents.widget(index))

    def close_tab(self, index):
        if self.state != "idle" or index < 0:
            return
        self.documents.setCurrentIndex(index)
        if not self.confirm():
            return
        page = self.editor
        page.bridge.shutdown()
        self.documents.removeTab(index)
        page.deleteLater()
        if not self.documents.count():
            self.editor = None
            self.new()

    def pref(self, key):
        return f"layout/{self.profile}/{key}"

    def store_layout(self):
        for key, widget in (("vertical", self.vertical), ("split", self.split)):
            self.settings.setValue(self.pref(key), widget.saveState())
        # Temporary reveals during debugging or execution must not overwrite preferences.

    def style_page(self, page):
        font = page.font()
        font.setPointSize(self.settings.value(self.pref("size"), 11, type=int))
        page.setFont(font)
        wrap = self.settings.value(self.pref("wrap"), False, type=bool)
        page.setLineWrapMode(QPlainTextEdit.WidgetWidth if wrap else QPlainTextEdit.NoWrap)

    def apply_layout(self):
        theme = self.settings.value(self.pref("theme"), 0, type=int)
        apply_theme(theme)
        from appearance import dress

        dress(self)
        from icons import icon

        for key in (
            "new",
            "open",
            "save",
            "run",
            "debug",
            "stop",
            "pause",
            "next",
            "stepIn",
            "stepOut",
            "break",
            "formatting",
            "side",
            "bottom",
            "help",
            "settings",
        ):
            self.actions[key].setIcon(icon(key))
        from PySide6.QtGui import QIcon
        from PySide6.QtWidgets import QToolButton

        for button in self.documents.findChildren(QToolButton, "closeTab"):
            button.setIcon(icon("close"))
        self.navigation_icons(force=True)
        for action, glyph in {
            "rename": "edit",
            "find": "find",
            "references": "references",
            "check": "check",
            "problems": "problems",
            "closeTab": "close",
            "full": "code",
            "completion": "code",
            "signatureHelp": "help",
        }.items():
            self.actions[action].setIcon(icon(glyph))
        for button, glyph in (
            (self.structure.add, "add"),
            (self.structure.change, "edit"),
            (self.structure.remove, "delete"),
        ):
            button.setIcon(icon(glyph))
        self.actions["run"].setIcon(icon("run", self.palette().highlightedText().color().name()))
        self.actions["terminal"].setIcon(QIcon.fromTheme("utilities-terminal", icon("code")))
        self.split.setSizes([880, 320])
        self.vertical.setSizes([535, 190])
        for key, widget in (("vertical", self.vertical), ("split", self.split)):
            state = self.settings.value(self.pref(key))
            if state:
                widget.restoreState(state)
        self.hidden_tabs = self.settings.value(self.pref("hiddenTabs"), 0, type=int)
        if self.hidden_tabs & (1 << max(0, self.tabs.currentIndex())):
            self.tabs.setCurrentIndex(0)
        self.refresh_tabs()
        self.show_bottom(self.settings.value(self.pref("bottom"), True, type=bool))
        self.show_side(self.settings.value(self.pref("inspector"), True, type=bool))
        for i in range(self.documents.count()):
            self.style_page(self.documents.widget(i))
        if getattr(self, "guide", None):
            self.guide.apply_theme()

    def preferences(self):
        t = self.t
        dialog = QDialog(self)
        dialog.setWindowTitle(t("Beállítások", "Settings"))
        form = QFormLayout(dialog)

        def combo(label, names, index):
            field = QComboBox()
            field.addItems(names)
            field.setCurrentIndex(index)
            form.addRow(label, field)
            return field

        lang = combo(t("Nyelv", "Language"), ["Magyar", "English"], int(self.lang == "en"))
        profile = combo(
            t("Munkaterület", "Workspace"),
            [t("Alap", "Default"), t("Tanulás", "Study"), t("Bemutató", "Presentation")],
            self.profile,
        )
        theme = combo(
            t("Téma", "Theme"),
            [t("Rendszer", "System"), t("Világos", "Light"), t("Sötét", "Dark")],
            0,
        )
        size = QSpinBox()
        size.setRange(8, 32)
        form.addRow(t("Betűméret", "Font size"), size)
        wrap = QCheckBox(t("Sortörés", "Wrap lines"))
        form.addRow(wrap)
        group = QGroupBox(t("Látható panelek és fülek", "Visible panels and tabs"))
        grid = QGridLayout(group)
        choices = {}
        for n, (key, name) in enumerate(
            [
                ("inspector", t("Oldalsáv", "Sidebar")),
                ("bottom", t("Alsó panel", "Bottom panel")),
                (4, t("Bemenet", "Input")),
                (3, "40 × 80"),
                (1, t("Hibák", "Problems")),
                (2, t("Hivatkozások", "References")),
            ]
        ):
            box = QCheckBox(name)
            box.setObjectName(f"panel{key}")
            choices[key] = box
            grid.addWidget(box, n // 2, n % 2)
        form.addRow(group)

        def load(i):
            base = f"layout/{i}/"
            hidden = self.settings.value(base + "hiddenTabs", 0, type=int)
            for key, box in choices.items():
                box.setChecked(
                    not (hidden & (1 << key))
                    if isinstance(key, int)
                    else self.settings.value(base + key, True, type=bool)
                )
            theme.setCurrentIndex(self.settings.value(base + "theme", 0, type=int))
            size.setValue(self.settings.value(base + "size", 11, type=int))
            wrap.setChecked(self.settings.value(base + "wrap", False, type=bool))

        profile.currentIndexChanged.connect(load)
        load(self.profile)
        buttons = QDialogButtonBox(QDialogButtonBox.Ok | QDialogButtonBox.Cancel)
        buttons.button(QDialogButtonBox.Ok).setText(t("Alkalmaz", "Apply"))
        buttons.button(QDialogButtonBox.Cancel).setText(t("Mégse", "Cancel"))
        buttons.accepted.connect(dialog.accept)
        buttons.rejected.connect(dialog.reject)
        form.addRow(buttons)
        if not dialog.exec():
            return
        self.store_layout()
        self.profile = profile.currentIndex()
        self.settings.setValue("profile", self.profile)
        self.settings.setValue(self.pref("theme"), theme.currentIndex())
        self.settings.setValue(self.pref("size"), size.value())
        for key in ("inspector", "bottom"):
            self.settings.setValue(self.pref(key), choices[key].isChecked())
        hidden = sum(1 << key for key in range(1, 5) if not choices[key].isChecked())
        self.settings.setValue(self.pref("hiddenTabs"), hidden)
        self.settings.setValue(self.pref("wrap"), wrap.isChecked())
        self.apply_layout()
        self.change_language(["hu", "en"][lang.currentIndex()])

    def change_language(self, locale):
        if self.lang == locale or self.state != "idle":
            return
        self.stash()
        self.store_layout()
        self.settings.setValue("language", locale)
        other = type(self)(self.executable, locale, empty=True)
        other.restoreGeometry(self.saveGeometry())
        selected = self.documents.currentIndex()
        pages = [self.documents.widget(i) for i in range(self.documents.count())]
        with QSignalBlocker(self.documents):
            for page in pages:
                for connection in page.connections:
                    QObject.disconnect(connection)
                page.viewport().removeEventFilter(self)
                page.bridge.shutdown()
                page.bridge.deleteLater()
                self.documents.removeTab(0)
                other.add_tab(page, background=hasattr(page, "pending_source"))
        self.editor = None
        other.documents.setCurrentIndex(selected)
        QApplication.instance().workspace = other
        other.show()
        self.close()
        self.deleteLater()

    def help(self):
        from guide import show_help

        show_help(self)

    def review_rename(self, page, edits):
        from structure import apply_edits

        if page is not self.editor:
            return False
        self.structure.refresh()
        before = self.structure.outline.source
        try:
            before.encode("cp1250")
            after = apply_edits(before, edits)
        except (ValueError, IndexError):
            self.message(
                self.t("Ellenőrizd a kódolást és a forrást.", "Check source and encoding.")
            )
            return False
        return self.structure.review(page, before, after, preview_only=True)

    def check_source(self):
        self.editor.blank_project = False
        self.language.open_document(str(self.path or ""))
        self.reveal_tab(1)

    def find_text(self):
        text = self.editor.textCursor().selectedText()
        if text and "\u2029" not in text:
            self.search.setText(text)
        self.search.show()
        self.actions["hideSearch"].setEnabled(True)
        self.search.setFocus()
        self.search.selectAll()

    def hide_search(self):
        self.search.hide()
        self.actions["hideSearch"].setEnabled(False)
        self.editor.setFocus()

    def find_next(self, backwards=False):
        from PySide6.QtGui import QTextDocument

        text = self.search.text()
        if not text:
            return self.find_text()
        flags = QTextDocument.FindBackward if backwards else QTextDocument.FindFlags()
        doc = self.editor.document()
        cursor = doc.find(text, self.editor.textCursor(), flags)
        if cursor.isNull():
            cursor = doc.find(text, doc.characterCount() - 1 if backwards else 0, flags)
        if cursor.isNull():
            self.message(self.t("Nincs találat", "No matches"))
        else:
            self.editor.reveal(cursor)
            self.editor.centerCursor()

    def lines(self, mode):
        from PySide6.QtGui import QTextCursor

        if self.editor.isReadOnly():
            return
        c = self.editor.textCursor()
        doc = self.editor.document()
        start = doc.findBlock(c.selectionStart())
        last = doc.findBlock(max(c.selectionStart(), c.selectionEnd() - 1))
        c.setPosition(start.position())
        c.setPosition(last.position() + last.length() - 1, QTextCursor.KeepAnchor)
        if mode in ("comment", "uncomment") and start.previous().userState() == 1:
            return
        lines = c.selectedText().split("\u2029")
        for i, line in enumerate(lines):
            body = line.lstrip()
            if not body:
                continue
            if mode == "indent":
                lines[i] = "  " + line
            elif mode == "unindent":
                lines[i] = line[min(len(line) - len(body), 2) :]
            elif mode == "comment" and "/*" not in body and "*/" not in body:
                lines[i] = line[: -len(body)] + "/*" + body + "*/"
            elif mode == "uncomment" and body.startswith("/*") and body.endswith("*/"):
                lines[i] = line[: -len(body)] + body[2:-2]
            else:
                self.message(
                    self.t(
                        "Jelölj ki teljes, nem beágyazott sorokat.",
                        "Select complete, non-nested lines.",
                    )
                )
                return
        pos = c.selectionStart()
        c.beginEditBlock()
        c.insertText("\n".join(lines))
        c.endEditBlock()
        c.setPosition(pos, QTextCursor.KeepAnchor)
        self.editor.setTextCursor(c)
