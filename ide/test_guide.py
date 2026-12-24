"""Run via ide/test-x11 ide/test_guide.py from the project root."""

import os

# Keep test preferences separate from the user's desktop profile.
import tempfile
import time
import unittest

from guide import Guide
from main import ROOT, Window
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication

_config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = _config.name
app = QApplication.instance() or QApplication([])
app.setQuitOnLastWindowClosed(False)


class GuideTests(unittest.TestCase):
    def exercise(self, lang):
        w = Window(ROOT / "target/release/pszkod", lang)
        w.show()
        editor = w.editor
        editor.insertPlainText("draft")
        original = editor.toPlainText()
        try:
            w.actions["help"].trigger()
            d = w.findChild(Guide)
            self.assertTrue(d.isVisible())
            self.assertFalse(d.isModal())
            d.showMinimized()
            self.assertTrue(d.isMinimized())
            w.actions["help"].trigger()
            self.assertIs(w.guide, d)
            self.assertFalse(d.isMinimized())
            d.resize(620, 420)
            QTest.qWait(60)
            self.assertTrue(d.query.isVisible())
            self.assertEqual(d.article.horizontalScrollBar().maximum(), 0)
            d.resize(900, 590)
            self.assertEqual(d.width(), 900)
            self.assertEqual(len(d.results), 29)
            d.query.setText("tombok arrays")
            self.assertEqual(d.topic["Id"], "structures")
            d.locale.setCurrentIndex(int(lang == "hu"))
            self.assertEqual(d.topic["Id"], "structures")
            self.assertNotEqual(d.lang.lower(), lang)
            d.query.setText("_missing_topic_")
            self.assertFalse(d.run.isEnabled())
            self.assertFalse(d.copy.isEnabled())
            d.locale.setCurrentIndex(int(lang == "en"))
            d.query.clear()
            d.category.setCurrentIndex(3)
            self.assertEqual(len(d.results), 9)
            d.category.setCurrentIndex(0)

            def run(expected):
                d.run.click()
                deadline = time.monotonic() + 4
                while d.process and time.monotonic() < deadline:
                    QTest.qWait(15)
                self.assertIsNone(d.process)
                self.assertEqual(
                    d.result.toPlainText().strip(),
                    expected.replace("\r\n", "\n").strip(),
                    d.topic["Id"],
                )
                self.assertEqual(d.caption.text(), d.t("Kimenet", "Output"))

            total = 0
            QTest.qWait(20)
            initial = d.query.geometry()
            for i, item in enumerate(d.results):
                if item["Runnable"]:
                    total += 1
                    d.listing.setCurrentRow(i)
                    QTest.qWait(10)
                    self.assertEqual(initial, d.query.geometry())
                    self.assertEqual(d.article.horizontalScrollBar().maximum(), 0)
                    self.assertEqual(d.args.isVisible(), bool(item["Input"]))
                    self.assertNotIn("____________", d.source.toPlainText())
                    if os.getenv("PSZKOD_CAPTURE") and item["Id"] == "input":
                        self.assertTrue(d.grab().save(str(ROOT / f"docs/qt-help-{lang}.png")))
                    d.full.click()
                    self.assertEqual(
                        d.source.toPlainText().strip(),
                        item[d.lang + "Code"].replace("\r\n", "\n").strip(),
                    )
                    d.full.click()
                    d.syntax.rehighlight()
                    doc = d.source.document()
                    self.assertTrue(
                        any(
                            doc.findBlockByNumber(j).layout().formats()
                            for j in range(doc.blockCount())
                        )
                    )
                    run(item[d.lang + "Expected"])
            self.assertEqual(total, 20)
            d.query.setText("input")
            self.assertEqual(d.topic["Id"], "input")
            d.args.setText('"')
            d.run.click()
            self.assertEqual(d.caption.text(), d.t("Hiba", "Error"))
            d.args.setText("12")
            run("24")
            d.copy.click()
            self.assertTrue(d.isVisible())
            self.assertEqual(w.inputs.text(), "12")
            self.assertIsNot(w.editor, editor)
            self.assertEqual(editor.toPlainText(), original)
            self.assertTrue(editor.document().isUndoAvailable())
        finally:
            editor.document().setModified(False)
            w.close()
            w.deleteLater()
            QTest.qWait(40)

    def test_hu(self):
        self.exercise("hu")

    def test_en(self):
        self.exercise("en")


if __name__ == "__main__":
    unittest.main()
