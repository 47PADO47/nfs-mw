"""Synthetic checks for the presented-frame diagnostic."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

if not all(importlib.util.find_spec(name) for name in ("numpy", "cv2")):
    raise unittest.SkipTest("the optional flicker analyser needs numpy and opencv-python")

import numpy as np

spec = importlib.util.spec_from_file_location("flicker", Path(__file__).parents[1] / "tools/flicker.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class Flicker(unittest.TestCase):
    def test_move_has_no_camera_cuts_after_settling(self):
        script = list(tool.commands("pan", [1, 2, 3, 0, 0, 60], 12, 12, [.01, 0, 0]))
        self.assertIn("traffic off", script)
        self.assertEqual(sum(cmd.startswith("cam ") for cmd in script), 1)
        self.assertEqual(sum(cmd.startswith("flicker-step ") for cmd in script), 11)

    def test_alignment_tracks_a_slow_translation(self):
        rng = np.random.default_rng(42)
        image = rng.integers(30, 200, (192, 256), dtype=np.int16)
        frames = np.stack([np.roll(image, i, axis=1) for i in range(7)])
        tool.align(frames)
        result = tool.scan(frames, threshold=20)
        self.assertGreater(result["coverage"], .85)
        self.assertLess(result["changed_percent"], 1.)

    def test_brief_light_and_dark_returns(self):
        for length in range(1, 6):
            with self.subTest(length=length):
                burst = np.full((16, 29, 48), 100, np.uint8)
                burst[2:2+length, 16:, 32:] = 140
                burst[8:8+length, :16, :16] = 85
                result = tool.scan(burst)
                self.assertEqual(result["returns"], 2)
                first, second = result["ranked"]
                self.assertEqual((first["x"], first["y"]), (32, 16))
                self.assertEqual(first["frames"], [1, 2, 2+length])
                self.assertEqual(second["peak_delta"], 15)

    def test_noise_and_long_changes_do_not_count(self):
        burst = np.random.default_rng(42).integers(98, 103, (20, 32, 48), dtype=np.uint8)
        burst[4:, :16, :16] += 60
        burst[4:10, 16:, :16] += 30
        burst[::2, 24, 21] = 255
        self.assertFalse(tool.scan(burst)["ranked"])

    def test_changing_pixels_must_actually_return(self):
        frames = np.full((15, 16, 16), 100)
        frames[3:, :8] += 15
        frames[4:, 8:] -= 15
        self.assertEqual(tool.scan(frames)["returns"], 0)

    def test_shimmer_and_tracking_mask(self):
        frames = np.full((16, 16, 32), 100, dtype=np.int16)
        frames[1::2] += 12
        frames[0, :, :16] = -1
        result = tool.scan(frames)
        self.assertEqual(result["coverage"], .5)
        self.assertEqual(result["shimmer"], 1)
        self.assertEqual(result["ranked"][0]["changes"], 15)
        self.assertEqual(result["ranked"][0]["x"], 16)

    def test_dropped_frames_and_moving_camera(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            log = path / "frames.txt"
            log.write_text("3\n0 false [1]\n1 true [1]\n")
            with self.assertRaisesRegex(ValueError, "incomplete"):
                tool.recording(path, False)
            log.write_text("3\n0 false [1]\n1 true [1]\n2 false [2]\n")
            with self.assertRaisesRegex(ValueError, "camera changed"):
                tool.recording(path, False)
            paths, reused = tool.recording(path, True)
            self.assertEqual((len(paths), reused), (3, 1))


if __name__ == "__main__":
    unittest.main()
