"""Run via ide/test-x11 ide/test_terminal.py from the project root."""

import os

# Keep test preferences separate from the user's desktop profile.
import tempfile
import time
import unittest

from main import ROOT, Window
from PySide6.QtCore import Qt
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication

_config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = _config.name
app = QApplication.instance() or QApplication([])
app.setQuitOnLastWindowClosed(False)


class TerminalTests(unittest.TestCase):
    def wait(self, check):
        deadline = time.monotonic() + 4
        while not check():
            if time.monotonic() > deadline:
                self.fail(
                    (self.w.state, self.w.terminal.request, self.w.output.toPlainText()[:240])
                )
            QTest.qWait(15)

    def exercise(self, lang):
        self.w = w = Window(ROOT / "target/release/pszkod", lang)
        w.show()
        w.activateWindow()
        try:
            self.wait(lambda: w.language.ready)
            term = w.terminal
            self.assertTrue(w.tabs.isTabVisible(4))
            self.assertFalse(w.needs_input)
            w.editor.insertPlainText(w.t('Ki: "Read: X"', 'Write: "Be: X"') + " /* READKEY() */")
            w.structure.refresh()
            self.assertTrue(w.tabs.isTabVisible(4))
            self.assertFalse(w.needs_input)
            w.editor.document().setModified(False)
            w.actions["bottom"].trigger()
            self.assertTrue(w.bottom.isHidden())
            w.sample("parameters")
            self.assertTrue(w.tabs.isTabVisible(4))
            self.assertTrue(w.needs_input)
            w.inputs.clear()
            w.actions["run"].trigger()
            self.wait(lambda: term.request == "line")
            self.assertTrue(w.bottom.isVisible() and term.reply.isVisible())
            QTest.keyClicks(term.reply, "5")
            QTest.keyClick(term.reply, Qt.Key_Return)
            self.wait(lambda: w.state == "idle")
            self.assertIn("B + 15", w.output.toPlainText())
            w.inputs.setText('"')
            w.actions["terminal"].trigger()
            self.wait(lambda: term.request == "line")
            self.assertFalse(w.actions["terminal"].isEnabled())
            QTest.keyClicks(term.reply, "5")
            QTest.keyClick(term.reply, Qt.Key_Return)
            self.wait(lambda: w.state == "idle")
            self.assertIn("B + 15", w.output.toPlainText())
            w.sample("screen")
            w.actions["terminal"].trigger()
            for key, text in [
                (Qt.Key_Space, "Kezdés" if lang == "hu" else "Press Space"),
                (Qt.Key_A, "Válassz" if lang == "hu" else "Choose"),
                (Qt.Key_F1, "F1:"),
            ]:
                self.wait(lambda: term.request == "key")
                self.assertIn(text, term.display.toPlainText())
                if key == Qt.Key_A:
                    QTest.keyClicks(term.reply, "A")
                else:
                    QTest.keyClick(term.reply, key)
            self.wait(lambda: w.state == "idle")
            self.assertEqual(w.output.toPlainText().strip(), "A F1")
            rows = term.display.toPlainText().splitlines()
            self.assertEqual(len(rows), 40)
            self.assertTrue(all(len(row) == 80 for row in rows))
            self.assertEqual(rows[-1][-1], "*")
            w.tabs.setCurrentWidget(term.display)
            w.documents.setCurrentIndex(0)
            self.assertTrue(w.tabs.isTabVisible(4))
            self.assertFalse(w.needs_input)
            self.assertFalse(term.display.toPlainText())
            w.documents.setCurrentIndex(2)
            self.assertIs(w.tabs.currentWidget(), term.display)
            self.assertEqual(rows, term.display.toPlainText().splitlines())
            self.assertIn("Súgó" if lang == "hu" else "Help", rows[8])
            w.actions["terminal"].trigger()
            self.wait(lambda: term.request == "key")
            QTest.keyClick(term.reply, Qt.Key_F5, Qt.ShiftModifier)
            self.wait(lambda: w.state == "idle")
            self.assertFalse(term.request)
            self.assertTrue(w.actions["terminal"].isEnabled())
            self.assertIsNone(w.snapshot)
        finally:
            w.close()
            w.deleteLater()
            QTest.qWait(40)

    def test_hu(self):
        self.exercise("hu")

    def test_en(self):
        self.exercise("en")


if __name__ == "__main__":
    unittest.main()
