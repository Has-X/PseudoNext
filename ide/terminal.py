"""Qt controls for the Rust CLI's UTF-8 JSON-lines terminal protocol."""

import json
import re

from icons import icon
from PySide6.QtCore import QEvent, QObject, QProcess, Qt, QTimer, Signal
from PySide6.QtGui import QAction, QColor, QIcon, QKeySequence, QTextCharFormat, QTextCursor
from PySide6.QtWidgets import (
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QMenu,
    QPlainTextEdit,
    QPushButton,
    QWidget,
)

SPECIAL = {
    Qt.Key_Space: "SPACE",
    Qt.Key_Escape: "ESC",
    Qt.Key_Return: "ENTER",
    Qt.Key_Enter: "ENTER",
    Qt.Key_Backspace: "BACKSPACE",
    Qt.Key_Tab: "TAB",
    Qt.Key_PageUp: "PGUP",
    Qt.Key_PageDown: "PGDN",
    Qt.Key_Home: "HOME",
    Qt.Key_End: "END",
    Qt.Key_Insert: "INSERT",
    Qt.Key_Delete: "DELETE",
    Qt.Key_Left: "LEFT",
    Qt.Key_Up: "UP",
    Qt.Key_Down: "DOWN",
    Qt.Key_Right: "RIGHT",
    **{Qt.Key_F1 + i: f"F{i + 1}" for i in range(12)},
}


class Reply(QLineEdit):
    """Claim function keys and Tab before shortcuts and focus traversal."""

    submitted = Signal(str)
    request = ""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.returnPressed.connect(self.enter)
        self.textEdited.connect(self.edited)

    def enter(self):
        if self.request == "line":
            self.submitted.emit(self.text())

    def edited(self, text):
        if self.request == "key" and text:
            self.submitted.emit(text[0])

    def event(self, event):
        if self.request == "key" and event.type() in (QEvent.ShortcutOverride, QEvent.KeyPress):
            key = event.key()
            if key == Qt.Key_F5 and event.modifiers() & Qt.ShiftModifier:
                return super().event(event)
            value = SPECIAL.get(key)
            if value is None and event.text() and event.text()[0].isprintable():
                value = event.text()[0]
            if value:
                event.accept()
                if event.type() == QEvent.KeyPress:
                    self.submitted.emit(value)
                return True
        return super().event(event)


DARK = "829fff 64bf91 87ceeb e68c85 c28ec4 c8a95b cacaca 9b9b9b 64bcff 69ed88 64eaea ff726e ff91ee ffe267".split()
LIGHT = "000080 006134 1d7194 840000 830080 796100 686868 494949 004bd7 00852c 007e89 cc1919 ac1396 936a00".split()


