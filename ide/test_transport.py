import unittest

from transport import read_frame


class FrameTests(unittest.TestCase):
    def test_fragmented_payload_and_second_frame(self):
        buffer = bytearray(b"Content-Length: 10\r\n\r\n" + '{"a":"'.encode())
        self.assertIsNone(read_frame(buffer))
        buffer.extend('Á"}'.encode() + b"content-length: 2\r\n\r\n{}")
        self.assertEqual(read_frame(buffer), {"a": "Á"})
        self.assertEqual(read_frame(buffer), {})
        self.assertEqual(buffer, b"")

    def test_invalid_framing(self):
        for frame in (
            b"x" * 4096,
            b"Content-Length: 2\r\nContent-Length: 2\r\n\r\n{}",
            b"Content-Length: 2\r\n\r\n[]",
            b"Content-Length: 134217729\r\n\r\n",
        ):
            with self.assertRaises(ValueError):
                read_frame(bytearray(frame))


if __name__ == "__main__":
    unittest.main()
