"""Bilingual integration tests for the Qt debugger and Rust DAP process."""

import time
import unittest
from pathlib import Path

from debugger import DebugPanel
from editor import Editor
from PySide6.QtCore import Qt
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication

ROOT = Path(__file__).resolve().parents[1]
app = QApplication.instance() or QApplication([])


class Debugger(unittest.TestCase):
    lang = "hu"

    def setUp(self):
        self.panel = d = DebugPanel(self.lang)
        self.log, self.lines, self.screens = [], [], []
        d.status.connect(self.log.append)
        d.location.connect(self.lines.append)
        d.output.connect(self.log.append)
        d.screen.connect(self.screens.append)
        d.show()
        self.addCleanup(d.close)

    def wait(self, check):
        deadline = time.monotonic() + 5
        while not check():
            if time.monotonic() > deadline:
                self.fail((self.panel.state, self.lines, self.log))
            QTest.qWait(15)

    def start(self, sample, conditions):
        path = ROOT / "examples" / f"{sample}_{self.lang}.txt"
        self.panel.start(ROOT / "target/release/pszkod", path, [], set(conditions), conditions)
        self.wait(lambda: self.panel.frame_id is not None)

    def test_move_condition(self):
        editor = Editor(self.lang)
        editor.setPlainText("a\nb")
        editor.set_condition(2, "X = 1")
        editor.textCursor().insertText("first\n")
        self.assertEqual(editor.conditions(), {3: "X = 1"})
        editor._toggle(3)
        self.assertFalse(editor.conditions())

    def test_inspection(self):
        d = self.panel
        self.start("inspect", {16: "ROWS[201].X = 0", 17: "ROWS[201].X = 42"})
        d.command("continue")
        self.wait(lambda: self.lines[-1] == 17 and d.variables.topLevelItemCount() == 2)
        local, constants = (d.variables.topLevelItem(i) for i in range(2))
        self.wait(lambda: local.childCount() and constants.childCount() == 2)
        d.variables.setCurrentItem(constants.child(0))
        self.assertFalse(d.edit_button.isEnabled())
        scale = next(constants.child(i) for i in range(2) if constants.child(i).text(0) == "SCALE")
        scale.setExpanded(True)
        self.wait(lambda: scale.childCount() == 4)
        d.variables.setCurrentItem(scale.child(3))
        self.assertFalse(d.edit_button.isEnabled())
        rows = local.child(0)
        rows.setExpanded(True)
        self.assertEqual(rows.childCount(), 3)
        tail = rows.child(2)
        tail.setExpanded(True)
        self.wait(lambda: tail.childCount() == 5)
        entry = tail.child(0)
        self.assertEqual(entry.text(0), "[201]")
        entry.setExpanded(True)
        self.wait(lambda: entry.childCount() == 2)
        field = entry.child(0)
        self.assertEqual(field.text(1), "42")
        d.variables.setCurrentItem(field)
        self.assertTrue(d.edit_button.isEnabled())
        d.set_value(field, "43")
        self.wait(lambda: d.variables.currentItem() and d.variables.currentItem().text(1) == "43")
        d.command("continue")
        self.wait(lambda: d.answer.request == "line")
        old = d._prompt_id
        d.command("pause")
        self.wait(lambda: d.state == "paused" and d._prompt_id is None)
        d.command("continue")
        self.wait(lambda: d.answer.request == "line" and d._prompt_id != old)
        QTest.keyClicks(d.answer, "3")
        QTest.keyClick(d.answer, Qt.Key_Return)
        self.wait(lambda: d.state == "idle")
        self.assertIn("49", "".join(self.log))

    def test_keyboard(self):
        d = self.panel
        self.start("screen", {})
        d.command("continue")
        for key in (Qt.Key_Space, "A", Qt.Key_F1):
            self.wait(lambda: d.answer.request == "key")
            if isinstance(key, str):
                QTest.keyClicks(d.answer, key)
            else:
                QTest.keyClick(d.answer, key)
        self.wait(lambda: d.state == "idle")
        self.assertIn("A F1", "".join(self.log))
        self.assertIn("*", self.screens[-1]["text"])


class English(Debugger):
    lang = "en"


if __name__ == "__main__":
    unittest.main(verbosity=2)
