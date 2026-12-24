"""Unix smoke tests. From the project root: python3 cli/tests/native_pty.py"""

import fcntl
import os
import pty
import re
import select
import struct
import subprocess
import termios
import tempfile
import time
import unittest
from contextlib import contextmanager


PROMPTS = {
    "en": ("Press Space to start", "Choose A or B", "F1: help, q: quit", "Input cancelled"),
    "hu": ("Kezdés: szóköz", "Válassz: A vagy B", "F1: súgó, q: kilépés", "A bevitelt megszakították"),
}
CSI = re.compile(rb"\x1b\[[0-?]*[ -/]*[@-~]")
TIMEOUT = 8.0


def controlling_tty():
    # crossterm may open /dev/tty instead of reading from stdin.
    os.setsid()
    fcntl.ioctl(0, termios.TIOCSCTTY, 0)


@contextmanager
def interactive(language, path=None):
    master, slave = pty.openpty()
    try:
        # Keep spare rows and columns around the project's 40 x 80 grid.
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 48, 100, 0, 0))
        original = termios.tcgetattr(slave)
        with subprocess.Popen(
            ["target/debug/pszkod", "--lang", language, "--interactive",
             path or f"examples/screen_{language}.txt"],
            stdin=slave, stdout=slave, stderr=slave, preexec_fn=controlling_tty,
        ) as child:
            try:
                yield Terminal(master, slave, child, original)
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait()
    finally:
        os.close(slave)
        os.close(master)


class Terminal:
    def __init__(self, master, slave, child, original):
        self.master = master
        self.slave = slave
        self.child = child
        self.original = original
        self.data = bytearray()

    def read(self, timeout):
        if not select.select([self.master], [], [], timeout)[0]:
            return False
        self.data.extend(os.read(self.master, 65536))
        return True

    def plain(self):
        return CSI.sub(b"", self.data).decode("utf-8", errors="replace").replace("\r", "")

    def send_after(self, prompt, key):
        deadline = time.monotonic() + TIMEOUT
        while prompt not in self.plain():
            if time.monotonic() >= deadline or self.child.poll() is not None:
                raise AssertionError(f"Missing prompt {prompt!r}, output {self.plain()[-800:]!r}")
            self.read(0.1)
        os.write(self.master, key)

    def finish(self):
        deadline = time.monotonic() + TIMEOUT
        while self.child.poll() is None:
            if time.monotonic() >= deadline:
                raise AssertionError(f"Process did not exit, output {self.plain()[-800:]!r}")
            self.read(0.1)
        while self.read(0):
            pass
        if termios.tcgetattr(self.slave) != self.original:
            raise AssertionError("Terminal attributes changed after exit")
        for mode, enter, leave in [
            ("alternate screen", b"\x1b[?1049h", b"\x1b[?1049l"),
            ("hidden cursor", b"\x1b[?25l", b"\x1b[?25h"),
        ]:
            if self.data.rfind(enter) > self.data.rfind(leave):
                raise AssertionError(f"Terminal left in {mode} mode")
        return self.child.returncode, self.plain()


class KeyboardTest(unittest.TestCase):
    def test_unicode_arrow_and_line(self):
        for language in PROMPTS:
            with self.subTest(language=language), tempfile.NamedTemporaryFile(dir="target") as source:
                with open(f"examples/screen_{language}.txt","rb") as example:
                    program=example.read().decode("cp1250")
                program=program.replace("'A','B'", "'Ő'").replace("F1", "LEFT")
                program+=('Ki: "line"\r\nBe: C\r\nKi: C\r\n' if language=="hu"
                          else 'Write: "line"\r\nRead: C\r\nWrite: C\r\n')
                source.write(program.encode("cp1250"))
                source.flush()
                start,choose,key,_=PROMPTS[language]
                with interactive(language,source.name) as tty:
                    tty.send_after(start,b"x ")
                    tty.send_after(choose,"AŐ".encode())
                    tty.send_after(key.replace("F1","LEFT"),b"\x1b[D")
                    tty.send_after("line","ű\r".encode())
                    status,output=tty.finish()
                    self.assertEqual(status,0,output[-800:])
                    self.assertIn("Ő LEFT\n",output)
                    self.assertTrue(output.endswith("ű\n"),output[-800:])

    def test_interactive(self):
        for language, (start, choose, key, cancelled) in PROMPTS.items():
            for letter, last, expected in [
                (b"A", b"\x1bOP", "A F1\n"),
                (b"B", b"q", "B q\n"),
                (b"A", b"\x03", None),
            ]:
                with self.subTest(language=language, key=last), interactive(language) as tty:
                    tty.send_after(start, b" ")
                    tty.send_after(choose, letter)
                    tty.send_after(key, last)
                    status, output = tty.finish()
                    if expected is None:
                        # Ctrl-C must be handled by the program, not kill it by SIGINT.
                        self.assertGreater(status, 0, output[-800:])
                        self.assertIn(cancelled, output)
                    else:
                        self.assertEqual(status, 0, output[-800:])
                        self.assertIn(expected, output)


if __name__ == "__main__":
    unittest.main(verbosity=2)
