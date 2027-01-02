"""The parts of server/stt_server.py that need no speech engine: Parakeet Ultra's files, cuts and captions (change 306)."""
import hashlib
import importlib.util
import io
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import numpy as np

ROOT = Path(__file__).resolve().parents[1]


def load():
    """The server module, with a stand-in for the web package, which this test does not need."""
    class App:
        def __init__(self, *_, **__): pass
        def __getattr__(self, _): return lambda *_, **__: (lambda f: f)

    web, answers = types.ModuleType("fastapi"), types.ModuleType("fastapi.responses")
    web.FastAPI, web.Request, web.UploadFile, web.WebSocket = App, object, object, object
    web.File, web.WebSocketDisconnect, answers.JSONResponse = (lambda *_: None), type("Gone", (Exception,), {}), dict
    with mock.patch.dict(sys.modules, {"fastapi": web, "fastapi.responses": answers}):
        spec = importlib.util.spec_from_file_location("stt_server", ROOT / "server/stt_server.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
    return module


stt = load()


class Reader:
    """An engine that answers with the number of seconds it was given."""
    _np = np
    LONGEST = stt.Ultra.LONGEST
    cut = stt.Ultra.cut
    read = stt.Ultra.read

    def __init__(self): self.parts = []

    def _read_part(self, sound, _rate):
        self.parts.append(len(sound))
        return f"{len(sound) / stt.RATE:.0f}s"


class Download(unittest.TestCase):
    CONTENT = bytes(range(256)) * 40

    def fetch(self, folder, answers_with=None, status=None):
        asked = []

        def urlopen(request, timeout):
            start = int((request.headers.get("Range") or "bytes=0-")[6:-1])
            asked.append(start)
            answer = io.BytesIO((answers_with or self.CONTENT)[start if status != 200 else 0:])
            answer.status = status or (206 if start else 200)
            return answer

        path = os.path.join(folder, "f.onnx")
        with mock.patch.object(stt.urllib.request, "urlopen", urlopen):
            stt._fetch_file("https://example.invalid/f", path, len(self.CONTENT), hashlib.sha256(self.CONTENT).hexdigest())
        return asked, Path(path).read_bytes()

    def test_a_stopped_download_goes_on_where_it_was(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, "f.onnx.partial").write_bytes(self.CONTENT[:1000])
            self.assertEqual(self.fetch(d), ([1000], self.CONTENT))
            self.assertEqual(self.fetch(d), ([], self.CONTENT), "not fetched twice")

    def test_a_server_that_cannot_go_on_sends_the_whole_file(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, "f.onnx.partial").write_bytes(b"old" * 100)
            self.assertEqual(self.fetch(d, status=200)[1], self.CONTENT)

    def test_other_contents_are_never_kept(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(OSError):
                self.fetch(d, answers_with=b"x" * len(self.CONTENT))
            self.assertEqual(os.listdir(d), [])

    def test_a_cut_connection_keeps_what_has_arrived(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(OSError):
                self.fetch(d, answers_with=self.CONTENT[:500])
            self.assertEqual(self.fetch(d), ([500], self.CONTENT))


class Letters(unittest.TestCase):
    def test_only_pieces_with_other_letters_are_blocked(self):
        joiner = b"h" * stt.ULTRA_BIAS_AT + np.ones(stt.ULTRA_BIAS_LEN, "<f4").tobytes() + b"tail"
        out = stt._english_only(joiner, "▁stop 0\nСтоп 1\né 2\n’s 3\n<blk> 4\n")
        self.assertEqual((len(out), out[:3], out[-4:]), (len(joiner), b"hhh", b"tail"))
        bias = np.frombuffer(out[stt.ULTRA_BIAS_AT:stt.ULTRA_BIAS_AT + 20], "<f4")
        self.assertEqual(bias.tolist(), [1, -1000, -1000, 1, 1])


class LongSound(unittest.TestCase):
    def test_a_long_recording_is_cut_where_it_is_quiet_and_nothing_is_lost(self):
        sound = np.full(50 * stt.RATE, 0.1, "float32")
        sound[15 * stt.RATE:15 * stt.RATE + 3200] = 0
        reader = Reader()
        reader.read(sound)
        self.assertEqual(sum(reader.parts), len(sound))
        self.assertTrue(all(0 < p <= reader.LONGEST for p in reader.parts), reader.parts)
        self.assertTrue(15 * stt.RATE <= reader.parts[0] <= 15 * stt.RATE + 3200, "in the pause")

    def test_a_command_is_one_part(self):
        reader = Reader()
        reader.read([0.1] * (5 * stt.RATE))
        self.assertEqual(reader.parts, [5 * stt.RATE])


class Captions(unittest.TestCase):
    def test_silence_is_not_read_and_the_text_of_a_full_part_stays(self):
        reader = Reader()
        caption = stt.UltraCaption(reader)
        caption.add([0.0] * (2 * stt.RATE))
        self.assertFalse(caption.due())
        caption.add([0.1] * 1280)
        self.assertTrue(caption.due())
        self.assertEqual(caption.text(), "2s")
        self.assertFalse(caption.due(), "nothing new")
        caption.add([0.1] * (20 * stt.RATE))
        first = caption.text().split()
        self.assertEqual(len(first), 2)
        caption.add([0.1] * stt.RATE)
        self.assertEqual(caption.text().split()[0], first[0])
        self.assertLessEqual(reader.parts[-1], reader.LONGEST)


class Copies(unittest.TestCase):
    def test_the_installed_server_is_the_same_file(self):
        self.assertEqual((ROOT / "server/stt_server.py").read_bytes(), (ROOT / "src-tauri/resources/server/stt_server.py").read_bytes())


if __name__ == "__main__":
    unittest.main()
