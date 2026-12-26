"""Qt editor bridge for the project-local, full-document LSP server."""

import re
from collections import deque
from html import escape
from pathlib import Path

from PySide6.QtCore import QEvent, QObject, QStringListModel, Qt, QTimer, Signal
from PySide6.QtGui import QTextCursor
from PySide6.QtWidgets import QCompleter, QInputDialog, QPlainTextEdit, QToolTip
from transport import Protocol


class Language(QObject):
    status = Signal(str)
    diagnostics = Signal(list)
    references = Signal(list)

    def __init__(
        self, executable: str, lang: str, editor: QPlainTextEdit, parent=None, *, deferred=False
    ):
        super().__init__(parent or editor)
        self.editor = editor
        self.preview = lambda edits: True
        self.declaration = lambda row: False
        self.hu = lang == "hu"
        self.uri = ""
        self.version = 0
        self.ready = self.opened = self.closed = False
        self._sequence = 0
        self._sent = -1
        self._pending = None
        self._publishes = deque()
        self._popup_at = None
        self._timer = QTimer(self)
        self._timer.setSingleShot(True)
        self._timer.setInterval(170)
        self._timer.timeout.connect(self._debounced)

        self._model = QStringListModel(self)
        self.completer = QCompleter(self._model, self)
        self.completer.setWidget(editor)
        self.completer.setCompletionMode(QCompleter.CompletionMode.UnfilteredPopupCompletion)
        self.completer.activated[str].connect(self._insert)
        editor.installEventFilter(self)
        self._trigger = None
        editor.document().contentsChange.connect(self._input)
        editor.textChanged.connect(self._changed)
        editor.cursorPositionChanged.connect(self._dismiss)
        self.protocol = None
        self._restarts = 0
        self._launch = executable, lang
        if not deferred:
            self.activate()

    def activate(self):
        if self.closed or self.protocol is not None:
            return
        executable, lang = self._launch
        self.protocol = Protocol(executable, lang, "--lsp", self)
        self.protocol.event.connect(self._event)
        self.protocol.failed.connect(self._failed)
        self.protocol.request(
            "initialize",
            {
                "processId": None,
                "rootUri": None,
                "capabilities": {"workspace": {"workspaceEdit": {"documentChanges": True}}},
            },
            self._initialized,
        )

    def _tr(self, en, hu):
        return hu if self.hu else en

    def _failed(self, message):
        if not self.closed:
            self.ready = self.opened = False
            self._sent = -1
            self._publishes.clear()
            self.protocol = None
            if self._restarts < 2:
                self._restarts += 1
            else:
                self._restarts = 3
                self.status.emit(message)

    def _initialized(self, result, error):
        if self.closed:
            return
        if error:
            self._failed(error)
            return
        self._restarts = 0
        self.protocol.notify("initialized", {})
        self.ready = True
        self._sync()
        if self._pending:
            name, token = self._pending
            self._pending = None
            if token == self._token():
                self.action(name)

    def _dismiss(self):
        if self._popup_at is not None:
            self._popup_at = None
            self.completer.popup().hide()
        QToolTip.hideText()

    def eventFilter(self, watched, event):
        # QPlainTextEdit otherwise inserts a newline or indent when the popup
        # cannot grab the keyboard (notably with some platform plugins).
        if (
            watched is self.editor
            and self._popup_at is not None
            and event.type() == QEvent.Type.KeyPress
            and self.completer.popup().isVisible()
        ):
            if event.key() in (Qt.Key_Return, Qt.Key_Enter, Qt.Key_Tab):
                item = self.completer.popup().currentIndex()
                if item.isValid():
                    self._insert(item.data())
                    return True
            if event.key() == Qt.Key_Escape:
                self._dismiss()
                return True
        return False

    def _input(self, start, removed, added):
        self._trigger = None
        if self.closed or self.editor.isReadOnly() or not self.editor.hasFocus() or added != 1:
            return
        char = self.editor.document().characterAt(start)
        block = self.editor.document().findBlock(start)
        prefix = QTextCursor(block)
        prefix.setPosition(start + 1, QTextCursor.KeepAnchor)
        left = prefix.selectedText()
        if block.previous().userState() == 1:
            left = "/*" + left
        if re.search(
            r"""(?:/\*(?:(?!\*/).)*|"[^"]*|'[^']*)$""",
            re.sub(r"""(?:"[^"]*"|'[^']*'|/\*.*?\*/)""", " ", left),
        ):
            return
        if char == "." or re.search(r"\b[^\W\d_]\w+$", left):
            self._trigger = ("completion", start + 1)
        elif char in "(,)":
            self._trigger = ("signatureHelp", start + 1)

    def _changed(self):
        if self.closed:
            return
        self._dismiss()
        self.version += 1
        self._timer.start()

    def _debounced(self):
        trigger = self._trigger
        self._trigger = None
        self._sync()
        if (
            trigger
            and self.ready
            and self.opened
            and self.editor.hasFocus()
            and self.editor.textCursor().position() == trigger[1]
        ):
            self._action(trigger[0], automatic=True)

    def _close_document(self):
        self._timer.stop()
        self._dismiss()
        self._pending = None
        if self.opened and self.protocol is not None:
            self._publishes.append((self.uri, None))
            self.protocol.notify("textDocument/didClose", {"textDocument": {"uri": self.uri}})
        self.opened = False

    def open_document(self, path: str):
        if self.closed:
            return
        self._close_document()
        self.uri = Path(path).absolute().as_uri() if path else "untitled:pszkod.txt"
        self.version += 1
        self.diagnostics.emit([])
        self._sync()

    def _sync(self):
        self._timer.stop()
        if not self.closed and self.protocol is None and 0 < self._restarts <= 2:
            self.activate()
        if not self.ready or self.closed or not self.uri or self.version == self._sent:
            return
        doc = {"uri": self.uri, "version": self.version}
        self._sent = self.version
        # The bundled server sends one unversioned publish per open/change/close
        # in input order. Match replies even across a close and reopen of one URI.
        self._publishes.append((self.uri, self.version))
        text = self.editor.document().toRawText().replace("\u2029", "\n")
        if not self.opened:
            self.opened = True
            doc.update(languageId="pszkod", text=text)
            self.protocol.notify("textDocument/didOpen", {"textDocument": doc})
        else:
            self.protocol.notify(
                "textDocument/didChange", {"textDocument": doc, "contentChanges": [{"text": text}]}
            )

    def _event(self, method, params):
        if self.closed or method != "textDocument/publishDiagnostics" or not self._publishes:
            return
        uri, version = self._publishes[0]
        if params.get("uri") != uri:
            return
        self._publishes.popleft()
        if (
            uri == self.uri
            and version == self.version
            and params.get("version", version) == version
        ):
            self.diagnostics.emit(params.get("diagnostics", []))

    def _token(self):
        cursor = self.editor.textCursor()
        return self.version, self._sequence, cursor.position(), cursor.anchor()

    def action(self, name: str):
        self._action(name, automatic=False)

    def _action(self, name, automatic):
        if self.editor.isReadOnly() and name in ("rename", "formatting", "completion"):
            return
        if self.closed or not self.uri:
            return
        self._dismiss()
        self._sequence += 1
        if not self.ready:
            if self.protocol is None and 0 < self._restarts <= 2:
                self.activate()
            self._pending = name, self._token()
            return
        self._sync()
        cursor = self.editor.textCursor()
        params = {"textDocument": {"uri": self.uri}}
        if name == "formatting":
            params["options"] = {"tabSize": 2, "insertSpaces": True}
        else:
            # Qt positions within a block and LSP offsets both count UTF-16 units.
            if name in ("rename", "definition", "references"):
                # Symbol ranges are half-open. Accept a selection or the caret
                # immediately after a complete identifier as well.
                if cursor.hasSelection():
                    cursor.setPosition(cursor.selectionStart())
                elif cursor.positionInBlock():
                    pos = cursor.position()
                    doc = self.editor.document()
                    if re.match(r"\w", doc.characterAt(pos - 1)) and not re.match(
                        r"\w", doc.characterAt(pos)
                    ):
                        cursor.movePosition(QTextCursor.MoveOperation.PreviousCharacter)
            params["position"] = {
                "line": cursor.blockNumber(),
                "character": cursor.positionInBlock(),
            }
        if name == "references":
            params["context"] = {"includeDeclaration": True}
        method = "prepareRename" if name == "rename" else name
        self._request(method, params, automatic)

    def _request(self, method, params, automatic=False):
        token = self._token()

        def reply(result, error):
            if self.closed or token != self._token():
                return
            if self.editor.isReadOnly() and method in (
                "rename",
                "prepareRename",
                "formatting",
                "completion",
            ):
                return
            if error:
                self.status.emit(error)
            elif method == "references":
                self.references.emit(result or [])
            elif method == "formatting":
                self._apply(result or [])
            elif not result:
                if not automatic:
                    self.status.emit(self._tr("No match", "Nincs találat"))
            elif method == "completion":
                if automatic:
                    cursor = self.editor.textCursor()
                    cursor.movePosition(QTextCursor.StartOfBlock, QTextCursor.KeepAnchor)
                    word = re.search(r"\w+$", cursor.selectedText())
                    if word:
                        prefix = word.group().casefold()
                        result = [
                            item
                            for item in result
                            if item["label"].casefold().startswith(prefix)
                            and item["label"] != word.group()
                        ]
                    if not result or not self.editor.hasFocus():
                        return
                self._complete(result, token)
            elif method == "signatureHelp":
                self._signature(result)
            elif method == "definition":
                if result.get("uri") == self.uri:
                    cursor = self._range(result["range"])
                    if cursor is not None:
                        if self.declaration(cursor.blockNumber()):
                            return
                        self.editor.reveal(cursor)
                        self.editor.centerCursor()
                        self.editor.setFocus()
            elif method == "prepareRename":
                old = result["placeholder"]
                new, ok = QInputDialog.getText(
                    self.editor,
                    self._tr("Rename", "Átnevezés"),
                    self._tr("New name", "Új név"),
                    text=old,
                )
                if ok and new != old and not self.closed and self._token() == token:
                    self._request("rename", dict(params, newName=new))
            elif method == "rename":
                changes = result.get("documentChanges", [])
                expected = {"uri": self.uri, "version": self.version}
                if len(changes) == 1 and changes[0].get("textDocument") == expected:
                    edits = changes[0]["edits"]
                    if self.preview(edits) and expected["version"] == self.version:
                        self._apply(edits)
                else:
                    self.status.emit(self._tr("Outdated rename", "Elavult átnevezés"))

        self.protocol.request("textDocument/" + method, params, reply)

    def _complete(self, items, token):
        self._model.setStringList([item["label"] for item in items])
        self.completer.setCompletionPrefix("")
        self._popup_at = token
        popup = self.completer.popup()
        rect = self.editor.cursorRect()
        rect.setWidth(
            max(180, popup.sizeHintForColumn(0) + popup.verticalScrollBar().sizeHint().width())
        )
        self.completer.complete(rect)
        popup.setCurrentIndex(self.completer.completionModel().index(0, 0))

    def _insert(self, label):
        if self.closed or self._popup_at != self._token() or self.editor.isReadOnly():
            return
        cursor = self.editor.textCursor()
        if not cursor.hasSelection():
            left = QTextCursor(cursor)
            left.movePosition(
                QTextCursor.MoveOperation.StartOfBlock, QTextCursor.MoveMode.KeepAnchor
            )
            word = re.search(r"\w+$", left.selectedText())
            if word:
                right = QTextCursor(cursor)
                right.movePosition(
                    QTextCursor.MoveOperation.EndOfBlock, QTextCursor.MoveMode.KeepAnchor
                )
                suffix = re.match(r"\w*", right.selectedText()).group()
                start = cursor.position() - len(word.group().encode("utf-16-le")) // 2
                cursor.setPosition(cursor.position() + len(suffix.encode("utf-16-le")) // 2)
                cursor.setPosition(start, QTextCursor.MoveMode.KeepAnchor)
        cursor.insertText(label)
        self.editor.setTextCursor(cursor)
        self._dismiss()

    def _signature(self, answer):
        sig = answer["signatures"][answer.get("activeSignature", 0)]
        label = sig["label"]
        active = answer.get("activeParameter")
        start = label.find("(") + 1
        html = escape(label)
        for i, param in enumerate(sig.get("parameters", [])):
            part = param["label"]
            pos = label.find(part, start)
            if pos < 0:
                break
            start = pos + len(part)
            if i == active:
                html = escape(label[:pos]) + "<b>" + escape(part) + "</b>" + escape(label[start:])
                break
        html += "<br>" + escape(sig.get("documentation", ""))
        point = self.editor.viewport().mapToGlobal(self.editor.cursorRect().bottomLeft())
        QToolTip.showText(point, html, self.editor)
        self.status.emit(label)

    def _range(self, span):
        document = self.editor.document()
        cursor = QTextCursor(document)
        for key in ("start", "end"):
            loc = span[key]
            block = document.findBlockByNumber(loc["line"])
            col = loc["character"]
            if not block.isValid() or not 0 <= col < block.length():
                return None
            position = block.position() + col
            if key == "start":
                cursor.setPosition(position)
            elif position < cursor.position():
                return None
            else:
                cursor.setPosition(position, QTextCursor.MoveMode.KeepAnchor)
        return cursor

    def _apply(self, edits):
        if self.editor.isReadOnly():
            return
        if not edits:
            self.status.emit(self._tr("No changes", "Nincs változás"))
            return
        # Validate all original ranges before modifying any text. Work from the
        # end so that an earlier replacement cannot shift a later range.
        replacements = []
        for edit in edits:
            span = self._range(edit["range"])
            if span is None:
                self.status.emit(self._tr("Invalid edit range", "Hibás módosítási tartomány"))
                return
            replacements.append((span.selectionStart(), span.selectionEnd(), edit["newText"]))
        replacements.sort(reverse=True)
        if any(end > previous[0] for previous, (_, end, _) in zip(replacements, replacements[1:])):
            self.status.emit(self._tr("Overlapping edits", "Átfedő módosítások"))
            return
        cursor = self.editor.textCursor()
        cursor.beginEditBlock()
        try:
            for start, end, text in replacements:
                cursor.setPosition(start)
                cursor.setPosition(end, QTextCursor.MoveMode.KeepAnchor)
                cursor.insertText(text)
        finally:
            cursor.endEditBlock()

    def shutdown(self):
        if self.closed:
            return
        self.closed = True
        self._close_document()
        self.editor.removeEventFilter(self)
        if self.protocol is None:
            return
        self.protocol.request("shutdown", {}, lambda *_: None)
        self.protocol.notify("exit", {})
        self.protocol.close()
