"""Offline bilingual articles. Runnable snippets use the same Rust process as Run."""

import json
import shlex
import tempfile
import unicodedata
from pathlib import Path

from editor import Syntax
from icons import icon
from PySide6.QtCore import QEvent, QProcess, Qt, QTimer
from PySide6.QtWidgets import (
    QComboBox,
    QDialog,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QPlainTextEdit,
    QPushButton,
    QScrollArea,
    QSplitter,
    QVBoxLayout,
    QWidget,
)
from structure import Outline


def fold(text):
    return "".join(
        c for c in unicodedata.normalize("NFD", text.casefold()) if not unicodedata.combining(c)
    )


class Guide(QDialog):
    def __init__(self, window):
        super().__init__(
            window,
            Qt.Window
            | Qt.WindowTitleHint
            | Qt.WindowSystemMenuHint
            | Qt.WindowMinMaxButtonsHint
            | Qt.WindowCloseButtonHint,
        )
        self.host = window
        self.process = self.directory = self.topic = None
        self.timeout = QTimer(self)
        self.timeout.setSingleShot(True)
        self.timeout.timeout.connect(self.expired)
        self.finished.connect(self.cancel)
        self.catalog = json.loads(
            Path(__file__).with_name("help.json").read_text(encoding="utf-8-sig")
        )
        self.index = []
        for topic in self.catalog:
            fields = [topic["Id"] + " " + topic["Keywords"]]
            fields += [
                topic["Hu" + key] + " " + topic["En" + key] for key in ("Title", "Body", "Code")
            ]
            self.index.append(tuple(map(fold, fields)))

        area = window.screen().availableGeometry()
        self.setMinimumSize(min(600, area.width()), min(350, area.height()))
        self.resize(
            min(956, max(640, window.width() - 48), area.width()),
            min(552, max(400, window.height() - 48), area.height() - 48),
        )
        layout = QVBoxLayout(self)
        top = QHBoxLayout()
        self.query = QLineEdit()
        self.query.setClearButtonEnabled(True)
        self.locale = QComboBox()
        self.locale.addItems(["Magyar", "English"])
        self.locale.setCurrentIndex(int(window.lang == "en"))
        top.addWidget(self.query, 1)
        top.addWidget(self.locale)
        layout.setContentsMargins(18, 16, 18, 16)
        layout.setSpacing(14)
        layout.addLayout(top)
        split = QSplitter()
        layout.addWidget(split, 1)
        left = QWidget()
        nav = QVBoxLayout(left)
        nav.setContentsMargins(0, 0, 6, 0)
        self.category = QComboBox()
        self.listing = QListWidget()
        self.listing.setSpacing(1)
        self.listing.setWordWrap(True)
        self.listing.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        for field in (self.query, self.category, self.locale):
            field.setMinimumHeight(30)
        self.count = QLabel()
        for widget in (self.category, self.listing, self.count):
            nav.addWidget(widget)
        split.addWidget(left)
        article = QWidget()
        right = QVBoxLayout(article)
        right.setContentsMargins(12, 0, 6, 4)
        right.setSpacing(10)
        self.title, self.body = QLabel(), QLabel()
        font = self.title.font()
        font.setPointSizeF(max(14, font.pointSizeF() + 3))
        font.setBold(True)
        self.title.setFont(font)
        for label in (self.title, self.body):
            label.setWordWrap(True)
            label.setTextFormat(Qt.PlainText)
            label.setTextInteractionFlags(Qt.TextSelectableByMouse)
            right.addWidget(label)
        self.source = QPlainTextEdit()
        self.syntax = Syntax(self.source)
        self.result = QPlainTextEdit()
        for field in (self.source, self.result):
            field.setReadOnly(True)
            field.setLineWrapMode(QPlainTextEdit.NoWrap)
            field.setFont(window.editor.font())
        self.full = QPushButton()
        self.full.setCheckable(True)
        self.full.setAutoDefault(False)
        self.full.clicked.connect(self.preview)
        right.addWidget(self.full, 0, Qt.AlignLeft)
        right.addWidget(self.source)
        row = QHBoxLayout()
        self.input_label, self.args = QLabel(), QLineEdit()
        self.input_label.setBuddy(self.args)
        row.addWidget(self.input_label)
        row.addWidget(self.args, 1)
        right.addLayout(row)
        self.run, self.copy = QPushButton(), QPushButton()
        self.run.setObjectName("primary")
        actions = QHBoxLayout()
        for button in (self.run, self.copy):
            button.setAutoDefault(False)
            actions.addWidget(button)
        actions.addStretch()
        right.addLayout(actions)
        self.caption = QLabel()
        self.result.setFixedHeight(68)
        right.addWidget(self.caption)
        right.addWidget(self.result)
        right.addStretch()
        self.article = QScrollArea()
        self.article.setWidgetResizable(True)
        self.article.setFrameShape(self.article.Shape.NoFrame)
        self.article.setWidget(article)
        split.addWidget(self.article)
        split.setSizes([245, 675])
        split.setChildrenCollapsible(False)
        self.copy.clicked.connect(self.open_copy)
        self.run.clicked.connect(self.execute)
        self.args.returnPressed.connect(self.execute)
        self.locale.currentIndexChanged.connect(self.translate)
        self.category.currentIndexChanged.connect(self.filter)
        self.listing.currentRowChanged.connect(self.select)
        self.query.textChanged.connect(self.filter)
        self.query.returnPressed.connect(self.listing.setFocus)
        self.translate()
        selection = window.editor.textCursor().selectedText().strip()
        if selection and len(selection) <= 60 and "\u2029" not in selection:
            self.query.setText(selection)
            if not self.results:
                self.query.clear()
        self.query.selectAll()
        self.query.setFocus()

    def t(self, hu, en):
        return en if self.locale.currentIndex() else hu

    def changeEvent(self, event):
        super().changeEvent(event)
        if event.type() == QEvent.PaletteChange and hasattr(self, "syntax"):
            self.syntax.recolor(self.source.palette())
            self.run.setIcon(icon("run", self.palette().highlightedText().color().name()))

    def apply_theme(self):
        from appearance import dress

        dress(self)
        self.syntax.recolor(self.source.palette())
        self.run.setIcon(icon("run", self.palette().highlightedText().color().name()))

    def translate(self):
        self.lang = self.t("Hu", "En")
        self.setWindowTitle(self.t("Súgó és példák", "Help and examples") + " — PseudoNext")
        self.query.setPlaceholderText(
            self.t("Keresés magyarul vagy angolul", "Search in English or Hungarian")
        )
        self.locale.setAccessibleName(self.t("A súgó nyelve", "Help language"))
        self.category.setAccessibleName(self.t("Kategória", "Category"))
        keep = max(0, self.category.currentIndex())
        self.category.blockSignals(True)
        self.category.clear()
        self.category.addItems(
            self.t(
                ["Minden téma", "Nyelvi alapok", "Példák", "Az IDE használata"],
                ["All topics", "Language basics", "Examples", "Using the IDE"],
            )
        )
        self.category.setCurrentIndex(keep)
        self.category.blockSignals(False)
        self.run.setIcon(icon("run", self.palette().highlightedText().color().name()))
        self.input_label.setText(self.t("Bemenet", "Input"))
        self.run.setText(self.t("Futtatás", "Run"))
        self.copy.setText(self.t("Megnyitás új fülön", "Open in new tab"))
        self.filter()

    def filter(self):
        words = fold(self.query.text()).split()
        scores = []
        for i, fields in enumerate(self.index):
            item = self.catalog[i]
            group = (
                3
                if not item["Runnable"]
                else 2
                if item["Id"]
                in {"structures", "parameters", "stock", "files", "screen", "debug", "inspect"}
                else 1
            )
            if self.category.currentIndex() not in (0, group):
                continue
            score = 0
            for word in words:
                weight = next(
                    (value for value, text in zip((6, 8, 3, 1), fields) if word in text), 0
                )
                if not weight:
                    break
                score += 12 if word in fields[0].split() else weight
            else:
                scores.append((-score, i))
        self.results = [self.catalog[i] for _, i in sorted(scores)]
        self.count.setText(str(len(scores)) + self.t(" téma", " topics"))
        self.listing.blockSignals(True)
        self.listing.clear()
        self.listing.addItems([t[self.lang + "Title"] for t in self.results])
        idx = (
            self.results.index(self.topic)
            if self.sender() is self.locale and self.topic in self.results
            else 0
        )
        self.listing.setCurrentRow(idx)
        self.listing.blockSignals(False)
        self.select(self.listing.currentRow())

    def select(self, row):
        self.cancel()
        self.topic = item = self.results[row] if row >= 0 else None
        self.title.setText(
            item[self.lang + "Title"] if item else self.t("Nincs találat", "No matches")
        )
        self.body.setText(
            item[self.lang + "Body"]
            if item
            else self.t("Próbálj rövidebb keresést.", "Try a shorter query.")
        )
        runnable = bool(item and item["Runnable"])
        for widget in (
            self.source,
            self.input_label,
            self.args,
            self.run,
            self.caption,
            self.result,
        ):
            widget.setVisible(runnable)
        self.full.setVisible(runnable)
        self.full.setChecked(False)
        for widget in (self.input_label, self.args):
            widget.setVisible(bool(runnable and item["Input"]))
        self.copy.setVisible(runnable)
        self.article.verticalScrollBar().setValue(0)
        self.copy.setEnabled(runnable)
        self.run.setEnabled(runnable)
        self.args.setEnabled(runnable)
        if runnable:
            self.preview()
            self.args.setText(item["Input"])
            self.caption.setText(self.t("Várt kimenet", "Expected output"))
            self.result.setPlainText(item[self.lang + "Expected"])

    def preview(self):
        code = self.topic[self.lang + "Code"].replace("\r\n", "\n")
        self.full.setText(
            self.t("Deklarációk elrejtése", "Hide declarations")
            if self.full.isChecked()
            else self.t("Deklarációk megjelenítése", "Show declarations")
        )
        if not self.full.isChecked():
            outline = Outline(code)
            bodies = []
            for n, scope in enumerate(outline.scopes):
                start = scope.variables[-1].end if scope.variables else scope.sep + 1
                end = (
                    outline.scopes[n + 1].header
                    if n + 1 < len(outline.scopes)
                    else len(outline.lines)
                )
                bodies.append("\n".join(outline.lines[start:end]).strip("\n"))
            code = "\n\n".join(bodies) or code
        self.source.setPlainText(code)
        for field in (self.source, self.result):
            field.document().setDocumentMargin(9)
        height = self.source.fontMetrics().lineSpacing() * max(3, self.source.blockCount()) + 38
        self.source.setFixedHeight(min(300, max(92, height)))

    def open_copy(self):
        item = self.topic
        if not item or not item["Runnable"] or self.process:
            return
        if self.host.state != "idle" or self.host.asking_close:
            self.report(
                self.t("Előbb fejezd be a futtatást.", "Finish the active run first."), True
            )
            return
        self.host.replace(
            item[self.lang + "Code"],
            suggested=f"{item['Id']}_{self.lang.lower()}.txt",
            args=self.args.text(),
        )
        if self.host.isMinimized():
            self.host.showNormal()
        self.host.raise_()
        self.host.activateWindow()

    def cancel(self):
        self.timeout.stop()
        p, self.process = self.process, None
        if p:
            if p.state() != QProcess.NotRunning:
                p.kill()
                p.waitForFinished(1000)
            p.deleteLater()
        if self.directory:
            self.directory.cleanup()
            self.directory = None

    def execute(self):
        if not self.run.isEnabled() or self.process:
            return
        try:
            values = shlex.split(self.args.text())
            self.directory = tempfile.TemporaryDirectory(prefix="pszkod-help-")
            self.path = Path(self.directory.name) / "example.txt"
            self.path.write_bytes(self.topic[self.lang + "Code"].encode("cp1250"))
        except (ValueError, OSError) as exc:
            self.report(str(exc), True)
            return
        p = self.process = QProcess(self)
        self.caption.setText(self.t("Fut…", "Running…"))
        self.result.clear()
        for widget in (self.copy, self.run, self.args):
            widget.setEnabled(False)
        p.finished.connect(lambda code, status: self.complete(p, code))
        p.errorOccurred.connect(
            lambda error: self.complete(p, -1) if error == QProcess.FailedToStart else None
        )
        self.timeout.start(10000)
        p.start(self.host.executable, ["--lang", self.lang.lower(), "--", str(self.path), *values])
        p.closeWriteChannel()

    def expired(self):
        self.report(self.t("Időtúllépés", "Timed out"), True)

    def complete(self, p, code):
        if self.process is not p:
            return
        out = bytes(p.readAllStandardOutput()).decode(errors="replace")
        err = (
            bytes(p.readAllStandardError())
            .decode(errors="replace")
            .replace(str(self.path) + ":", "")
        )
        self.report(p.errorString() if code == -1 else (out + err).rstrip(), code != 0)

    def report(self, text, failed):
        self.cancel()
        self.caption.setText(self.t("Hiba", "Error") if failed else self.t("Kimenet", "Output"))
        self.result.setPlainText(text)
        for widget in (self.copy, self.run, self.args):
            widget.setEnabled(True)


def show_help(window):
    dialog = getattr(window, "guide", None)
    if dialog is None:
        window.guide = dialog = Guide(window)
        dialog.setAttribute(Qt.WA_DeleteOnClose)
        dialog.finished.connect(lambda: setattr(window, "guide", None))
    dialog.setWindowState(dialog.windowState() & ~Qt.WindowMinimized)
    dialog.show()
    dialog.raise_()
    dialog.activateWindow()
    dialog.query.setFocus()
