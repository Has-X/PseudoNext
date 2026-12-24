"""Nonblocking, byte-framed Rust service connections on the Qt event loop."""

import json

from PySide6.QtCore import QObject, QProcess, Signal


def read_frame(buffer):
    """Consume one complete message, retaining any following frame."""
    boundary = buffer.find(b"\r\n\r\n")
    if boundary < 0:
        if len(buffer) >= 4096:
            raise ValueError("Header exceeds 4096 bytes")
        return None
    if boundary + 4 > 4096:
        raise ValueError("Header exceeds 4096 bytes")
    lengths = [
        value.strip()
        for key, value in (line.split(b":", 1) for line in buffer[:boundary].splitlines())
        if key.lower() == b"content-length"
    ]
    if len(lengths) != 1 or not lengths[0].isdigit():
        raise ValueError("Expected one Content-Length")
    size = int(lengths[0])
    if not 0 < size <= 128 * 1024 * 1024:
        raise ValueError("Invalid response size")
    end = boundary + 4 + size
    if len(buffer) < end:
        return None
    message = json.loads(buffer[boundary + 4 : end])
    if not isinstance(message, dict):
        raise ValueError("Expected a JSON object")
    del buffer[:end]
    return message


class Protocol(QObject):
    event = Signal(str, object)
    failed = Signal(str)

    def __init__(self, executable, lang, mode, parent=None):
        super().__init__(parent)
        self.dap = mode == "--dap"
        self.seq = 0
        self.pending = {}
        self.buffer = bytearray()
        self.closed = False
        self.stderr = b""
        self.process = QProcess(self)
        self.process.readyReadStandardOutput.connect(self._receive)
        self.process.readyReadStandardError.connect(self._error_text)
        self.process.errorOccurred.connect(lambda _: self._fail(self.process.errorString()))
        self.process.finished.connect(self._finished)
        self.process.start(str(executable), ["--lang", lang, mode])

    def _error_text(self):
        self.stderr = (self.stderr + bytes(self.process.readAllStandardError()))[-4096:]

    def _finished(self, code, _status):
        if not self.closed:
            self._receive()
            self._error_text()
            self._fail(self.stderr.decode(errors="replace") or f"pszkod ({code})")

    def _fail(self, message):
        if not self.closed:
            self.close()
            self.failed.emit(message)

    def _write(self, obj):
        data = json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode()
        if self.process.write(f"Content-Length: {len(data)}\r\n\r\n".encode() + data) < 0:
            self._fail(self.process.errorString())

    def request(self, method, args, callback):
        if self.closed:
            return
        self.seq += 1
        self.pending[self.seq] = callback
        if self.dap:
            self._write(dict(type="request", seq=self.seq, command=method, arguments=args))
        else:
            self._write(dict(jsonrpc="2.0", id=self.seq, method=method, params=args))

    def notify(self, method, args):
        if not self.closed:
            self._write(dict(jsonrpc="2.0", method=method, params=args))

    def _receive(self):
        self.buffer.extend(bytes(self.process.readAllStandardOutput()))
        while not self.closed:
            try:
                message = read_frame(self.buffer)
                if message is None:
                    return
            except (ValueError, RecursionError) as error:
                self._fail(str(error))
                return
            if self.dap and message.get("type") == "event":
                self.event.emit(message["event"], message.get("body") or {})
            elif not self.dap and "method" in message:
                self.event.emit(message["method"], message.get("params") or {})
            else:
                number = message.get("request_seq" if self.dap else "id")
                callback = self.pending.pop(number, None)
                if callback is not None:
                    if self.dap:
                        error = None if message["success"] else message.get("message", "DAP")
                        callback(message.get("body"), error)
                    else:
                        callback(message.get("result"), message.get("error", {}).get("message"))

    def close(self):
        if self.closed:
            return
        self.closed = True
        self.pending.clear()
        if self.process.state() != QProcess.NotRunning:
            self.process.closeWriteChannel()
            if not self.process.waitForFinished(500):
                self.process.kill()
                self.process.waitForFinished(500)