class Terminal(QObject):
    def __init__(self, window):
        super().__init__(window)
        self.window = w = window
        t = w.t
        self.display = QPlainTextEdit()
        self.display.setReadOnly(True)
        self.display.setFont(w.output.font())
        self.display.setLineWrapMode(QPlainTextEdit.NoWrap)
        self.display.setPlaceholderText(
            t("A program 40 × 80-as képernyője", "Program screen, 40 × 80")
        )
        w.tabs.addTab(self.display, "40 × 80")
        w.tabs.setTabToolTip(3, t("Képernyő", "Screen"))
        self.bar = QWidget()
        row = QHBoxLayout(self.bar)
        row.setContentsMargins(0, 0, 0, 0)
        self.label = QLabel()
        self.reply = Reply()
        self.label.setBuddy(self.reply)
        self.send = QPushButton(t("Küldés", "Send"))
        self.reply.submitted.connect(self.submit)
        self.send.clicked.connect(self.reply.enter)
        row.addWidget(self.label)
        row.addWidget(self.reply, 1)
        row.addWidget(self.send)
        w.tabs.parentWidget().layout().addWidget(self.bar)
        self.bar.hide()
        action = w.actions["terminal"] = QAction(
            QIcon.fromTheme("utilities-terminal", icon("code")),
            t("Futtatás élő bemenettel", "Run with live input"),
            w,
        )
        action.setObjectName("terminal")
        action.setShortcut(QKeySequence("Ctrl+Return"))
        action.setToolTip(t("Interaktív futtatás", "Interactive run") + " (Ctrl+Enter)")
        action.triggered.connect(lambda: self.start(True))
        w.actions["run"].enabledChanged.connect(action.setEnabled)
        for widget in w.findChildren(QMenu):
            if w.actions["run"] in widget.actions():
                widget.insertAction(w.actions["debug"], action)
        self.render = QTimer(self)
        self.render.setSingleShot(True)
        self.render.timeout.connect(self.flush)
        self.last_frame = None
        self._rendered_frame = None
        self._last_dark = None
        self._screen_shown = False
        self.frame = None
        self._chunks = []
        self.process = None
        w.debug.screen.connect(self._debug_screen)
        w.debug.input_requested.connect(self.flush)
        w.debug.phase.connect(self._debug_phase)

    def _debug_screen(self, frame):
        self.frame = frame
        if not self.render.isActive():
            self.render.start(16)

    def _debug_phase(self, state):
        if state in ("paused", "idle"):
            self.flush()
        if state == "idle":
            self._screen_shown = False

    @property
    def request(self):
        return self.reply.request

    def paint(self, frame, activate=True):
        self.last_frame = frame
        display = self.display
        dark = display.palette().base().color().lightness() < 128
        if (
            frame == self._rendered_frame
            and dark == self._last_dark
            and not (frame["text"] and display.document().isEmpty())
        ):
            if activate and not self._screen_shown:
                self._screen_shown = True
                self.window.reveal_tab(3)
            return
        self._rendered_frame = frame
        self._last_dark = dark
        text, ink = frame["text"], frame["colors"]
        palette = DARK if dark else LIGHT
        display.setPlainText(text)
        if len(ink) == 3200:
            cursor = display.textCursor()
            cursor.beginEditBlock()
            for row in range(40):
                for run in re.finditer(r"([1-9a-e])\1*", ink[row * 80 : row * 80 + 80]):
                    fmt = QTextCharFormat()
                    fmt.setForeground(QColor("#" + palette[int(run[1], 16) - 1]))
                    cursor.setPosition(row * 81 + run.start())
                    cursor.setPosition(row * 81 + run.end(), QTextCursor.KeepAnchor)
                    cursor.setCharFormat(fmt)
            cursor.endEditBlock()
            cursor.setPosition((frame.get("y", 1) - 1) * 81 + frame.get("x", 1) - 1)
            display.setTextCursor(cursor)
        if activate and not self._screen_shown:
            self._screen_shown = True
            self.window.reveal_tab(3)
        display.ensureCursorVisible()

    def start(self, live_only=True):
        w = self.window
        if w.state != "idle":
            return
        prepared = w.prepare(interactive=live_only)
        if not prepared:
            return
        path, args = prepared
        self.live_only = live_only
        self.drew = False
        self._screen_shown = False
        self._rendered_frame = None
        self._chunks.clear()
        self.frame = None
        self.display.clear()
        process = w.runner = self.process = QProcess(self)
        w.begin_run()
        process.readyReadStandardOutput.connect(self.read)
        process.finished.connect(self.finish)
        process.errorOccurred.connect(self.error)
        process.start(w.executable, ["--lang", w.lang, "--ide-terminal", "--", path, *args])

    def read(self):
        p = self.process
        if not p:
            return
        while p.canReadLine():
            try:
                event = json.loads(bytes(p.readLine()))
                kind = event["type"]
                if kind == "screen":
                    self.frame = event
                    self.drew = True
                elif kind == "write":
                    self._chunks.append(event["text"])
                elif kind in ("key", "line"):
                    self.flush()
                    self.prompt(kind)
                    self.drew = False
            except (ValueError, KeyError, TypeError) as error:
                self._chunks.append(str(error))
                p.kill()
                break
        # Coalesce bursts of PRINTXY calls without delaying an input prompt.
        if (self._chunks or self.frame is not None) and not self.render.isActive():
            self.render.start(16)

    def flush(self):
        self.render.stop()
        w = self.window
        if self._chunks:
            chunk = "".join(self._chunks)
            self._chunks.clear()
            if len(chunk) > 100000:
                chunk = chunk[-100000:]
            w.append_output(chunk)
            excess = w.output.document().characterCount() - 100001
            if excess > 0:
                cursor = w.output.textCursor()
                cursor.setPosition(0)
                cursor.setPosition(excess, QTextCursor.KeepAnchor)
                cursor.removeSelectedText()
        if self.frame:
            frame, self.frame = self.frame, None
            self.paint(frame)

    def prompt(self, kind):
        w = self.window
        w.ensure_running_ui()
        key = kind == "key"
        self.reply.request = kind
        self.label.setText(w.t("Billentyű", "Key") if key else w.t("Bemenet", "Input"))
        self.reply.setPlaceholderText(
            w.t("Nyomj le egy billentyűt", "Press a key")
            if key
            else w.t("Írj be egy sort, majd Enter", "Type a line and press Enter")
        )
        self.send.setVisible(not key)
        w.show_bottom(True)
        self.bar.show()
        w.reveal_tab(3 if self.drew else 0)
        self.reply.setFocus()

    def submit(self, value):
        if not self.request or not self.process:
            return
        self.reply.request = ""
        self.reply.clear()
        self.bar.hide()
        self.process.write((json.dumps(value) + "\n").encode())

    def error(self, error):
        if error == QProcess.FailedToStart:
            self.finish(-1)

    def finish(self, code, *_):
        p = self.process
        if not p:
            return
        w = self.window
        self.read()
        self.flush()
        self.reply.request = ""
        self.reply.clear()
        self.bar.hide()
        self.process = None
        if code or (self.live_only and not w.output.document().isEmpty()):
            w.tabs.setCurrentWidget(w.output)
        w.run_finished(p, code)


def install(window):
    return Terminal(window)
