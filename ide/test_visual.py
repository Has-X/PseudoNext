"""Real Qt Widgets/DAP rendering regressions. Use ide/test-x11 ide/test_visual.py."""

import os
import statistics
import tempfile
import time
import unittest

from editor import contrast
from main import ROOT, Window
from PySide6.QtCore import QEvent, QObject, Qt
from PySide6.QtGui import QColor, QPalette
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication, QPlainTextEdit
from workspace import apply_theme

_config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = _config.name
app = QApplication.instance() or QApplication([])
app.setQuitOnLastWindowClosed(False)


class PaintProbe(QObject):
    def __init__(self, view):
        super().__init__(view)
        self.t = None
        self.samples = []
        view.installEventFilter(self)

    def eventFilter(self, obj, event):
        if event.type() == QEvent.Paint and self.t is not None:
            self.samples.append((time.perf_counter() - self.t) * 1000)
            self.t = None
        return False


class VisualTest(unittest.TestCase):
    lang = "hu"

    def setUp(self):
        w = self.w = Window(ROOT / "target/release/pszkod", self.lang)
        w.settings.clear()
        w.sample("debug")
        w.close_tab(0)
        w.show()
        w.activateWindow()
        w.editor.setFocus()
        self.wait(lambda: w.language.ready and w.editor.isVisible())
        self.addCleanup(self.cleanup_window)

    def cleanup_window(self):
        w = self.w
        w.stop()
        for i in range(w.documents.count()):
            w.documents.widget(i).document().setModified(False)
        w.close()
        w.settings.clear()
        w.deleteLater()
        QTest.qWait(20)

    def wait(self, check):
        deadline = time.monotonic() + 4
        while not check():
            self.assertLess(time.monotonic(), deadline)
            QTest.qWait(2)

    def capture(self, name):
        if os.getenv("PSZKOD_CAPTURE"):
            folder = ROOT / ("docs" if name == "compact" else "target/qt-frames")
            folder.mkdir(exist_ok=True)
            self.assertTrue(self.w.grab().save(str(folder / f"qt-{name}-{self.lang}.png")))

    def test_contrast(self):
        editor = self.w.editor
        for theme in (1, 2, 0):
            apply_theme(theme)
            if theme == 0:
                # A local, synthetic high-contrast palette, not a desktop change.
                test = QPalette(app.palette())
                test.setColor(QPalette.Base, QColor("#000000"))
                test.setColor(QPalette.Text, QColor("#ffffff"))
                test.setColor(QPalette.Highlight, QColor("#ffff00"))
                editor.setPalette(test)
            QTest.qWait(20)
            p, s = editor.palette(), editor.syntax
            colors = [v.foreground().color() for v in s.styles.values()] + [p.color(QPalette.Text)]
            ratio = min(contrast(c, bg) for c in colors for bg in s.fills)
            gutter, selected, quiet, arrow, stop = s.gutter_colors
            labels = min(contrast(gutter, c) for c in (selected, quiet, arrow))
            markers = min(contrast(gutter, c) for c in (arrow, stop))
            self.assertGreaterEqual(min(ratio, labels), 4.5)
            self.assertGreaterEqual(markers, 3.0)
            ui = app.palette()
            controls = min(
                contrast(ui.color(role), ui.color(bg))
                for role, bg in (
                    (QPalette.Text, QPalette.Base),
                    (QPalette.WindowText, QPalette.Window),
                    (QPalette.ButtonText, QPalette.Button),
                    (QPalette.PlaceholderText, QPalette.Base),
                    (QPalette.HighlightedText, QPalette.Highlight),
                )
            )
            self.assertGreaterEqual(controls, 4.5)
            print(
                f"{self.lang} theme={theme} syntax={ratio:.2f} gutter={labels:.2f} markers={markers:.2f} controls={controls:.2f}"
            )

    def test_layout_step(self):
        w = self.w
        w.resize(800, 570)
        w.side.setCurrentWidget(w.point_page)
        QTest.qWait(50)
        self.assertEqual(w.side.tabText(2), w.t("Töréspontok", "Breakpoints"))
        self.assertTrue(w.no_points.isVisible())
        self.assertTrue(w.tabs.isTabVisible(4))
        self.assertIn("F9", w.no_points.text())
        w.settings.setValue(w.pref("theme"), 2)
        w.apply_layout()
        w.editor.set_condition(6, "SCORE = 10")
        self.assertFalse(w.no_points.isVisible())
        self.assertTrue(w.points.isVisible())
        w.actions["debug"].trigger()
        d = w.debug
        self.wait(lambda: d.variables.topLevelItemCount() and w.editor._execution == 5)
        self.assertEqual(
            d.variables.viewport().palette().base().color(), w.editor.palette().base().color()
        )
        score = d.variables.topLevelItem(0)
        d.variables.setCurrentItem(score)
        resets = []
        d.variables.model().modelReset.connect(lambda: resets.append("reset"))
        d.variables.model().rowsRemoved.connect(lambda *_: resets.append("remove"))
        self.capture("step-before")
        QTest.keyClick(w.editor, Qt.Key_F10)
        self.wait(lambda: w.editor._execution == 6 and d.variables.topLevelItem(0).text(1) == "10")
        self.assertIs(d.variables.currentItem(), score)
        self.assertEqual(resets, [])
        self.capture("compact")
        for width in (740, 860, 1100, 900, 1080):
            w.resize(width, 565)
            QTest.qWait(30)
            self.assertEqual(w.width(), width)
            self.assertFalse(w.structure.isVisible())
            self.assertTrue(w.section.isVisible())
            self.assertGreaterEqual(w.editor.viewport().width(), 285)
            self.assertGreaterEqual(w.side.width(), 280)
            self.assertTrue(w.toolbar.widgetForAction(w.actions["settings"]).isVisible(), width)
            self.assertTrue(w.toolbar.widgetForAction(w.actions["help"]).isVisible(), width)
            self.assertTrue(w.debug.variables.isVisible())
            self.assertTrue(w.editor.gutter.isVisible())
            self.capture(f"resize-{width}")
        w.resize(760, 550)
        QTest.qWait(20)
        self.assertFalse(w.structure.isVisible())
        QTest.keyClick(w.editor, Qt.Key_B, Qt.ControlModifier)
        self.wait(lambda: not w.side.isVisible())
        QTest.keyClick(w.editor, Qt.Key_B, Qt.ControlModifier)
        self.wait(lambda: w.side.isVisible() and not w.structure.isVisible())
        print(self.lang, "F10 resets", len(resets), "scale", w.devicePixelRatio())

    def test_typing(self):
        w = self.w
        for count in (12, 3000):
            w.replace(w.editor.toPlainText().split("SCORE <-")[0] + "SCORE <- 10\n" * count)
            e = w.editor
            e.goto(5, 12)
            e.setFocus()
            QTest.qWait(75)
            first = w.structure.tree.topLevelItem(2)
            probe = PaintProbe(e.viewport())
            for i in range(24):
                probe.t = time.perf_counter()
                QTest.keyClick(e, Qt.Key_Backspace if i % 2 else Qt.Key_1)
                self.wait(lambda: probe.t is None)
                if i in (0, 6, 12, 18):
                    self.capture(f"type-{count}-{i}")
            self.assertEqual(len(probe.samples), 24)
            print(
                f"{self.lang} lines={count} key→paint-event ms median={statistics.median(probe.samples):.2f} max={max(probe.samples):.2f}"
            )
            QTest.keyClicks(e, " /* typing burst */")
            QTest.qWait(300)
            self.assertIs(first, w.structure.tree.topLevelItem(2))
            self.assertTrue(e.hasFocus())
            font = e.font()
            font.setPointSize(21)
            e.setFont(font)
            e.setLineWrapMode(QPlainTextEdit.WidgetWidth)
            e.insertPlainText(" /* " + "x" * 100 + " */")
            QTest.qWait(60)
            e.goto(5)
            self.assertGreater(e.textCursor().block().layout().lineCount(), 1)
            row = next(info for info in e.gutter.rows() if info[0] == 5)
            self.assertLess(abs(row[1] - e.cursorRect().top()), 3)
            for i, line in enumerate((5, count // 2 + 5, count + 4)):
                e.goto(line)
                QTest.qWait(24)
                self.assertIn(line, [r[0] for r in e.gutter.rows()])
                self.capture(f"scroll-{count}-{i}")


class English(VisualTest):
    lang = "en"


if __name__ == "__main__":
    unittest.main(verbosity=2)
