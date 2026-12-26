"""Qt declaration projection. Rust owns name resolution and signature changes."""

import difflib
import re
from dataclasses import dataclass, field

from editor import Syntax
from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtGui import QFontDatabase, QTextCursor
from PySide6.QtWidgets import (
    QComboBox,
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QMenu,
    QPlainTextEdit,
    QPushButton,
    QStyledItemDelegate,
    QTableWidget,
    QTableWidgetItem,
    QTreeWidget,
    QTreeWidgetItem,
    QVBoxLayout,
    QWidget,
)
from shiboken6 import isValid


@dataclass
class Entry:
    kind: str
    name: str
    row: int
    end: int
    detail: str = ""
    scope: int = 0
    fields: list = field(default_factory=list)


@dataclass
class Scope:
    header: int
    sep: int
    columns: list
    code: int
    end: int
    variables: list = field(default_factory=list)


def identifier(name):
    return name.isidentifier() and name[0].isalpha()


SHORT = re.compile(r"(?:String|Sztring)\s*\[([^\[\],]+)\]")
FILE = re.compile(
    r"(.+?) (?:element typed file|typed file|elemű típusos fájl|típusos fájl)|(?:Typed file|Típusos fájl) (.+)"
)


def array_parts(detail):
    m = re.fullmatch(
        r"(?:(?:One dimensional|Two dimensional|Egydimenziós|Kétdimenziós) )?"
        r"(.+?)(?: element type array| típusú adatokból álló tömb| array| tömb)?\s*\[([^,\]]+)(?:,([^\]]+))?\]",
        detail,
    )
    return m.groups("") if m and m[1] not in ("String", "Sztring") else None


class Outline:
    def __init__(self, source):
        self.source = source
        self.lines = source.split("\n")
        self.scopes, self.items, self.sections = [], [], {}
        stripped = re.sub(
            r""""[^"\n]*"|'[^'\n]*'|/\*[\s\S]*?(?:\*/|\Z)""",
            lambda m: re.sub("[^\n]", " ", m[0]) if m[0].startswith("/*") else m[0],
            source,
        ).split("\n")
        section = None
        for i, line in enumerate(stripped):
            words = " ".join(line.split())
            if words in (
                "Description Identifier Type Nature",
                "Description Identifier Type Nature Error",
                "Funkció Azonosító Típus Jelleg",
                "Funkció Azonosító Típus Jelleg Hiba",
            ):
                sep = i + 1
                while sep < len(stripped) and not stripped[sep].strip():
                    sep += 1
                if sep == len(stripped) or not re.fullmatch(r"_+\s*", stripped[sep]):
                    continue
                cols = [m.start() for m in re.finditer(r"\S+", line)]
                if not self.scopes:
                    self.hu = words.startswith("Funkció")
                self.scopes.append(Scope(i, sep, cols, sep + 1, len(stripped)))
            if self.scopes or not words:
                continue
            if line.rstrip() in ("Constant", "Konstans", "Type", "Típus"):
                section = "constant" if words in ("Constant", "Konstans") else "type"
                self.sections[section] = i
            elif section and line[0].isspace() and self.items:
                item = self.items[-1]
                item.detail += "\n" + line.rstrip()
                item.end = i + 1
            elif section and len(words.split()) >= 2:
                name, detail = line.split(None, 1)
                detail = detail.lstrip("= ").rstrip()
                kind = section
                if section == "type":
                    if detail.startswith(("Record", "Rekord")):
                        kind = "record"
                    elif SHORT.fullmatch(detail):
                        kind = "short"
                    elif FILE.fullmatch(detail):
                        kind = "file"
                    elif array_parts(detail):
                        kind = "array"
                self.items.append(Entry(kind, name, i, i + 1, detail))
        for n, s in enumerate(self.scopes):
            if n + 1 < len(self.scopes):
                s.end = self.scopes[n + 1].header
            while s.end > s.sep + 1 and not self.lines[s.end - 1].strip():
                s.end -= 1
            while s.code < s.end:
                row = stripped[s.code]
                if row.strip():
                    cols = s.columns + [len(row)]
                    values = [row[a:b].strip() for a, b in zip(cols, cols[1:])]
                    if (
                        not identifier(values[1])
                        or "<-" in row
                        or re.match(r"\s*(?:\w+\(|(?:Write|Ki|Read|Be):)", row)
                    ):
                        break
                    v = Entry("variable", values[1], s.code, s.code + 1, values[2], n, values)
                    s.variables.append(v)
                    self.items.append(v)
                s.code += 1
            if n:
                sig = stripped[s.code].strip() if s.code < s.end else "?"
                self.items.append(
                    Entry("routine", sig.partition("(")[0].strip(), s.header, s.end, sig, n)
                )

    def local(self, hu, en):
        return hu if self.hu else en

    def replace(self, start, end, rows):
        return "\n".join(self.lines[:start] + rows + self.lines[end:])

    def variable(self, scope, fields):
        cols = scope.columns
        result = ""
        for i, value in enumerate(fields):
            if i + 1 < len(cols) and len(value) > cols[i + 1] - cols[i]:
                raise ValueError(self.local("Túl hosszú oszlop", "Column too wide") + f" ({i + 1})")
            result = result.ljust(cols[i]) + value
        return result.rstrip()

    def patch(self, kind, old, name, detail, scope=0, description="", role="M"):
        if old:
            start, end = old.row, old.end
        else:
            start = end = (
                self.sections.get("type", self.scopes[0].header)
                if kind == "constant"
                else self.scopes[0].header
            )
        if kind == "variable":
            s = self.scopes[scope]
            if not old:
                start = end = s.variables[-1].end if s.variables else s.sep + 1
            fields = [description, name, detail, role] + (old.fields[4:] if old else [])
            return self.replace(start, end, [self.variable(s, fields)])
        constant = kind == "constant"
        rows = [name + (" = " if constant else " ") + detail]
        if ("constant" if constant else "type") not in self.sections:
            rows.insert(
                0, self.local("Konstans", "Constant") if constant else self.local("Típus", "Type")
            )
        return self.replace(start, end, rows)


