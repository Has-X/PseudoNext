"""PszKod source editor. Public line numbers start at one, LSP positions at zero."""

import re

from PySide6.QtCore import QEvent, QPointF, QRectF, Qt, Signal
from PySide6.QtGui import (
    QColor,
    QFont,
    QFontDatabase,
    QKeySequence,
    QPainter,
    QPalette,
    QPolygonF,
    QSyntaxHighlighter,
    QTextCharFormat,
    QTextCursor,
    QTextFormat,
)
from PySide6.QtWidgets import QInputDialog, QPlainTextEdit, QTextEdit, QWidget

KEYWORDS = set(
    """
if else while do repeat until for return AND OR NOT DIV MOD IN
Constant Type Read Write true false Konstans Típus Be Ki igaz hamis
Funkció Azonosító Jelleg Description Identifier Nature
""".split()
)
TYPES = set(
    """
Integer Float Character Logical String Record One Two dimensional array set
Textfile Typed file element type Egész Valós Karakter Logikai Sztring Rekord
Egydimenziós Kétdimenziós tömb Egészhalmaz Karakterhalmaz Szövegfájl Típusos fájl
""".split()
)
BUILTINS = set(
    """
ABS EXP LOG SIN COS SQR SQRT RANDOM POW ASC CHR STR VAL INT ROUND LENGTH COPY POS
VSTR JOBBTOLT JOBBTOLTCH BALTOLT BALTOLTCH JELBE BILLBE MERET TIPUS SZAM FAJLVAN
FAJLVEGE FAJLMERET POZICIO NYIT ZAR POZICIONAL IR KIIRAS KARSZIN KEPTORLES INVERZIR
NORMALIR VARAKOZAS FSTR RFILL RFILLCH LFILL LFILLCH READCHAR READKEY SIZE TYPE ISNUM
FILEEXISTS EOF FILESIZE POSITION OPEN CLOSE SEEK PRINTXY PRINTXYMC COLOR CLRSCR
INVERSE NORMAL WAIT RANDOMSEED
""".split()
)
TOKEN = re.compile(
    r"""(?P<comment>/\*)|(?P<string>"[^"]*"?|'[^']*'?)"""
    r"|(?P<number>#[0-9]+|[0-9]+(?:\.(?!\.)[0-9]*)?(?:E[+-]?[0-9]+)?)"
    r"|(?P<word>[^\W\d_]\w*)|(?P<operator><-|<>|<=|>=|//|\*\*|\.\.|[+*/%=<>-])"
)


def blend(a, b, weight):
    return QColor.fromRgbF(
        *(x + (y - x) * weight for x, y in zip(a.getRgbF()[:3], b.getRgbF()[:3]))
    )


