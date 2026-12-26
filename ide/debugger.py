"""Asynchronous DAP inspector for the native Qt front end."""

from PySide6.QtCore import QSignalBlocker, Qt, QTimer, Signal
from PySide6.QtWidgets import (
    QHBoxLayout,
    QHeaderView,
    QInputDialog,
    QLineEdit,
    QPushButton,
    QStyledItemDelegate,
    QTabWidget,
    QTreeWidget,
    QTreeWidgetItem,
    QVBoxLayout,
    QWidget,
)
from shiboken6 import isValid
from terminal import Reply
from transport import Protocol

_ROLE = Qt.ItemDataRole.UserRole
_PAGE = 100
_INDICATOR = QTreeWidgetItem.ChildIndicatorPolicy


class TreeRows(QStyledItemDelegate):
    # A CSS padding rule freezes the widget palette when switching themes.
    def sizeHint(self, option, index):
        size = super().sizeHint(option, index)
        size.setHeight(size.height() + 8)
        return size


class DebugPanel(QWidget):
    output = Signal(str)
    location = Signal(int)
    status = Signal(str)
    phase = Signal(str)
    input_requested = Signal()
    screen = Signal(object)

    def __init__(self, lang: str, parent=None):
        super().__init__(parent)
        self.lang = lang
        self.protocol = None
        self.state = "idle"
        self.frame_id = None
        self.breakpoints = set()
        self.conditions = {}
        self._prompt_id = None
        self._expanded = set()
        self._selected = None
        self._frame_key = None
        self._ready = False
        self._epoch = 0
        self._path = ""
        self._moving = False
        self._break_revision = 0
        # Coalesce the continued/stopped pair emitted on every F10. Invalidate
        # all references immediately, but retain rows until the next snapshot.
        self._expiry = QTimer(self)
        self._expiry.setSingleShot(True)
        self._expiry.setInterval(180)
        self._expiry.timeout.connect(self._clear_stack)

        tr = self._label
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        self.tabs = QTabWidget()
        self.tabs.setDocumentMode(True)
        layout.addWidget(self.tabs)
        self.answer = Reply(self)
        self.answer.submitted.connect(self._submit_input)
        layout.addWidget(self.answer)
        self._clear_input()
        self.variables = self._tree(
            tr("Variable", "Változó"), tr("Value", "Érték"), tr("Type", "Típus")
        )
        self.stack = self._tree(tr("Routine", "Alprogram"), tr("Line", "Sor"))
        self.stack.setRootIsDecorated(False)
        self.stack.header().setSectionResizeMode(0, QHeaderView.ResizeMode.Stretch)
        self.stack.header().setSectionResizeMode(1, QHeaderView.ResizeMode.ResizeToContents)
        self.stack.currentItemChanged.connect(self._select_frame)

        locals_page = QWidget()
        box = QVBoxLayout(locals_page)
        box.setContentsMargins(0, 0, 0, 0)
        box.addWidget(self.variables)
        self.edit_button = QPushButton(tr("Edit value…", "Érték módosítása…"))
        self.edit_button.setEnabled(False)
        self.edit_button.clicked.connect(self._prompt_value)
        self.variables.currentItemChanged.connect(self._selection)
        box.addWidget(self.edit_button, 0, Qt.AlignmentFlag.AlignRight)
        self.tabs.addTab(locals_page, tr("Variables", "Változók"))
        self.tabs.addTab(self.stack, tr("Call stack", "Hívási lánc"))

        watch_page = QWidget()
        box = QVBoxLayout(watch_page)
        box.setContentsMargins(0, 0, 0, 0)
        bar = QHBoxLayout()
        self.watch_input = QLineEdit()
        self.watch_input.setPlaceholderText(tr("Watch expression", "Figyelt kifejezés"))
        self.watch_input.setClearButtonEnabled(True)
        self.watch_input.returnPressed.connect(self._submit_watch)
        bar.addWidget(self.watch_input, 1)
        add = QPushButton(tr("Add", "Hozzáadás"))
        add.clicked.connect(self._submit_watch)
        bar.addWidget(add)
        self.remove_button = QPushButton(tr("Remove", "Törlés"))
        self.remove_button.clicked.connect(self._remove_watch)
        self.remove_button.setEnabled(False)
        bar.addWidget(self.remove_button)
        box.addLayout(bar)
        self.watches = self._tree(
            tr("Expression", "Kifejezés"), tr("Value", "Érték"), tr("Type", "Típus")
        )
        self.watches.currentItemChanged.connect(self._selection)
        box.addWidget(self.watches)
        self.tabs.addTab(watch_page, tr("Watches", "Figyelés"))
        for tree in (self.variables, self.watches):
            tree.itemExpanded.connect(self._expand)
            tree.itemDoubleClicked.connect(self._activate)

    def _clear_input(self):
        self._prompt_id = None
        self.answer.request = ""
        self.answer.clear()
        self.answer.hide()

    def _submit_input(self, value):
        if self._prompt_id is None:
            return
        args = {"id": self._prompt_id, "value": value}
        self._clear_input()
        self._request("pszkodInput", args, epoch=self._epoch)

    def _label(self, en, hu):
        return hu if self.lang == "hu" else en

    @staticmethod
    def _tree(*columns):
        tree = QTreeWidget()
        tree.setHeaderLabels(columns)
        tree.setAlternatingRowColors(True)
        tree.setUniformRowHeights(True)
        tree.setItemDelegate(TreeRows(tree))
        tree.header().setMinimumHeight(tree.fontMetrics().height() + 10)
        tree.setTextElideMode(Qt.TextElideMode.ElideRight)
        header = tree.header()
        header.setStretchLastSection(False)
        header.setSectionResizeMode(1, QHeaderView.ResizeMode.Stretch)
        if len(columns) == 3:
            tree.setColumnWidth(0, 112)
            tree.setColumnWidth(2, 84)
        return tree

    def _phase(self, state):
        if self.state != state:
            self.state = state
            self.phase.emit(state)

    def _request(self, command, args, handler=None, *, fatal=False, epoch=None):
        """Ignore replies from old processes or old paused frame selections."""
        client = self.protocol
        if client is None:
            return

        def done(body, error):
            if self.protocol is not client or (epoch is not None and epoch != self._epoch):
                return
            if error and fatal:
                self._failed(error)
            elif handler:
                handler(body or {}, error)
            elif error:
                self.status.emit(error)

        client.request(command, args, done)

    def start(
        self, executable: str, path: str, args: list[str], breakpoints: set[int], conditions=None
    ):
        self.close_session()
        self._path = str(path)
        self.breakpoints = set(breakpoints)
        self.conditions = dict(conditions or {})
        client = Protocol(str(executable), self.lang, "--dap", self)
        self.protocol = client
        client.event.connect(
            lambda name, body: self._event(name, body or {}) if client is self.protocol else None
        )
        client.failed.connect(
            lambda error: self._failed(error) if client is self.protocol else None
        )
        self._phase("running")
        launch = {
            "program": self._path,
            "args": list(args),
            "interactive": True,
            "stopOnEntry": True,
        }
        self._request(
            "initialize",
            {
                "adapterID": "pszkod",
                "linesStartAt1": True,
                "columnsStartAt1": True,
                "pathFormat": "path",
                "supportsVariablePaging": True,
            },
            lambda *_: self._request("launch", launch, fatal=True),
            fatal=True,
        )

    def update_breakpoints(self, lines: set[int], conditions=None):
        self.breakpoints = set(lines)
        self.conditions = dict(conditions or {})
        if self._ready:
            self._send_breakpoints()

    def _send_breakpoints(self, initial=False):
        self._break_revision += 1
        revision = self._break_revision
        lines = sorted(self.breakpoints)

        def reply(data, error):
            if error:
                self.status.emit(error)
            elif revision == self._break_revision:
                for line, bp in zip(lines, data.get("breakpoints", [])):
                    if not bp.get("verified"):
                        self.status.emit(f"{line}: {bp.get('message', '')}")
            if initial:
                self._request("configurationDone", {}, fatal=True)

        self._request(
            "setBreakpoints",
            {
                "source": {"path": self._path},
                "breakpoints": [
                    {"line": n, "condition": self.conditions.get(n, "")} for n in lines
                ],
            },
            reply,
            fatal=initial,
        )

    def command(self, name: str):
        if name == "stop":
            self.close_session()
            return
        if self.protocol is None or self._moving or not self._ready:
            return
        if name == "pause":
            if self.state == "running":
                self._request("pause", {"threadId": 1})
            return
        if self.state != "paused" or name not in ("next", "stepIn", "stepOut", "continue"):
            return
        self._moving = True

        def reply(_, error):
            if error:
                self._moving = False
                self.status.emit(error)

        self._request(name, {"threadId": 1}, reply)

    def _event(self, name, body):
        if name == "initialized":
            self._ready = True
            self._send_breakpoints(initial=True)
        elif name == "output":
            self.output.emit(body.get("output", ""))
        elif name == "pszkodScreen":
            self.screen.emit(body)
        elif name == "pszkodInput":
            if self._expiry.isActive():
                self._clear_stack()
            self._prompt_id = body["id"]
            self.answer.request = body["type"]
            self.answer.setPlaceholderText(
                self._label("Press a key", "Nyomj le egy billentyűt")
                if body["type"] == "key"
                else self._label(
                    "Type input and press Enter", "Írd be az értéket, majd nyomj Entert"
                )
            )
            self.input_requested.emit()
            self.answer.show()
            self.answer.setFocus()
        elif name == "continued":
            self._moving = False
            self._invalidate()
            self._expiry.start()
            self._phase("running")
        elif name == "stopped":
            self._moving = False
            self._expiry.stop()
            self._invalidate()
            self._phase("paused")
            if body.get("description"):
                self.status.emit(body["description"])
            self._request(
                "stackTrace", {"threadId": 1}, self._stack_reply, epoch=self._epoch, fatal=True
            )
        elif name == "exited":
            self.status.emit(
                self._label("Exit code", "Kilépési kód") + f" {body.get('exitCode', 0)}"
            )
        elif name == "terminated":
            self.close_session()

    def _failed(self, message):
        self.output.emit(message.rstrip() + "\n")
        self.status.emit(message)
        self.close_session()

    def close_session(self):
        client, self.protocol = self.protocol, None
        self._ready = self._moving = False
        self._clear_stack()
        if client is not None:
            client.close()
            client.deleteLater()
        self._phase("idle")

    def closeEvent(self, event):
        self.close_session()
        super().closeEvent(event)

    def _invalidate(self):
        self._clear_input()
        self._epoch += 1
        self.frame_id = None
        self._selection()

    def _clear_stack(self):
        self._expiry.stop()
        had_frame = self.stack.topLevelItemCount() > 0
        self._invalidate()
        self._expanded.clear()
        self._selected = None
        self._frame_key = None
        # Removing the selected caller would otherwise select a different
        # frame and request its locals after the interpreter has resumed.
        with QSignalBlocker(self.stack):
            self.stack.clear()
        self.variables.clear()
        self._reset_watches()
        if had_frame:
            self.location.emit(0)
        self._selection()

    @staticmethod
    def _trim(parent, count):
        while parent.childCount() > count:
            parent.takeChild(parent.childCount() - 1)

    @staticmethod
    def _row(parent, index, name):
        item = parent.child(index)
        if item is not None and item.text(0) != name:
            parent.takeChild(index)
            item = None
        if item is None:
            item = QTreeWidgetItem([name])
            parent.insertChild(index, item)
        return item

    def _stack_reply(self, data, _error):
        frames = data.get("stackFrames", [])
        if not frames:
            self._clear_stack()
            return
        with QSignalBlocker(self.stack):
            parent = self.stack.invisibleRootItem()
            self._trim(parent, len(frames))
            for i, frame in enumerate(frames):
                item = self._row(parent, i, frame["name"])
                item.setText(1, str(frame["line"]))
                item.setData(0, _ROLE, frame)
                item.setData(0, _ROLE + 1, self._epoch)
            self.stack.setCurrentItem(parent.child(0))
        self._select_frame(parent.child(0), None)

    def _select_frame(self, item, _previous):
        if (
            item is None
            or self.state != "paused"
            or (self.frame_id is None and item.data(0, _ROLE + 1) != self._epoch)
        ):
            return
        frame = item.data(0, _ROLE)
        row = self.stack.indexOfTopLevelItem(item)
        depth = self.stack.topLevelItemCount() - row if row >= 0 else 0
        frame_key = (frame["name"], depth)
        if self._frame_key != frame_key:
            self._expanded.clear()
            self._selected = None
            self._frame_key = frame_key
        self.frame_id = frame["id"]
        self.location.emit(frame["line"])
        self._refresh()

    def _refresh(self):
        self._epoch += 1
        self._selection()
        if self.frame_id is None:
            return

        def refresh_watches():
            for i in range(self.watches.topLevelItemCount()):
                self._evaluate(self.watches.topLevelItem(i))

        def scopes(data, error):
            parent = self.variables.invisibleRootItem()
            if error:
                self.variables.clear()
                self.status.emit(error)
                return
            scopes = [s for s in data.get("scopes", []) if s.get("namedVariables", 1)]
            if not scopes:
                self.variables.clear()
                return
            self.variables.setUpdatesEnabled(False)
            try:
                if (
                    len(scopes) == 1
                    and scopes[0].get("presentationHint", "locals") == "locals"
                    and (scopes[0].get("namedVariables") or 0) <= _PAGE
                ):
                    # A watch can prompt an immediate edit. Publish it only after
                    # the corresponding locals have current DAP references.
                    self._load(
                        parent,
                        scopes[0]["variablesReference"],
                        scopes[0].get("namedVariables"),
                        on_loaded=refresh_watches,
                    )
                    return
                self._trim(parent, len(scopes))
                for index, scope in enumerate(scopes):
                    count = scope.get("namedVariables")
                    ref = scope["variablesReference"]
                    kind = scope.get("presentationHint", "locals")
                    fresh = not parent.child(index) or parent.child(index).text(0) != scope["name"]
                    root = self._row(parent, index, scope["name"])
                    self._display(
                        root,
                        {"variablesReference": ref, "namedVariables": count, "value": str(count)},
                        readonly=kind == "globals",
                    )
                    if fresh:
                        root.setExpanded(True)
            finally:
                self.variables.setUpdatesEnabled(True)

            refresh_watches()

        self._request("scopes", {"frameId": self.frame_id}, scopes, epoch=self._epoch)

    def _selection(self, *_):
        item = self.variables.currentItem()
        data = item.data(0, _ROLE) if item else None
        self.edit_button.setEnabled(
            bool(
                data
                and data.get("epoch") == self._epoch
                and data.get("parent_ref")
                and not data.get("readonly")
            )
        )
        self.remove_button.setEnabled(self.watches.currentItem() is not None)

    @staticmethod
    def _path_of(item):
        path = []
        while item is not None:
            path.append(item.text(0))
            item = item.parent()
        return tuple(reversed(path))

    def _remember_tree(self):
        # DAP references become invalid on mutation. Restore by path only.
        self._expanded.clear()
        self._selected = self._path_of(self.variables.currentItem())
        nodes = [self.variables.invisibleRootItem()]
        while nodes:
            node = nodes.pop()
            for index in range(node.childCount()):
                child = node.child(index)
                if child.isExpanded():
                    self._expanded.add(self._path_of(child))
                    nodes.append(child)

    def _display(self, item, data, parent_ref=None, readonly=False):
        readonly |= "readOnly" in data.get("presentationHint", {}).get("attributes", [])
        value = data.get("value", data.get("result", ""))
        kind = data.get("type", "")
        ref = data.get("variablesReference", 0)
        if item.text(1) != value:
            item.setText(1, value)
        if item.text(2) != kind:
            item.setText(2, kind)
        for col in range(3):
            text = item.text(col)
            if col == 0 and readonly:
                text += self._label(" (read-only)", " (csak olvasható)")
            if item.toolTip(col) != text:
                item.setToolTip(col, text)
        item.setData(
            0,
            _ROLE,
            {
                "epoch": self._epoch,
                "ref": ref,
                "parent_ref": parent_ref,
                "loaded": False,
                "readonly": readonly,
                "start": data.get("start", 0),
                "count": data.get("indexedVariables", data.get("namedVariables")),
            },
        )
        if not ref or not item.isExpanded():
            item.takeChildren()
        if not ref:
            item.setExpanded(False)
        indicator = _INDICATOR.ShowIndicator if ref else _INDICATOR.DontShowIndicator
        if item.childIndicatorPolicy() != indicator:
            item.setChildIndicatorPolicy(indicator)
        if item.treeWidget() is self.variables:
            path = self._path_of(item)
            if path in self._expanded:
                item.setExpanded(True)
            if path == self._selected:
                self.variables.setCurrentItem(item)

        if item.isExpanded():
            self._expand(item)

    def _expand(self, item):
        data = item.data(0, _ROLE) or {}
        if data.get("epoch") == self._epoch and data.get("ref") and not data.get("loaded"):
            data["loaded"] = True
            item.setData(0, _ROLE, data)
            self._load(item, data["ref"], data["count"], data["start"], data["readonly"])

    def _load(self, parent, ref, total, start=0, readonly=False, *, on_loaded=None):
        # Recursively bound the number of child ranges and DAP page sizes.
        if total and total > _PAGE:
            step = _PAGE
            while step * _PAGE < total:
                step *= _PAGE
            self._trim(parent, (total + step - 1) // step)
            for offset in range(0, total, step):
                first = start + offset
                size = min(step, total - offset)
                group = self._row(parent, offset // step, f"[{first + 1}…{first + size}]")
                self._display(
                    group,
                    {"variablesReference": ref, "start": first, "indexedVariables": size},
                    readonly=readonly,
                )
            return

        def children(data, error):
            if not isValid(parent):
                return
            if error:
                parent.takeChildren()
                self.status.emit(error)
                return
            rows = data.get("variables", [])
            self._trim(parent, len(rows))
            for i, row in enumerate(rows):
                item = self._row(parent, i, row["name"])
                self._display(item, row, ref, readonly)
            self._selection()
            if on_loaded:
                on_loaded()

        self._request(
            "variables",
            {"variablesReference": ref, "start": start, "count": total or _PAGE},
            children,
            epoch=self._epoch,
        )

    def _activate(self, item, _column):
        data = item.data(0, _ROLE) or {}
        if item.treeWidget() is self.variables and data.get("parent_ref") and not data.get("ref"):
            self._prompt_value()

    def _prompt_value(self):
        item = self.variables.currentItem()
        if item is None or not self.edit_button.isEnabled():
            return
        epoch = self._epoch
        current = item.text(1)
        if current.startswith("<") and current.endswith(">"):
            current = ""
        text, ok = QInputDialog.getText(
            self,
            self._label("Edit value", "Érték módosítása"),
            self._label("Expression", "Kifejezés") + f" ({item.text(0)})",
            text=current,
        )
        if ok and epoch == self._epoch:
            self.set_value(item, text)

    def set_value(self, item: QTreeWidgetItem, expression: str):
        if self.state != "paused" or self._moving or not isValid(item):
            return
        data = item.data(0, _ROLE) or {}
        if data.get("epoch") != self._epoch or not data.get("parent_ref") or data.get("readonly"):
            return

        def edited(_, error):
            if error:
                self.status.emit(error)
            else:
                self._remember_tree()
                self._refresh()

        self._request(
            "setVariable",
            {"variablesReference": data["parent_ref"], "name": item.text(0), "value": expression},
            edited,
            epoch=self._epoch,
        )

    def _submit_watch(self):
        self.add_watch(self.watch_input.text())
        self.watch_input.clear()

    def add_watch(self, expression: str):
        expression = expression.strip()
        if not expression:
            return
        matches = self.watches.findItems(expression, Qt.MatchFlag.MatchExactly, 0)
        item = matches[0] if matches else QTreeWidgetItem(self.watches, [expression, "—"])
        self.watches.setCurrentItem(item)
        if not matches and self.frame_id is not None:
            self._evaluate(item)

    def _remove_watch(self):
        item = self.watches.currentItem()
        if item is not None:
            while item.parent() is not None:
                item = item.parent()
            self.watches.takeTopLevelItem(self.watches.indexOfTopLevelItem(item))
            self._selection()

    def _reset_watches(self):
        for i in range(self.watches.topLevelItemCount()):
            item = self.watches.topLevelItem(i)
            item.setExpanded(False)
            item.takeChildren()
            self._display(item, {"result": "—"})

    def _evaluate(self, item):
        def evaluated(body, error):
            if isValid(item) and item.treeWidget() is self.watches:
                self._display(item, {"result": error} if error else body)

        self._request(
            "evaluate",
            {"frameId": self.frame_id, "expression": item.text(0), "context": "watch"},
            evaluated,
            epoch=self._epoch,
        )
