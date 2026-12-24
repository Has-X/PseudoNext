"""Run from the project root using QT_QPA_PLATFORM=offscreen .venv-ide/bin/python -B ide/structure_test.py."""

from pathlib import Path
from unittest.mock import patch

from editor import Editor
from language import Language
from PySide6.QtTest import QTest
from PySide6.QtWidgets import QApplication, QDialog, QMainWindow
from structure import Designer, install

app = QApplication.instance() or QApplication([])
app.setQuitOnLastWindowClosed(False)
window = QMainWindow()
window.lang = "hu"
window.state = "idle"
window.message = print
window.t = lambda hu, en: hu if window.lang == "hu" else en
window.editor = None
dock = install(window)
for lang in ("hu", "en"):
    window.lang = lang
    window.editor = editor = Editor(lang)
    window.setCentralWidget(editor)
    window.language = service = Language("target/release/pszkod", lang, editor)
    try:
        for path in Path("examples").glob("*_" + lang + ".txt"):
            editor.setPlainText(path.read_text(encoding="cp1250"))
            dock.refresh()
            assert dock.outline.scopes, path
            for item in dock.outline.items:
                form = Designer(dock, item.kind, item)
                form.review = lambda source: source.encode("cp1250")
                form.request = lambda method, params: None
                form.propose()
                form.deleteLater()

        source = Path(f"examples/stock_{lang}.txt").read_text(encoding="cp1250")
        editor.setPlainText(source)
        service.open_document("")
        for _ in range(250):
            if service.ready:
                break
            QTest.qWait(10)
        assert service.ready
        for key in ("ITEM", "ADDITEM", "INVENTORY"):
            dock.refresh()
            item = next(i for i in dock.outline.items if i.name == key)
            form = Designer(dock, item.kind, item)
            form.show()
            if key == "ITEM":
                form.rows.item(1, 0).setText("AMOUNT")
                wanted = ["AMOUNT", ".AMOUNT", "P.AMOUNT"]
            elif key == "ADDITEM":
                form.rows.setCurrentCell(1, 0)
                form.rows.move(-1)
                form.rows.item(0, 0).setText("VALUE")
                wanted = ["ADDITEM(VALUE, P)", "ADDITEM(SUM, LIST[I])", "VALUE <- VALUE + COST(P)"]
            else:
                form.first.setText("4")
                wanted = ["[4]"]
            with patch.object(QDialog, "exec", lambda self: 1):
                form.plan()
                for _ in range(250):
                    if form.ok.isEnabled() or not form.isVisible():
                        break
                    QTest.qWait(10)
            assert all(value in editor.toPlainText() for value in wanted), (
                lang,
                key,
                form.error.text(),
                editor.toPlainText(),
            )
            editor.undo()
            assert editor.toPlainText() == source, (lang, key)
            print(lang, key, "PASS")
        for kind, name in (("short", "LABEL"), ("file", "ARCHIVE")):
            dock.refresh()
            form = Designer(dock, kind, None)
            form.name.setText(name)
            with patch.object(QDialog, "exec", lambda self: 1):
                form.propose()
            item = next(i for i in dock.outline.items if i.name == name)
            assert item.kind == kind
            edited = Designer(dock, kind, item)
            assert (
                edited.bound.text() == "32"
                if kind == "short"
                else edited.element.currentText() in ("Integer", "Egész")
            )
            import subprocess
            from tempfile import TemporaryDirectory

            with TemporaryDirectory() as temp:
                path = Path(temp) / "program.txt"
                path.write_bytes(editor.toPlainText().encode("cp1250"))
                result = subprocess.run(
                    ["target/release/pszkod", "--lang", lang, "--", str(path)],
                    capture_output=True,
                    check=True,
                )
                assert b"520" in result.stdout
            editor.undo()
            assert editor.toPlainText() == source
            print(lang, name, "PASS")
    finally:
        service.shutdown()