def code_box(text):
    box = QPlainTextEdit()
    box.setFont(QFontDatabase.systemFont(QFontDatabase.FixedFont))
    box.setLineWrapMode(QPlainTextEdit.NoWrap)
    box.syntax = Syntax(box)
    box.setPlainText(text)
    return box


def select(values, value=""):
    combo = QComboBox()
    combo.setEditable(True)
    combo.addItems(values)
    if value:
        combo.setCurrentText(value)
    return combo


class TypeDelegate(QStyledItemDelegate):
    def __init__(self, names, parent):
        super().__init__(parent)
        self.names = names

    def createEditor(self, parent, option, index):
        editor = QComboBox(parent)
        editor.setEditable(True)
        editor.addItems(self.names)
        return editor

    def setEditorData(self, editor, index):
        editor.setCurrentText(index.data(Qt.EditRole) or "")

    def setModelData(self, editor, model, index):
        model.setData(index, editor.currentText().strip(), Qt.EditRole)


class Rows(QTableWidget):
    """Preserve each parameter's original index across moves and edits."""

    def __init__(self, headings):
        super().__init__(0, len(headings))
        self.setHorizontalHeaderLabels(headings)
        self.horizontalHeader().setSectionResizeMode(QHeaderView.Stretch)
        self.setMinimumHeight(140)

    def add(self, values, origin=None):
        row = self.rowCount()
        self.insertRow(row)
        for col, value in enumerate(values):
            cell = QTableWidgetItem(value)
            if col == 0:
                cell.setData(Qt.UserRole, origin)
            self.setItem(row, col, cell)
        self.setCurrentCell(row, 0)

    def values(self):
        for row in range(self.rowCount()):
            yield (
                self.item(row, 0).data(Qt.UserRole),
                [self.item(row, c).text().strip() for c in range(self.columnCount())],
            )

    def move(self, delta):
        a = self.currentRow()
        b = a + delta
        if a < 0 or not 0 <= b < self.rowCount():
            return
        for col in range(self.columnCount()):
            first = self.takeItem(a, col)
            self.setItem(a, col, self.takeItem(b, col))
            self.setItem(b, col, first)
        self.setCurrentCell(b, 0)


def record_fields(detail):
    text = detail[6:].strip().strip(";() ")
    for row in re.split(r"(?:\n|;|,(?![^\[]*\]))", text):
        if row.strip():
            yield row.strip().split(None, 1)


