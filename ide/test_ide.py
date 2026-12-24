"""Qt end-to-end checks using the actual CLI, LSP and DAP processes."""

import os

# Keep test preferences separate from the user's desktop profile.
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

from main import ROOT, Window
from PySide6.QtCore import Qt, QTimer
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication, QInputDialog, QMessageBox, QToolBar

_config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = _config.name
app = QApplication([])
app.setQuitOnLastWindowClosed(False)


class Hungarian(unittest.TestCase):
    lang = "hu"
    label = "Összesen"

    def setUp(self):
        self.w = w = Window(ROOT / "target/release/pszkod", self.lang)
        w.sample("debug")
        w.close_tab(0)
        self.addCleanup(self.close_window)
        w.show()
        w.activateWindow()
        w.editor.setFocus()
        self.wait(lambda: w.language.ready and w.isVisible())

    def close_window(self):
        self.w.editor.document().setModified(False)
        self.w.close()
        self.w.deleteLater()
        QTest.qWait(40)

    def wait(self, check):
        deadline = time.monotonic() + 4
        while not check():
            if time.monotonic() > deadline:
                w = self.w
                self.fail(
                    (
                        w.state,
                        w.editor._execution,
                        w.statusBar().currentMessage(),
                        w.output.toPlainText()[:120],
                    )
                )
            QTest.qWait(15)

    def click(self, name):
        action = self.w.actions[name]
        self.assertTrue(action.isEnabled(), name)
        button = self.w.findChild(QToolBar).widgetForAction(action)
        QTest.mouseClick(button, Qt.LeftButton)

    def run_example(self):
        self.click("run")
        self.wait(lambda: self.w.state == "idle")
        return self.w.output.toPlainText()

    def test_examples(self):
        w = self.w
        self.assertEqual(self.run_example(), f"{self.label} 16\n")
        w.sample("parameters")
        w.inputs.setText("5")
        self.assertIn("B + 15", self.run_example())
        w.sample("files")
        self.assertIn("3 4 5", self.run_example())
        w.sample("structures")
        self.assertIn("3 6 8", self.run_example())
        w.sample("screen")
        self.run_example()
        self.assertIs(w.tabs.currentWidget(), w.terminal.display)
        self.assertEqual(w.terminal.display.toPlainText().splitlines()[-1], " " * 79 + "*")
        w.new()
        w.editor.insertPlainText(w.t('Ki: "Szia!"', 'Write: "Hello!"'))
        self.assertEqual(self.run_example().strip(), "Szia!" if self.lang == "hu" else "Hello!")

    def test_snapshot_save(self):
        w = self.w
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "példa 1.txt"
            data = w.encoded()
            path.write_bytes(data)
            self.assertTrue(w.load(path))
            w.editor.setPlainText(w.editor.toPlainText().replace("10", "12"))
            w.editor.document().setModified(True)
            self.assertEqual(self.run_example(), f"{self.label} 18\n")
            self.assertTrue(w.editor.document().isModified())
            self.assertEqual(path.read_bytes(), data)
            QTest.keyClick(w.editor, Qt.Key_S, Qt.ControlModifier)
            self.assertEqual(path.read_bytes(), data.replace(b"10", b"12"))
            w.editor.appendPlainText("😀")
            with patch.object(QMessageBox, "warning") as warn:
                self.assertFalse(w.save())
                warn.assert_called_once()
            self.assertEqual(path.read_bytes(), data.replace(b"10", b"12"))

    def test_assistance(self):
        w = self.w
        e = w.editor
        e.goto(6, 7)
        w.actions["signatureHelp"].trigger()
        self.wait(lambda: "BONUS" in w.statusBar().currentMessage())
        e.goto(6, 10)
        w.actions["completion"].trigger()
        popup = w.language.completer.popup()
        self.wait(lambda: popup.isVisible())
        self.assertIn("SCORE", w.language._model.stringList())
        model = w.language.completer.completionModel()
        popup.setCurrentIndex(model.index(w.language._model.stringList().index("SCORE"), 0))
        QTest.keyClick(e, Qt.Key_Return)
        self.assertEqual(e.toPlainText().splitlines()[5], "BONUS(SCORE)")
        self.wait(lambda: not popup.isVisible())

    def test_run_error(self):
        w = self.w
        e = w.editor
        e.setPlainText(e.toPlainText().replace("SCORE <- 10", "SCORE <- 1 DIV 0"))
        self.run_example()
        self.assertIs(w.tabs.currentWidget(), w.errors)
        self.assertEqual(w.errors.count(), 1)
        self.assertNotIn("/tmp/", w.errors.item(0).text())
        w.jump(w.errors.item(0))
        self.assertEqual(e.textCursor().blockNumber(), 4)
        e.insertPlainText(" ")
        self.assertFalse(e.run_problems)

    def test_blank_routine(self):
        from structure import Designer

        w = self.w
        w.new()
        form = Designer(w.structure, "routine")
        form.show()
        form.name.setText("HELLO")
        form.ok.click()
        self.assertTrue(form.result(), form.error.text())
        e = w.editor
        self.assertEqual(e.section, 1)
        e.insertPlainText(w.t("Ki: 42", "Write: 42"))
        w.section.setCurrentIndex(0)
        self.assertEqual(e.section, 0)
        e.insertPlainText("HELLO()")
        self.assertEqual(self.run_example().strip(), "42")

    def test_routine_draft(self):
        from structure import Designer

        w = self.w
        e = w.editor
        original = e.toPlainText()
        for function in (False, True):
            w.structure.refresh()
            form = Designer(w.structure, "routine")
            form.show()
            self.assertFalse(hasattr(form, "body"))
            form.name.setText("TRIPLE")
            form.mode.setCurrentIndex(int(function))
            form.rows.add(["N", w.t("Egész", "Integer"), "I", ""])
            form.ok.click()
            self.assertTrue(form.result(), form.error.text())
            self.assertEqual(e.section, 2)
            self.assertEqual(e.textCursor().selectedText(), "0" if function else "")
            self.assertEqual(e.textCursor().block().text(), "return 0" if function else "")
            e.undo()
            self.assertEqual(e.toPlainText(), original)

    def test_auto_complete(self):
        w = self.w
        e = w.editor
        e.goto(5, 1)
        e.setFocus()
        self.wait(e.hasFocus)
        QTest.keyClicks(e, "SC")
        popup = w.language.completer.popup()
        self.wait(popup.isVisible)
        self.assertIn("SCORE", w.language._model.stringList())
        QTest.keyClick(e, Qt.Key_Escape)
        self.wait(lambda: not popup.isVisible())
        QTest.keyClicks(e, ' "SC')
        QTest.qWait(350)
        self.assertFalse(popup.isVisible())

    def test_language(self):
        w = self.w
        e = w.editor
        source = e.toPlainText()
        e.goto(5, 2)
        w.actions["definition"].trigger()
        self.wait(
            lambda: w.structure.selected() is not None and w.structure.selected().name == "SCORE"
        )
        self.assertEqual(e.section, 0)
        self.assertFalse(e.document().firstBlock().isVisible())
        e.goto(6, 2)
        w.actions["definition"].trigger()
        self.wait(lambda: e.textCursor().blockNumber() == 14)
        w.actions["references"].trigger()
        self.wait(lambda: w.refs.count() == 2)
        with patch.object(QInputDialog, "getText", return_value=("EXTRA", True)):
            e.goto(6, 2)

            def accept_review():
                dialog = app.activeModalWidget()
                if dialog:
                    dialog.accept()
                elif e.toPlainText() == source:
                    QTimer.singleShot(20, accept_review)

            QTimer.singleShot(20, accept_review)
            w.actions["rename"].trigger()
            self.wait(lambda: e.toPlainText().count("EXTRA") == 2)
        e.undo()
        self.assertEqual(e.toPlainText(), source)
        e.setPlainText(source.replace("SCORE <- 10", "SCORE<-10"))
        w.actions["formatting"].trigger()
        self.wait(lambda: "SCORE <- 10" in e.toPlainText())
        e.appendPlainText("UNKNOWN <- 42")
        self.wait(lambda: w.errors.count() > 0)
        e.setPlainText(source)
        self.wait(lambda: w.errors.count() == 0)

    def test_debug(self):
        w = self.w
        d = w.debug

        def paused(line):
            self.wait(
                lambda: (
                    w.state == "paused"
                    and w.editor._execution == line
                    and d.variables.topLevelItemCount() > 0
                )
            )
            self.assertEqual(w.editor.textCursor().blockNumber(), line - 1)

        w.editor.goto(8)
        w.actions["break"].trigger()
        self.assertEqual(w.editor.breakpoints(), {8})
        self.click("debug")
        paused(5)
        self.assertTrue(w.editor.isReadOnly())
        d.add_watch("SCORE + 1")
        self.click("next")
        paused(6)
        self.wait(lambda: d.watches.topLevelItem(0).text(1) == "11")
        self.assertEqual(d.variables.topLevelItem(0).text(1), "10")
        d.set_value(d.variables.topLevelItem(0), "11")
        self.wait(lambda: d.watches.topLevelItem(0).text(1) == "12")
        self.click("stepIn")
        paused(16)
        self.assertEqual(d.stack.topLevelItemCount(), 2)
        self.click("next")
        paused(17)
        if os.getenv("PSZKOD_CAPTURE"):
            QTest.qWait(120)
            self.assertTrue(w.grab().save(str(ROOT / f"docs/ide-{self.lang}.png")))
        self.click("stepOut")
        paused(7)
        self.click("debug")
        paused(8)
        self.click("debug")
        self.wait(lambda: w.state == "idle")
        self.assertEqual(w.output.toPlainText(), f"{self.label} 17\n")
        self.click("debug")
        paused(5)
        self.click("stop")
        self.wait(lambda: w.state == "idle")
        self.assertFalse(w.editor.isReadOnly())
        self.assertIsNone(w.snapshot)


class English(Hungarian):
    lang = "en"
    label = "Total"


if __name__ == "__main__":
    unittest.main(verbosity=2)