def luminance(color):
    def linear(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return sum(k * linear(c) for k, c in zip((0.2126, 0.7152, 0.0722), color.getRgbF()))


def contrast(a, b):
    lo, hi = sorted((luminance(a), luminance(b)))
    return (hi + 0.05) / (lo + 0.05)


def readable(palette, color, backgrounds=None, minimum=4.5):
    """Measure the actual fill, including the current and stopped line tints."""
    backgrounds = backgrounds or (palette.color(QPalette.Base),)
    targets = [palette.color(QPalette.Text), QColor("black"), QColor("white")]

    def score(fg):
        return min(contrast(fg, bg) for bg in backgrounds)

    for target in targets:
        if score(target) >= minimum:
            for i in range(21):
                candidate = blend(color, target, i / 20)
                if score(candidate) >= minimum:
                    return candidate
    return max(targets, key=score)


def line_fills(palette):
    base = palette.color(QPalette.Base)
    text = palette.color(QPalette.Text)

    def tint(color, weight):
        shaded = blend(base, color, weight)
        return shaded if contrast(text, shaded) >= 4.5 else base

    return (base, tint(palette.color(QPalette.Highlight), 0.08), tint(QColor("#e6aa18"), 0.17))


class Syntax(QSyntaxHighlighter):
    def __init__(self, editor):
        self.styles = {}
        super().__init__(editor.document())
        self.recolor(editor.palette())

    def recolor(self, palette):
        accent = palette.color(QPalette.Highlight)
        dark = palette.base().color().lightness() < 128
        self.fills = line_fills(palette)
        base = self.fills[0]
        text = palette.color(QPalette.Text)
        gutter = blend(base, text, 0.04)
        self.gutter_colors = (
            gutter,
            readable(palette, text, (gutter,)),
            readable(palette, palette.color(QPalette.PlaceholderText), (gutter,)),
            readable(palette, accent, (gutter,)),
            readable(palette, QColor("#e53945"), (gutter,), 3.0),
        )
        for name, color in {
            "keyword": accent,
            "operator": QColor("#f0a3b8" if dark else "#ad365c"),
            "type": QColor("#c9a7f4" if dark else "#7547a0"),
            "builtin": QColor("#158b97"),
            "string": QColor("#8ad5a3" if dark else "#207642"),
            "number": QColor("#ffba74" if dark else "#9c521b"),
            "comment": palette.color(QPalette.PlaceholderText),
        }.items():
            style = QTextCharFormat()
            style.setForeground(readable(palette, color, self.fills))
            if name in ("keyword", "type"):
                style.setFontWeight(QFont.Weight.DemiBold)
            style.setFontItalic(name == "comment")
            self.styles[name] = style
        self.rehighlight()

    def highlightBlock(self, text):
        # Qt counts UTF-16 code units, including for pasted text outside CP1250.
        if text.isascii():
            offsets = None
        else:
            offsets = [0]
            for c in text:
                offsets.append(offsets[-1] + (2 if ord(c) > 0xFFFF else 1))
        self.setCurrentBlockState(0)
        inside = self.previousBlockState() == 1
        i = 0
        while i < len(text) or inside:
            if inside:
                start, kind = i, "comment"
            else:
                token = TOKEN.search(text, i)
                if token is None:
                    break
                start, i, kind = token.start(), token.end(), token.lastgroup
                if kind == "word":
                    name = token.group()
                    if name in KEYWORDS:
                        kind = "keyword"
                    elif name in TYPES:
                        kind = "type"
                    elif name in BUILTINS:
                        kind = "builtin"
                    else:
                        continue
            if kind == "comment":
                close = text.find("*/", i)
                if close == -1:
                    self.setCurrentBlockState(1)
                    if offsets is None:
                        self.setFormat(start, len(text) - start, self.styles[kind])
                    else:
                        self.setFormat(
                            offsets[start], offsets[-1] - offsets[start], self.styles[kind]
                        )
                    return
                i, inside = close + 2, False
            if offsets is None:
                self.setFormat(start, i - start, self.styles[kind])
            else:
                self.setFormat(offsets[start], offsets[i] - offsets[start], self.styles[kind])


class Gutter(QWidget):
    def __init__(self, editor, lang):
        super().__init__(editor)
        self.editor = editor
        self.setCursor(Qt.PointingHandCursor)
        self.setToolTip(
            "Jobb kattintással feltételt állíthatsz be."
            if lang == "hu"
            else "Right-click to set a condition."
        )

    def rows(self):
        block = self.editor.firstVisibleBlock()
        while block.isValid():
            area = self.editor.blockBoundingGeometry(block).translated(self.editor.contentOffset())
            if area.top() >= self.height():
                break
            if block.isVisible() and area.bottom() > 0:
                yield (
                    block.blockNumber() + 1,
                    area.top(),
                    min(area.height(), self.fontMetrics().height()),
                )
            block = block.next()

    def mousePressEvent(self, event):
        if event.button() in (Qt.LeftButton, Qt.RightButton):
            for line, y, height in self.rows():
                if y <= event.position().y() < y + height:
                    if event.button() == Qt.RightButton:
                        self.editor.edit_condition(line)
                    else:
                        self.editor._toggle(line)
                    return
        super().mousePressEvent(event)

    def mouseReleaseEvent(self, event):
        if event.button() == Qt.LeftButton:
            event.accept()
        else:
            super().mouseReleaseEvent(event)

    def paintEvent(self, event):
        bg, text, quiet, accent, red = self.editor.syntax.gutter_colors
        selected = self.editor.textCursor().blockNumber() + 1
        stops = self.editor.breakpoints()
        conditions = self.editor.conditions()
        with QPainter(self) as p:
            p.fillRect(event.rect(), bg)
            p.setRenderHint(QPainter.Antialiasing)
            p.setPen(blend(bg, text, 0.16))
            p.drawLine(self.width() - 1, 0, self.width() - 1, self.height())
            for line, top, height in self.rows():
                running = line == self.editor._execution
                p.setPen(accent if running else text if line == selected else quiet)
                p.drawText(
                    QRectF(0, top, self.width() - 9, height),
                    Qt.AlignVCenter | Qt.AlignRight,
                    str(self.editor.display_line(line)),
                )
                y = top + height / 2
                r = height * 0.27
                p.setPen(Qt.NoPen)
                if line in stops:
                    p.setBrush(red)
                    x = 1.5 * r + 2
                    if line in conditions:
                        p.drawPolygon(
                            QPolygonF(
                                [
                                    QPointF(x - r, y),
                                    QPointF(x, y - r),
                                    QPointF(x + r, y),
                                    QPointF(x, y + r),
                                ]
                            )
                        )
                    else:
                        p.drawEllipse(QPointF(x, y), r, r)
                if running:
                    x = 4.5 * r + 2
                    p.setBrush(accent)
                    p.drawPolygon(
                        QPolygonF([QPointF(x - r, y - r), QPointF(x + r, y), QPointF(x - r, y + r)])
                    )


class Editor(QPlainTextEdit):
    breakpointsChanged = Signal(object)
    sectionChanged = Signal()
    tab_size = 2

    def __init__(self, lang: str, parent=None):
        super().__init__(parent)
        self._execution = 0
        self.section = 0
        self.regions = []
        self._limiting = False
        self._visible = None
        self.setAcceptDrops(False)
        self.selectionChanged.connect(self._limit)
        self.cursorPositionChanged.connect(self._limit)
        self.lang = lang
        self._marks = {}
        self._conditions = {}
        self._diagnostics = []
        self._selection_key = None
        font = QFontDatabase.systemFont(QFontDatabase.FixedFont)
        font.setPointSizeF(max(10.5, font.pointSizeF()))
        self.setFont(font)
        self.setLineWrapMode(QPlainTextEdit.NoWrap)
        self.document().setDocumentMargin(8)
        self.setAccessibleName("Forráskód" if lang == "hu" else "Source code")
        self.gutter = Gutter(self, lang)
        self.syntax = Syntax(self)
        self.blockCountChanged.connect(self._layout)
        self.updateRequest.connect(self._scroll)
        self.cursorPositionChanged.connect(self._highlight)
        self.document().contentsChange.connect(self._track)
        self._layout()
        self._highlight()

    def project(self, outline, index=None):
        """Keep the original document, undo stack, and physical LSP/DAP offsets."""
        doc = self.document()
        regions = []
        for n, scope in enumerate(outline.scopes):
            # Leave comments and blank lines attached to the program. Only the
            # fixed-width declaration table and optional spacer are folded.
            first = scope.variables[-1].end if scope.variables else scope.sep + 1
            end = outline.scopes[n + 1].header if n + 1 < len(outline.scopes) else doc.blockCount()
            if (
                first + 1 < end
                and not outline.lines[first].strip()
                and not (self._visible and self._visible[0] == first)
            ):
                first += 1
            if first >= end:
                regions = []
                break
            regions.append(
                (first, end, outline.lines[scope.code].strip() if n and scope.code < end else "")
            )
        if regions != self.regions or (index is not None and index != self.section):
            self.regions = regions
            self._show(self.section if index is None else index)

    def _show(self, index):
        index = min(index, len(self.regions) - 1)
        self.section = index
        doc = self.document()
        first, end = self.regions[index][:2] if index >= 0 else (0, doc.blockCount())
        self._visible = (first, end) if index >= 0 else None
        self.sectionChanged.emit()
        changed = False
        block = doc.begin()
        while block.isValid():
            visible = first <= block.blockNumber() < end
            if block.isVisible() != visible:
                block.setVisible(visible)
                block.setLineCount(int(visible))
                changed = True
            block = block.next()
        if changed:
            doc.markContentsDirty(0, doc.characterCount())
            doc.documentLayout().requestUpdate()
            self.viewport().update()
            self.gutter.update()
        if not first <= self.textCursor().blockNumber() < end:
            self.setTextCursor(QTextCursor(doc.findBlockByNumber(first)))
        elif self._visible:
            self._limit()
        if changed:
            self.ensureCursorVisible()

    def display_line(self, physical):
        if self._visible and self._visible[0] < physical <= self._visible[1]:
            return physical - self._visible[0]
        return physical

    def bounds(self):
        doc = self.document()
        if self._visible is None:
            return 0, doc.characterCount() - 1
        first, end = self._visible
        a = doc.findBlockByNumber(first)
        b = doc.findBlockByNumber(end - 1)
        return a.position(), b.position() + b.length() - 1

    def _limit(self):
        # Native selection actions (drag, context menu, keyboard) can reach
        # invisible Qt blocks. Never expose a hidden range to replacement.
        if self._limiting or self._visible is None:
            return
        a, b = self.bounds()
        c = self.textCursor()
        if a < 0 or b < a or a <= c.selectionStart() <= c.selectionEnd() <= b:
            return
        self._limiting = True
        try:
            anchor, pos = c.anchor(), c.position()
            c.setPosition(max(a, min(b, anchor)))
            c.setPosition(max(a, min(b, pos)), QTextCursor.KeepAnchor)
            self.setTextCursor(c)
        finally:
            self._limiting = False

    def selectAll(self):
        a, b = self.bounds()
        c = self.textCursor()
        c.setPosition(a)
        c.setPosition(b, QTextCursor.KeepAnchor)
        self.setTextCursor(c)

    def reveal(self, cursor):
        if self.section >= 0 and not cursor.block().isVisible():
            row = cursor.blockNumber()
            self._show(next((i for i, (a, b, _) in enumerate(self.regions) if a <= row < b), -1))
        self.setTextCursor(cursor)
        self.ensureCursorVisible()

    def setPlainText(self, text):
        self._visible = None
        self.regions = []
        self._selection_key = None
        super().setPlainText(text)

    def _layout(self):
        fm = self.fontMetrics()
        width = (
            14 + 2 * fm.height() + max(2, len(str(self.blockCount()))) * fm.horizontalAdvance("9")
        )
        self.setTabStopDistance(self.tab_size * fm.horizontalAdvance(" "))
        self.setViewportMargins(width, 10, 0, 0)
        view = self.viewport().geometry()
        self.gutter.setGeometry(view.left() - width, view.top(), width, view.height())
        self.gutter.update()

    def changeEvent(self, event):
        super().changeEvent(event)
        if hasattr(self, "syntax"):
            if event.type() == QEvent.PaletteChange:
                self.syntax.recolor(self.palette())
                self._highlight()
            elif event.type() == QEvent.FontChange:
                self._layout()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if hasattr(self, "gutter"):
            self._layout()

    def _scroll(self, rect, dy):
        if dy:
            self.gutter.scroll(0, dy)
        else:
            self.gutter.update(0, rect.y(), self.gutter.width(), rect.height())

    def breakpoints(self) -> set[int]:
        return set(self._marks)

    def conditions(self) -> dict[int, str]:
        return self._conditions.copy()

    def edit_condition(self, line=None):
        if line is None or isinstance(line, bool):
            line = self.textCursor().blockNumber() + 1
        hu = self.lang == "hu"
        number = self.display_line(line)
        title = f"Töréspont ({number}. sor)" if hu else f"Breakpoint (line {number})"
        label = (
            "Feltétel (üresen mindig megáll)" if hu else "Condition (leave blank to always stop)"
        )
        value, ok = QInputDialog.getText(self, title, label, text=self._conditions.get(line, ""))
        if ok:
            self.set_condition(line, value)

    def set_condition(self, line, value):
        if not 1 <= line <= self.blockCount():
            return
        if value.strip():
            self._conditions[line] = value.strip()
        else:
            self._conditions.pop(line, None)
        if line in self._marks:
            self._notify()
        else:
            self._toggle(line)

    def _track(self, position, removed, added):
        if self._visible is not None and (added or removed):
            first, end = self._visible
            change = self.document().blockCount() - self.regions[-1][1]
            if change:
                self.regions = [
                    (
                        a + (change if i > self.section else 0),
                        b + (change if i >= self.section else 0),
                        name,
                    )
                    for i, (a, b, name) in enumerate(self.regions)
                ]
                if end + change > first:
                    self._visible = (first, end + change)
                else:
                    self._show(-1)
        # QTextCursor anchors follow their code when earlier lines are edited.
        if self._marks and (removed or added):
            moved = {c.blockNumber() + 1: n for n, c in self._marks.items() if not c.isNull()}
            if any(k != n for k, n in moved.items()) or len(moved) != len(self._marks):
                self._conditions = {
                    k: self._conditions[n] for k, n in moved.items() if n in self._conditions
                }
                self._marks = {k: self._marks[n] for k, n in moved.items()}
                self._notify()

    def _notify(self):
        self.gutter.update()
        self.breakpointsChanged.emit(self.breakpoints())

    def reset_breakpoints(self):
        if self._marks:
            self._marks.clear()
            self._conditions.clear()
            self._notify()

    def _toggle(self, line):
        if line in self._marks:
            del self._marks[line]
            self._conditions.pop(line, None)
        else:
            block = self.document().findBlockByNumber(line - 1)
            if not block.isValid():
                return
            cursor = QTextCursor(block)
            cursor.setPosition(block.position() + len(block.text()) - len(block.text().lstrip(" ")))
            self._marks[line] = cursor
        self._notify()

    def toggle_breakpoint(self):
        self._toggle(self.textCursor().blockNumber() + 1)

    def goto(self, line: int, column: int = 1):
        block = self.document().findBlockByNumber(max(0, min(line - 1, self.blockCount() - 1)))
        cursor = QTextCursor(block)
        cursor.setPosition(block.position() + max(0, min(column - 1, block.length() - 1)))
        self.reveal(cursor)

    def set_execution_line(self, line: int):
        self._execution = line if 1 <= line <= self.blockCount() else 0
        if self._execution:
            self.goto(self._execution)
        self._highlight()

    def set_diagnostics(self, items: list):
        if items != self._diagnostics:
            self._diagnostics = list(items)
            self._selection_key = None
            self._highlight()

    def _position(self, location):
        doc = self.document()
        block = doc.findBlockByNumber(location.get("line", 0))
        if not block.isValid():
            return doc.characterCount() - 1
        return block.position() + max(0, min(location.get("character", 0), block.length() - 1))

    def _highlight(self):
        palette = self.palette()
        current = self.textCursor().blockNumber() + 1
        # A keystroke inside a line does not change the full-width highlight.
        # Avoid reapplying every diagnostic and invalidating the entire gutter.
        key = (current, self._execution, palette.cacheKey(), self.blockCount())
        if key == self._selection_key:
            return
        self._selection_key = key
        accent = palette.color(QPalette.Highlight)
        selections = []
        for line, color in (
            (current, self.syntax.fills[1]),
            (self._execution, self.syntax.fills[2]),
        ):
            if line:
                block = self.document().findBlockByNumber(line - 1)
                if not block.isValid():
                    continue
                sel = QTextEdit.ExtraSelection()
                sel.cursor = QTextCursor(block)
                sel.format.setProperty(QTextFormat.FullWidthSelection, True)
                sel.format.setBackground(color)
                selections.append(sel)
        for item in self._diagnostics:
            span = item.get("range", {})
            start = self._position(span.get("start", {}))
            end = self._position(span.get("end", {}))
            cursor = QTextCursor(self.document())
            cursor.setPosition(start)
            if end > start:
                cursor.setPosition(end, QTextCursor.KeepAnchor)
            elif cursor.atBlockEnd():
                cursor.movePosition(QTextCursor.PreviousCharacter, QTextCursor.KeepAnchor)
            else:
                cursor.movePosition(QTextCursor.NextCharacter, QTextCursor.KeepAnchor)
            sel = QTextEdit.ExtraSelection()
            sel.cursor = cursor
            color = {1: QColor("#e53945"), 2: QColor("#dc8500")}.get(
                item.get("severity", 1), accent
            )
            sel.format.setUnderlineColor(readable(palette, color, self.syntax.fills, 3.0))
            sel.format.setUnderlineStyle(QTextCharFormat.WaveUnderline)
            sel.format.setToolTip(item.get("message", ""))
            selections.append(sel)
        self.setExtraSelections(selections)
        self.gutter.update()

    def keyPressEvent(self, event):
        if self._visible is not None:
            c = self.textCursor()
            a, b = self.bounds()
            if event.matches(QKeySequence.SelectAll):
                return self.selectAll()
            if event.matches(QKeySequence.DeleteCompleteLine):
                if not self.isReadOnly():
                    c.movePosition(QTextCursor.StartOfBlock)
                    start = c.position()
                    c.movePosition(QTextCursor.EndOfBlock, QTextCursor.KeepAnchor)
                    if c.position() < b:
                        c.movePosition(QTextCursor.NextCharacter, QTextCursor.KeepAnchor)
                    elif start > a:
                        end = c.position()
                        c.setPosition(start - 1)
                        c.setPosition(end, QTextCursor.KeepAnchor)
                    c.removeSelectedText()
                return
            if not c.hasSelection():
                if event.key() == Qt.Key_Backspace and c.position() <= a:
                    return
                if event.key() == Qt.Key_Delete and c.position() >= b:
                    return
                if event.modifiers() & Qt.ControlModifier and event.key() in (
                    Qt.Key_Backspace,
                    Qt.Key_Delete,
                ):
                    c.movePosition(
                        QTextCursor.PreviousWord
                        if event.key() == Qt.Key_Backspace
                        else QTextCursor.NextWord,
                        QTextCursor.KeepAnchor,
                    )
                    if c.selectionStart() < a or c.selectionEnd() > b:
                        return
        if self.isReadOnly() or event.modifiers() & (
            Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier
        ):
            return super().keyPressEvent(event)
        cursor = self.textCursor()
        if event.key() in (Qt.Key_Return, Qt.Key_Enter):
            block = self.document().findBlock(cursor.selectionStart())
            indent = len(block.text()) - len(block.text().lstrip(" "))
            indent = min(indent, cursor.selectionStart() - block.position())
            cursor.insertText("\n" + " " * indent)
        elif event.key() == Qt.Key_Tab:
            if cursor.hasSelection():
                doc = self.document()
                start = doc.findBlock(cursor.selectionStart())
                end = doc.findBlock(cursor.selectionEnd() - 1)
                cursor.beginEditBlock()
                block = start
                while block.isValid() and block.blockNumber() <= end.blockNumber():
                    QTextCursor(block).insertText(" " * self.tab_size)
                    block = block.next()
                cursor.endEditBlock()
                cursor.setPosition(start.position())
                cursor.setPosition(end.position() + end.length() - 1, QTextCursor.KeepAnchor)
            else:
                cursor.insertText(" " * (self.tab_size - cursor.positionInBlock() % self.tab_size))
        else:
            return super().keyPressEvent(event)
        self.setTextCursor(cursor)
        self.ensureCursorVisible()