def apply_edits(source, changes):
    # CP1250 encodable documents have one UTF-16 unit per character.
    offsets = [0]
    for row in source.split("\n"):
        offsets.append(offsets[-1] + len(row) + 1)

    def pos(loc):
        return offsets[loc["line"]] + loc["character"]

    edits = sorted(
        (pos(e["range"]["start"]), pos(e["range"]["end"]), e["newText"]) for e in changes
    )
    prev = len(source)
    for start, end, value in reversed(edits):
        if not 0 <= start <= end <= prev:
            raise ValueError("LSP range")
        source = source[:start] + value + source[end:]
        prev = start
    return source


class Designer(QDialog):
    def __init__(self, dock, kind, old=None, scope=0):
        super().__init__(dock)
        self.dock, self.window, self.kind, self.old = dock, dock.host, kind, old
        self.editor = self.window.editor
        self.scope = old.scope if old else scope
        self.outline = o = dock.outline
        self.t = t = self.window.t
        self.setWindowTitle(dock.names[kind])
        self.resize(650 if kind in ("record", "routine") else 390, self.sizeHint().height())
        layout = QVBoxLayout(self)
        form = QFormLayout()
        layout.addLayout(form)
        self.name = QLineEdit(old.name if old else "")
        self.name.setReadOnly(old is not None)
        form.addRow(t("Azonosító", "Identifier"), self.name)
        detail = old.detail if old else ""
        types = o.local(
            ["Egész", "Valós", "Karakter", "Logikai", "Sztring", "Egészhalmaz", "Karakterhalmaz"],
            ["Integer", "Float", "Character", "Logical", "String", "Integer set", "Character set"],
        )
        types.extend(
            v.name
            for v in o.items
            if v.kind in ("type", "record", "array", "short", "file") and v != old
        )
        if kind == "variable":
            self.description = QLineEdit(old.fields[0] if old else "")
            self.role = select(["M", "I", "O", "I,O"], old.fields[3] if old else "M")
            form.addRow(t("Leírás", "Description"), self.description)
            form.addRow(t("Jelleg", "Nature"), self.role)
        if kind == "constant":
            self.value = QLineEdit(detail)
            form.addRow(t("Érték", "Value"), self.value)
        elif kind == "short":
            self.bound = QLineEdit(SHORT.fullmatch(detail)[1] if old else "32")
            form.addRow(t("Hossz vagy konstansnév", "Length or constant"), self.bound)
        elif kind == "file":
            part = FILE.fullmatch(detail) if old else None
            self.element = select(types, (part[1] or part[2]) if part else types[0])
            form.addRow(t("Fájlelem típusa", "File element type"), self.element)
        elif kind == "array":
            element, first, second = array_parts(detail) or (types[0], "5", "")
            self.element, self.first, self.second = (
                select(types, element),
                QLineEdit(first),
                QLineEdit(second),
            )
            self.second.setPlaceholderText(t("Vektornál üres", "Leave empty for a vector"))
            form.addRow(t("Elemtípus", "Element type"), self.element)
            form.addRow(t("Méret / sorok", "Length / rows"), self.first)
            form.addRow(t("Oszlopok", "Columns"), self.second)
        elif kind in ("record", "routine"):
            routine = kind == "routine"
            labels = [t("Név", "Name"), t("Típus", "Type")]
            if routine:
                labels += [t("Jelleg", "Nature"), t("Új argumentum", "New argument")]
            layout.addWidget(
                QLabel(t("Paraméterek", "Parameters") if routine else t("Mezők", "Fields"))
            )
            self.rows = Rows(labels)
            self.rows.setItemDelegateForColumn(1, TypeDelegate(types, self.rows))
            layout.addWidget(self.rows)
            tools = QHBoxLayout()
            layout.addLayout(tools)
            initial = ["", types[0]] + (["I", ""] if routine else [])
            for caption, fn in [
                (t("+ Sor", "+ Row"), lambda: self.rows.add(initial)),
                (
                    t("Sor törlése", "Remove row"),
                    lambda: self.rows.removeRow(self.rows.currentRow()),
                ),
                ("↑", lambda: self.rows.move(-1)),
                ("↓", lambda: self.rows.move(1)),
            ]:
                b = QPushButton(caption)
                b.setAutoDefault(False)
                b.clicked.connect(fn)
                tools.addWidget(b)
            if routine:
                self.origins = []
                body = []
                if old:
                    s = o.scopes[old.scope]
                    lookup = {v.name: v for v in s.variables}
                    for key in old.detail.partition("(")[2].rstrip(")").split(","):
                        if key.strip():
                            arg = lookup[key.strip()]
                            self.rows.add(
                                [arg.name, arg.detail, arg.fields[3], ""], len(self.origins)
                            )
                            self.origins.append(arg)
                    body = o.lines[s.code + 1 : s.end]
                    layout.addWidget(QLabel(t("Törzs", "Body")))
                    self.body = code_box("\n".join(body))
                    layout.addWidget(self.body)
                else:
                    self.mode = QComboBox()
                    self.mode.addItems([t("Eljárás", "Procedure"), t("Függvény", "Function")])
                    form.addRow(t("Típus", "Kind"), self.mode)
                    self.rows.hideColumn(3)
                    self.rows.setMaximumHeight(175)
                    self.setWindowTitle(t("Új alprogram", "New routine"))
            elif old:
                for i, pair in enumerate(record_fields(detail)):
                    name, typ = pair
                    self.rows.add([name, typ], i)
            else:
                self.rows.add(initial)
        else:
            self.value = select(types, detail)
            form.addRow(t("Típus", "Type"), self.value)
        self.error = QLabel()
        self.error.setTextFormat(Qt.PlainText)
        self.error.setWordWrap(True)
        layout.addWidget(self.error)
        buttons = QDialogButtonBox(QDialogButtonBox.Ok | QDialogButtonBox.Cancel)
        self.ok = buttons.button(QDialogButtonBox.Ok)
        create = kind == "routine" and not old
        self.ok.setText(t("Létrehozás", "Create") if create else t("Előnézet", "Preview"))
        self.ok.setObjectName("primary")
        self.name.setFocus()
        buttons.button(QDialogButtonBox.Cancel).setText(t("Mégse", "Cancel"))
        buttons.rejected.connect(self.reject)
        buttons.accepted.connect(self.plan)
        layout.addWidget(buttons)

    def plan(self):
        try:
            self.propose()
        except (ValueError, KeyError, IndexError) as exc:
            self.error.setText(str(exc) or self.t("Hibás adat", "Invalid value"))

    def propose(self):
        o, old, kind, t = self.outline, self.old, self.kind, self.t
        name = self.name.text().strip()
        if not identifier(name) or any(
            v != old
            and v.name == name
            and (kind != "variable" or v.kind == "constant" or v.scope == self.scope)
            for v in o.items
        ):
            raise ValueError(t("Hibás vagy foglalt név.", "Invalid or duplicate name."))
        desc, role = "", "M"
        if kind == "constant":
            detail = self.value.text().strip()
        elif kind == "short":
            length = self.bound.text().strip()
            if not (
                length.isascii()
                and length.isdigit()
                and int(length) > 0
                or any(x.kind == "constant" and x.name == length for x in o.items)
            ):
                raise ValueError(
                    t("Pozitív hossz vagy konstansnév kell.", "Use a positive length or constant.")
                )
            detail = o.local("Sztring", "String") + "[" + length + "]"
        elif kind == "file":
            element = self.element.currentText().strip()
            if not element:
                raise ValueError(t("Hiányzik az elemtípus.", "Missing element type."))
            detail = element + o.local(" elemű típusos fájl", " element typed file")
        elif kind == "array":
            dims = [self.first.text().strip(), self.second.text().strip()]
            if not dims[1]:
                dims.pop()
            if not all(x.isascii() and x.isdigit() and int(x) > 0 or identifier(x) for x in dims):
                raise ValueError(
                    t(
                        "Pozitív méretet vagy konstansnevet adj meg.",
                        "Use positive sizes or constant names.",
                    )
                )
            rank = o.local(
                ["Egydimenziós", "Kétdimenziós"], ["One dimensional", "Two dimensional"]
            )[len(dims) - 1]
            detail = f"{rank} {self.element.currentText().strip()} {o.local('tömb', 'array')}[{', '.join(dims)}]"
        elif kind in ("record", "routine"):
            rows = list(self.rows.values())
            keys = [fields[0] for _, fields in rows]
            if len(set(keys)) != len(keys) or any(
                not identifier(v[0]) or not v[1] for _, v in rows
            ):
                raise ValueError(t("Ellenőrizd a neveket és típusokat.", "Check names and types."))
            if kind == "routine":
                return self.routine(name, rows)
            if not rows:
                raise ValueError(t("Adj meg legalább egy mezőt.", "Add at least one field."))
            if old:
                previous = list(record_fields(old.detail))
                renamed = [(i, f) for i, f in rows if i is not None and f[0] != previous[i][0]]
                if renamed:
                    if (
                        len(renamed) != 1
                        or len(rows) != len(previous)
                        or any(i != j or f[1] != previous[j][1] for j, (i, f) in enumerate(rows))
                    ):
                        raise ValueError(
                            t("Egyszerre egy mezőt nevezz át.", "Rename one field at a time.")
                        )
                    i, fields = renamed[0]
                    original = "\n".join(o.lines[old.row : old.end])
                    matches = list(
                        re.finditer(r"(?<!\w)" + re.escape(previous[i][0]) + r"(?=\s)", original)
                    )
                    if len(matches) != 1:
                        raise ValueError(t("Használd az F2-t a mezőn.", "Use F2 on the field."))
                    before = original[: matches[0].start()]
                    return self.request(
                        "textDocument/rename",
                        dict(
                            position=dict(
                                line=old.row + before.count("\n"),
                                character=len(before.split("\n")[-1]),
                            ),
                            newName=fields[0],
                        ),
                    )
            detail = o.local("Rekord", "Record") + "".join(f"\n  {a} {b}" for _, (a, b) in rows)
        else:
            detail = self.value.currentText().strip()
            if kind == "variable":
                desc, role = self.description.text().strip(), self.role.currentText().strip()
        if not detail:
            raise ValueError(t("Hiányzó érték.", "Missing value."))
        self.review(o.patch(kind, old, name, detail, self.scope, desc, role))

    def routine(self, name, rows):
        o, old = self.outline, self.old
        if old:
            s = o.scopes[self.scope]
            declaration = o.lines[s.header : s.code]
        else:
            s = Scope(0, 1, [0, 16, 40, 72], 2, 2)
            declaration = [
                o.local(
                    "Funkció         Azonosító               Típus                           Jelleg",
                    "Description     Identifier              Type                            Nature",
                ),
                "_" * 80,
                "",
            ]
        params, extra, names = [], [], []
        for i, (key, typ, role, arg) in rows:
            origin = self.origins[i] if i is not None else None
            names.append(key)
            if origin:
                fields = [origin.fields[0], key, typ, role] + origin.fields[4:]
                if fields != origin.fields:
                    declaration[origin.row - s.header] = o.variable(s, fields)
            else:
                if any(v.name == key for v in s.variables):
                    raise ValueError(self.t("Foglalt név", "Duplicate name"))
                extra.append(o.variable(s, ["", key, typ, role]))
            params.append(
                dict(
                    index=i,
                    old=origin.name if origin else None,
                    name=key,
                    argument=arg,
                    row=origin.row if origin else None,
                    column=o.lines[origin.row].index(origin.name, s.columns[1]) if origin else 0,
                )
            )
        at = (s.variables[-1].end if s.variables else s.sep + 1) - s.header
        declaration[at:at] = extra
        declaration.append(name + "(" + ", ".join(names) + ")")
        decl = "\n".join(declaration)
        if old:
            body = self.body.toPlainText().rstrip()
            if not body:
                raise ValueError(self.t("Hiányzik az alprogram törzse.", "A routine needs a body."))
            return self.request(
                "pszkod/changeSignature",
                dict(
                    name=name,
                    header=s.header,
                    code=s.code,
                    end=s.end,
                    parameters=params,
                    extra=extra,
                    declaration=decl,
                    body=body,
                ),
            )
        function = self.mode.currentIndex() == 1
        suffix = ("\n" if o.source.endswith("\n") else "\n\n") + decl + "\n"
        source = o.source + suffix + ("return 0\n" if function else "\n")
        source.encode("cp1250")
        if self.dock.commit(self.editor, o.source, source):
            scope = len(o.scopes)
            self.editor.project(self.dock.outline, scope)
            cursor = QTextCursor(
                self.editor.document().findBlockByNumber(self.dock.outline.scopes[scope].code + 1)
            )
            if function:
                cursor.movePosition(QTextCursor.EndOfBlock)
                cursor.movePosition(QTextCursor.Left, QTextCursor.KeepAnchor)
            self.editor.setTextCursor(cursor)
            self.accept()
            self.editor.setFocus()

    def request(self, method, params):
        language = self.window.language
        if not language.ready or language.closed:
            raise ValueError(
                self.t("A nyelvi szolgáltatás nem elérhető.", "Language service unavailable.")
            )
        language._sync()
        version, uri = language.version, language.uri
        params.update(textDocument={"uri": uri}, version=version)
        self.ok.setEnabled(False)

        def reply(result, error):
            if not isValid(self) or not self.isVisible():
                return
            self.ok.setEnabled(True)
            if error or version != language.version or not result:
                self.error.setText(error or self.t("Elavult előnézet.", "Outdated preview."))
                return
            try:
                if method == "textDocument/rename":
                    changes = result["documentChanges"]
                    if len(changes) != 1 or changes[0]["textDocument"] != {
                        "uri": uri,
                        "version": version,
                    }:
                        raise ValueError(self.t("Elavult előnézet.", "Outdated preview."))
                    self.review(apply_edits(self.outline.source, changes[0]["edits"]))
                else:
                    self.review(result["text"])
            except (ValueError, KeyError, IndexError) as exc:
                self.error.setText(str(exc))

        language.protocol.request(method, params, reply)

    def review(self, source):
        source.encode("cp1250")
        if source == self.outline.source or self.dock.review(
            self.editor, self.outline.source, source
        ):
            self.accept()


