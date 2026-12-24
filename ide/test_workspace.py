"""Verify live window transitions, not only isolated editor functions."""

import os

# Keep test preferences separate from the user's desktop profile.
import tempfile
import unittest

from main import ROOT, Window
from PySide6.QtCore import Qt, QTimer
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication, QCheckBox, QComboBox, QSpinBox

_config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = _config.name
app = QApplication.instance() or QApplication([])
app.setQuitOnLastWindowClosed(False)


class WorkspaceTest(unittest.TestCase):
    def exercise(self, lang, other):
        w = Window(ROOT / "target/release/pszkod", lang)
        w.sample("debug")
        w.close_tab(0)
        w.show()
        QTest.qWait(120)
        original = w.editor
        initial = original.toPlainText()
        w.find_text()
        w.search.setText("SCORE")
        w.find_next()
        self.assertEqual(original.textCursor().selectedText().upper(), "SCORE")
        w.hide_search()
        original.goto(5)
        w.lines("comment")
        self.assertIn("/*SCORE <- 10*/", original.toPlainText())
        w.lines("uncomment")
        self.assertEqual(initial, original.toPlainText())
        original.document().setModified(False)
        for theme in (2, 1, 0):
            w.settings.setValue(w.pref("theme"), theme)
            w.apply_layout()
            QTest.qWait(40)
            if theme:
                self.assertEqual(original.palette().base().color().lightness() < 128, theme == 2)
        original.appendPlainText("/*test*/")
        original.set_condition(8, "SCORE > 10")
        w.inputs.setText("123")
        w.sample("stock")
        self.assertEqual(w.documents.count(), 2)
        self.assertNotEqual(w.editor, original)
        w.documents.setCurrentIndex(0)
        self.assertEqual(w.inputs.text(), "123")
        self.assertEqual(w.editor.conditions(), {8: "SCORE > 10"})
        self.assertIn("SCORE > 10", w.points.item(0).text())

        def apply_preferences():
            dialog = app.activeModalWidget()
            locale, profile, theme = dialog.findChildren(QComboBox)
            locale.setCurrentIndex(int(other == "en"))
            profile.setCurrentIndex(1)
            dialog.findChild(QCheckBox, "panel3").setChecked(False)
            dialog.findChild(QCheckBox, "panel2").setChecked(False)
            theme.setCurrentIndex(2)
            dialog.findChild(QSpinBox).setValue(14)
            dialog.accept()

        QTimer.singleShot(60, apply_preferences)
        w.actions["settings"].trigger()
        w = app.workspace
        QTest.qWait(250)
        self.assertEqual(w.lang, other)
        self.assertEqual(w.profile, 1)
        self.assertFalse(w.tabs.isTabVisible(3))
        self.assertFalse(w.tabs.isTabVisible(2))
        w.reveal_tab(2)
        self.assertTrue(w.tabs.isTabVisible(2))
        w.reveal_tab(0)
        self.assertFalse(w.tabs.isTabVisible(2))
        self.assertEqual(w.editor.font().pointSize(), 14)
        self.assertLess(w.editor.palette().base().color().lightness(), 128)
        if os.getenv("PSZKOD_CAPTURE"):
            self.assertTrue(w.grab().save(str(ROOT / f"docs/qt-dark-{other}.png")))
        self.assertIs(w.editor, original)
        self.assertEqual(w.inputs.text(), "123")
        self.assertTrue(w.editor.document().isModified())
        w.editor.undo()
        self.assertEqual(w.editor.toPlainText(), initial)
        w.close_tab(1)
        self.assertEqual(w.documents.count(), 1)
        w.close_tab(0)
        self.assertEqual(w.documents.count(), 1)
        self.assertTrue(w.editor.toPlainText())
        w.close()
        QTest.qWait(50)

    def folded(self, lang):
        w = Window(ROOT / "target/release/pszkod", lang)
        w.show()
        QTest.qWait(120)
        try:
            e = w.editor
            self.assertEqual(w.documents.count(), 1)
            self.assertEqual(e.bounds()[0], e.bounds()[1])
            self.assertEqual(e.display_line(e.textCursor().blockNumber() + 1), 1)
            self.assertEqual(w.errors.count(), 0)
            if os.getenv("PSZKOD_CAPTURE"):
                self.assertTrue(w.grab().save(str(ROOT / f"docs/qt-start-{lang}.png")))
            self.assertTrue(w.side.isVisible() and w.structure.isVisible())
            self.assertEqual(e.textCursor().position(), e.bounds()[0])
            QTest.keyClick(e, Qt.Key_Backspace)
            e.insertPlainText(w.t('Ki: "Hello"', 'Write: "Hello"'))
            w.run()
            for _ in range(120):
                if w.state == "idle":
                    break
                QTest.qWait(20)
            self.assertEqual(w.output.toPlainText().strip(), "Hello")
            w.sample("stock")
            QTest.qWait(150)
            e = w.editor
            original = w.encoded()
            source = e.toPlainText()
            self.assertEqual(original, (ROOT / f"examples/stock_{lang}.txt").read_bytes())
            self.assertEqual(len(e.regions), 3)
            for i in [0, 1, 2]:
                w.section.setCurrentIndex(i)
                w.show_section(i)
                a, b = e.bounds()
                self.assertGreater(a, 0)
                self.assertEqual(e.display_line(e.regions[i][0] + 1), 1)
                c = e.textCursor()
                c.setPosition(a)
                e.setTextCursor(c)
                QTest.keyClick(e, Qt.Key_Backspace)
                QTest.keyClick(e, Qt.Key_Backspace, Qt.ControlModifier)
                c.setPosition(b)
                e.setTextCursor(c)
                QTest.keyClick(e, Qt.Key_Delete)
                QTest.keyClick(e, Qt.Key_Delete, Qt.ControlModifier)
                self.assertEqual(w.encoded(), original)
                QTest.keyClick(e, Qt.Key_A, Qt.ControlModifier)
                c = e.textCursor()
                self.assertEqual((c.selectionStart(), c.selectionEnd()), (a, b))
                self.assertNotIn("COUNT = 2", c.selectedText())
                self.assertNotIn("____", c.selectedText())
                QTest.keyClick(e, Qt.Key_Delete)
                QTest.qWait(285)
                self.assertEqual(e.toPlainText(), source[:a] + source[b:])
                e.undo()
                QTest.qWait(285)
                self.assertEqual(w.encoded(), original)
            w.show_section(0)
            self.assertFalse(e.document().firstBlock().isVisible())
            w.show_section(3)
            self.assertTrue(e.document().firstBlock().isVisible())
            QTest.keyClick(e, Qt.Key_A, Qt.ControlModifier)
            self.assertEqual(e.textCursor().selectionStart(), 0)
            self.assertEqual(e.textCursor().selectionEnd(), len(source))
            w.show_section(1)
            self.assertGreaterEqual(e.textCursor().selectionStart(), e.bounds()[0])
            self.assertLessEqual(e.textCursor().selectionEnd(), e.bounds()[1])
        finally:
            for i in range(w.documents.count()):
                w.documents.widget(i).document().setModified(False)
            w.close()
            QTest.qWait(50)

    def test_file_drop(self):
        from pathlib import Path

        from PySide6.QtCore import QMimeData, QPoint, QUrl
        from PySide6.QtGui import QDragEnterEvent, QDropEvent

        with tempfile.TemporaryDirectory() as temp:
            for lang in ("hu", "en"):
                a, b, bad = [Path(temp) / name for name in ("Ár víz.TXT", "test.txt", "bad.txt")]
                source = (ROOT / f"examples/stock_{lang}.txt").read_bytes()
                a.write_bytes(source)
                b.write_bytes(source)
                bad.write_bytes(b"\x00")
                w = Window(ROOT / "target/release/pszkod", lang)
                w.show()
                QTest.qWait(70)
                old = w.editor
                old.insertPlainText("draft")
                data = QMimeData()
                data.setUrls([QUrl.fromLocalFile(str(p)) for p in (a, bad, a, Path(temp), b)])
                params = (QPoint(4, 4), Qt.CopyAction, data, Qt.LeftButton, Qt.NoModifier)
                for cls in (QDragEnterEvent, QDropEvent):
                    event = cls(*params)
                    app.sendEvent(old.viewport(), event)
                    self.assertTrue(event.isAccepted())
                self.assertEqual(w.documents.count(), 3)
                self.assertEqual(w.path, b)
                self.assertIn("(2)", w.statusBar().currentMessage())
                self.assertTrue(old.toPlainText().endswith("draft"))
                self.assertIsNone(w.documents.widget(1).bridge.protocol)
                self.assertFalse(w.documents.widget(1).document().isModified())
                a.write_bytes(b"changed")
                w.load(a)
                self.assertEqual(w.encoded(), source)
                self.assertIsNotNone(w.language.protocol)
                self.assertEqual(w.documents.count(), 3)
                old.document().setModified(False)
                w.close()
                w.deleteLater()
                QTest.qWait(60)

    def test_panel_restart(self):
        for lang in ("hu", "en"):
            w = Window(ROOT / "target/release/pszkod", lang)
            w.show()

            def configure(commit):
                def choose():
                    dialog = app.activeModalWidget()
                    dialog.findChildren(QComboBox)[1].setCurrentIndex(2)
                    for key in ("inspector", "bottom", "4", "1"):
                        dialog.findChild(QCheckBox, "panel" + key).setChecked(not commit)
                    dialog.accept() if commit else dialog.reject()

                QTimer.singleShot(60, choose)
                w.preferences()

            configure(True)
            configure(False)
            w.close()
            w = Window(ROOT / "target/release/pszkod", lang)
            w.show()
            QTest.qWait(80)
            self.assertEqual(w.profile, 2)
            self.assertTrue(w.side.isHidden() and w.bottom.isHidden())
            self.assertFalse(w.tabs.isTabVisible(4))
            self.assertFalse(w.tabs.isTabVisible(1))
            w.actions["bottom"].trigger()
            w.actions["side"].trigger()
            self.assertTrue(w.side.isVisible() and w.bottom.isVisible())
            w.close()
            w.settings.clear()

    def test_group_save(self):
        from pathlib import Path

        from PySide6.QtWidgets import QMessageBox

        for lang in ("hu", "en"):
            with tempfile.TemporaryDirectory() as folder:
                w = Window(ROOT / "target/release/pszkod", lang)
                w.show()
                paths = [Path(folder) / f"{n}.txt" for n in range(2)]
                for path in paths:
                    w.replace(f"/* {path.name} */", path)
                    w.editor.document().setModified(True)

                def save_all():
                    box = app.activeModalWidget()
                    next(
                        b for b in box.buttons() if box.buttonRole(b) == QMessageBox.AcceptRole
                    ).click()

                QTimer.singleShot(60, save_all)
                self.assertTrue(w.close())
                for path in paths:
                    self.assertIn(path.name, path.read_text())

    def test_group_close(self):
        from PySide6.QtWidgets import QMessageBox

        for lang in ("hu", "en"):
            w = Window(ROOT / "target/release/pszkod", lang)
            w.show()
            w.editor.document().setModified(True)
            w.sample("debug")
            w.editor.document().setModified(True)
            prompts = []

            def answer(role):
                box = app.activeModalWidget()
                prompts.append(box.informativeText().splitlines())
                next(b for b in box.buttons() if box.buttonRole(b) == role).click()

            QTimer.singleShot(60, lambda: answer(QMessageBox.RejectRole))
            self.assertFalse(w.close())
            self.assertEqual(len(prompts[0]), 2)
            self.assertTrue(w.editor.document().isModified())
            QTimer.singleShot(60, lambda: answer(QMessageBox.DestructiveRole))
            self.assertTrue(w.close())
            self.assertEqual(len(prompts), 2)

    def test_folded_hu(self):
        self.folded("hu")

    def test_folded_en(self):
        self.folded("en")

    def test_hu(self):
        self.exercise("hu", "en")

    def test_en(self):
        self.exercise("en", "hu")


if __name__ == "__main__":
    unittest.main()
