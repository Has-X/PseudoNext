import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from desktop_entry import add_action
from PySide6.QtWidgets import QApplication, QMenu

app = QApplication.instance() or QApplication([])


class MenuTest(unittest.TestCase):
    def test_toggle(self):
        for language in (0, 1):
            with tempfile.TemporaryDirectory() as name:
                root = Path(name)
                image = root / "Példa 100%.AppImage"
                image.touch()
                logo = root / "logo.png"
                logo.write_bytes(b"logo")
                with patch.dict(os.environ, XDG_DATA_HOME=name, APPIMAGE=str(image)):
                    menu = QMenu()
                    menu.t = lambda *labels: labels[language]
                    action = add_action(menu, menu, logo)
                    self.assertFalse(action.isChecked())
                    action.trigger()
                    link = next((root / "applications").glob("*.desktop"))
                    self.assertIn('Példa 100%%.AppImage" %F', link.read_text())
                    self.assertEqual((root / "pseudonext/appimage.png").read_bytes(), b"logo")
                    action.trigger()
                    self.assertFalse(link.exists())
                    self.assertTrue(image.exists())


if __name__ == "__main__":
    unittest.main()