class Structure(QWidget):
    sourceChanged = Signal(str)

    def __init__(self, window):
        super().__init__(window)
        self.setObjectName("structure")
        self.host = window
        self.editor = None
        layout = QVBoxLayout(self)
        layout.setContentsMargins(5, 5, 5, 5)
        self.filter = QLineEdit()
        self.filter.setObjectName("filter")
        self.filter.setClearButtonEnabled(True)
        self.tree = QTreeWidget()
        self.tree.setColumnCount(2)
        self.tree.header().setSectionResizeMode(0, QHeaderView.ResizeToContents)
        self.tree.setHeaderHidden(False)
        self.tree.header().setMinimumSectionSize(108)
        self.tree.setUniformRowHeights(True)
        self.tree.setIndentation(16)
        self.tree.setRootIsDecorated(True)
        self.filter.setMinimumHeight(28)
        self.tree.itemClicked.connect(self.jump)
        self.tree.itemActivated.connect(lambda *_: self.edit())
        layout.addWidget(self.filter)
        layout.addWidget(self.tree)
        buttons = QHBoxLayout()
        layout.addLayout(buttons)
        self.add, self.change, self.remove = QPushButton(), QPushButton(), QPushButton()
        for b in (self.add, self.change, self.remove):
            buttons.addWidget(b)
        self.menu = QMenu(self.add)
        self.add.setMenu(self.menu)
        self.change.clicked.connect(self.edit)
        self.remove.clicked.connect(self.delete)
        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.setInterval(240)
        self.timer.timeout.connect(self.refresh)
        self.filter.textChanged.connect(self.refresh)
        self.locale = None
        self.refresh()

    def refresh(self):
        w, t = self.host, self.host.t
        if w.editor != self.editor:
            if self.editor is not None:
                try:
                    self.editor.textChanged.disconnect(self.timer.start)
                except RuntimeError:
                    pass
            self.editor = w.editor
            if self.editor is not None:
                self.editor.textChanged.connect(self.timer.start)
        self.timer.stop()
        if self.locale != w.lang:
            self.locale = w.lang
            self.setWindowTitle(t("Szerkezet", "Structure"))
            self.tree.setHeaderLabels([t("Név", "Name"), t("Típus / érték", "Type / value")])
            self.filter.setPlaceholderText(t("Szűrés név szerint", "Filter by name"))
            self.add.setText(t("Új", "New"))
            self.change.setText(t("Módosítás", "Edit"))
            self.remove.setText(t("Törlés", "Delete"))
            self.names = dict(
                variable=t("Változó", "Variable"),
                constant=t("Konstans", "Constant"),
                type=t("Típus", "Type"),
                array=t("Tömb", "Array"),
                record=t("Rekord", "Record"),
                short=t("Rövid sztring", "Short string"),
                file=t("Típusos fájl", "Typed file"),
                routine=t("Alprogram", "Routine"),
            )
            self.menu.clear()
            for kind, title in self.names.items():
                self.menu.addAction(title).triggered.connect(lambda _, k=kind: self.edit(k))
        source = self.editor.document().toRawText().replace("\u2029", "\n") if self.editor else ""
        if (
            self.editor is not None
            and getattr(self.editor, "_outline", None) is not None
            and self.editor._outline.source == source
        ):
            o = self.editor._outline
        else:
            o = Outline(source)
            if self.editor is not None:
                self.editor._outline = o
        self.outline = o
        if self.editor is not None and (
            o.source != getattr(self, "_projected_source", None)
            or self.editor is not getattr(self, "_projected_editor", None)
        ):
            self._projected_source = o.source
            self._projected_editor = self.editor
            self.sourceChanged.emit(o.source)
            self.editor.project(o)
        # Typing in a statement or shifting line numbers does not require
        # clearing and repainting the declaration tree.
        semantic = [(it.kind, it.name, it.detail, it.scope) for it in o.items]
        key = (w.lang, id(self.editor), self.filter.text(), semantic)
        if key == getattr(self, "_tree_key", None):
            self._sync_item_data(o.items)
            self.add.setEnabled(bool(o.scopes) and w.state == "idle")
            return
        self._tree_key = key
        selected = self.selected()
        collapsed = {
            self.tree.topLevelItem(i).text(0)
            for i in range(self.tree.topLevelItemCount())
            if not self.tree.topLevelItem(i).isExpanded()
        }
        self.tree.setUpdatesEnabled(False)
        self.tree.clear()
        groups = [
            t("Konstansok", "Constants"),
            t("Típusok", "Types"),
            t("Főprogram", "Main program"),
        ]
        groups.extend(item.detail for item in o.items if item.kind == "routine")
        roots = [QTreeWidgetItem(self.tree, [label]) for label in groups]
        for root in roots:
            font = root.font(0)
            font.setBold(True)
            root.setFont(0, font)
            root.setFirstColumnSpanned(True)
            root.setSizeHint(0, self.filter.sizeHint())
            root.setExpanded(root.text(0) not in collapsed or bool(self.filter.text()))
        for item in o.items:
            if item.kind == "routine":
                node = roots[item.scope + 2]
            else:
                index = item.scope + 2 if item.kind == "variable" else int(item.kind != "constant")
                title = item.name + "   " + item.detail.split("\n")[0]
                node = QTreeWidgetItem(roots[index], [item.name, item.detail.split("\n")[0]])
                node.setToolTip(1, item.detail)
                node.setHidden(self.filter.text().casefold() not in title.casefold())
            node.setData(0, Qt.UserRole, item)
            if selected and (selected.kind, selected.name, selected.scope) == (
                item.kind,
                item.name,
                item.scope,
            ):
                self.tree.setCurrentItem(node)
        self.tree.setUpdatesEnabled(True)
        self.add.setEnabled(bool(o.scopes) and w.state == "idle")

    def _sync_item_data(self, items):
        cursors = [0] * self.tree.topLevelItemCount()
        for item in items:
            if item.kind == "routine":
                idx = item.scope + 2
                if 0 <= idx < self.tree.topLevelItemCount():
                    self.tree.topLevelItem(idx).setData(0, Qt.UserRole, item)
            else:
                idx = item.scope + 2 if item.kind == "variable" else int(item.kind != "constant")
                if 0 <= idx < self.tree.topLevelItemCount():
                    root = self.tree.topLevelItem(idx)
                    pos = cursors[idx]
                    if pos < root.childCount():
                        root.child(pos).setData(0, Qt.UserRole, item)
                    cursors[idx] = pos + 1

    def selected(self):
        node = self.tree.currentItem()
        return node.data(0, Qt.UserRole) if node else None

    def select_declaration(self, row):
        if self.host.editor.section < 0:
            return False
        self.refresh()
        for i in range(self.tree.topLevelItemCount()):
            group = self.tree.topLevelItem(i)
            for k in range(group.childCount()):
                node = group.child(k)
                item = node.data(0, Qt.UserRole)
                if item and item.row <= row < item.end:
                    if node.isHidden():
                        self.filter.clear()
                        return self.select_declaration(row)
                    self.host.show_side(True)
                    self.host.side.setCurrentWidget(self)
                    group.setExpanded(True)
                    self.tree.setCurrentItem(node)
                    self.tree.scrollToItem(node)
                    self.tree.setFocus()
                    return True
        return False

    def jump(self, node, *_):
        item = node.data(0, Qt.UserRole)
        if self.host.state != "idle" or not self.valid():
            return
        if item and item.kind in ("routine", "variable"):
            self.editor.project(self.outline, item.scope)
        elif node == self.tree.topLevelItem(2):
            self.editor.project(self.outline, 0)

    def valid(self):
        if (
            not self.editor
            or self.editor != self.host.editor
            or self.editor.document().toRawText().replace("\u2029", "\n") != self.outline.source
        ):
            self.refresh()
            self.host.message(self.host.t("Válaszd ki újra a sort.", "Select the row again."))
            return False
        return True

    def editable(self, old):
        if self.host.state != "idle" or self.editor.isReadOnly() or not self.valid():
            return False
        if old and "/*" in "\n".join(self.outline.lines[old.row : old.end]):
            self.host.message(
                self.host.t(
                    "A megjegyzés miatt a forrásban szerkeszd.",
                    "Edit the commented block in source.",
                )
            )
            return False
        return True

    def edit(self, kind=False):
        selected = self.selected()
        old = None if kind else selected
        if not (kind or old) or not self.editable(old):
            return
        try:
            dialog = Designer(self, kind or old.kind, old, selected.scope if selected else 0)
            dialog.exec()
            dialog.deleteLater()
        except (ValueError, KeyError, IndexError):
            self.host.message(
                self.host.t("Ezt a sort a forrásban szerkeszd.", "Edit this row in the source.")
            )

    def delete(self):
        item = self.selected()
        if item and self.editable(item):
            self.review(
                self.editor, self.outline.source, self.outline.replace(item.row, item.end, [])
            )

    def review(self, editor, before, after, preview_only=False):
        t = self.host.t
        preview = QDialog(self)
        preview.setWindowTitle(t("Módosítások előnézete", "Review changes"))
        layout = QVBoxLayout(preview)
        diff = difflib.unified_diff(before.split("\n"), after.split("\n"), n=2, lineterm="")
        box = code_box("\n".join(list(diff)[2:]))
        box.setReadOnly(True)
        layout.addWidget(box)
        layout.addWidget(
            QLabel(
                t(
                    "Ctrl+Z egyben visszavonja a módosítást.",
                    "Ctrl+Z undoes all changes in one step.",
                )
            )
        )
        actions = QDialogButtonBox(QDialogButtonBox.Ok | QDialogButtonBox.Cancel)
        actions.button(QDialogButtonBox.Ok).setText(t("Alkalmaz", "Apply"))
        actions.button(QDialogButtonBox.Cancel).setText(t("Vissza", "Back"))
        actions.accepted.connect(preview.accept)
        actions.rejected.connect(preview.reject)
        layout.addWidget(actions)
        preview.resize(720, 440)
        accepted = preview.exec()
        preview.deleteLater()
        if not accepted:
            return False
        if not self.editable(None) or editor != self.editor or before != self.outline.source:
            self.host.message(t("A forrás megváltozott.", "Source changed."))
            return False
        if preview_only:
            return True
        return self.commit(editor, before, after)

    def commit(self, editor, before, after):
        if not self.editable(None) or editor != self.editor or before != self.outline.source:
            self.host.message(self.host.t("A forrás megváltozott.", "Source changed."))
            return False
        cursor = editor.textCursor()
        cursor.beginEditBlock()
        try:
            if after.startswith(before):
                cursor.movePosition(QTextCursor.End)
                cursor.insertText(after[len(before) :])
            else:
                cursor.select(QTextCursor.Document)
                cursor.insertText(after)
        finally:
            cursor.endEditBlock()
        self.refresh()
        return True


def install(window):
    return Structure(window)
