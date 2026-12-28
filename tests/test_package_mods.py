"""Offline packaging checks against synthetic content only."""
import hashlib
from pathlib import Path
import tempfile
import unittest
import zipfile

from tools.package_mods import build

MOD = """
[mod]
id = "test.trees"
name = "Trees"
version = "1.2.3"
authors = ["Team"]
license = "CC0"
description = "More trees"
[api]
blackbox_modding = "0.1"
[games]
supported = ["nfsmw"]
[manager]
category = "world"
min_game = "0.1.0"
[conflicts]
"test.older" = "*"
"""


class Packaging(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.mods = self.root / "mods"
        self.mod = self.mods / "folder"
        self.mod.mkdir(parents=True)
        self.manifest = self.mod / "mod.toml"
        self.manifest.write_text(MOD, encoding="utf-8")
        self.output = self.root / "out"

    def test_pinned_or_release_zip(self):
        (self.mod / "preview.png").write_bytes(b"fixture")
        item, = build(self.mods, self.output)
        target = self.output / item["package"]
        self.assertEqual(item["size"], target.stat().st_size)
        self.assertEqual(item["sha256"], hashlib.sha256(target.read_bytes()).hexdigest())
        self.assertTrue((self.output / item["preview"]).is_file())
        self.assertEqual(item["conflicts"], {"test.older": "*"})
        with zipfile.ZipFile(target) as package:
            self.assertEqual(package.namelist(), ["test.trees/mod.toml", "test.trees/preview.png"])
        other, = build(self.mods, self.root / "release", "v1")
        self.assertNotIn("package", other)
        self.assertEqual(other["release"], {"tag": "v1", "asset": target.name})
        self.assertEqual(other["sha256"], item["sha256"])

    def test_personal_disc_import_cannot_be_packaged(self):
        marker = self.mod / ".nfsmw-local-only"
        marker.touch()
        with self.assertRaisesRegex(ValueError, "Private file"):
            build(self.mods, self.output)
        marker.unlink()
        for manifest in (MOD.replace("CC0", "LicenseRef-Local-Disc-Only"),
                         MOD.replace("test.trees", "local.xbox360-movies"),
                         MOD.replace("test.trees", "local.xbox360-world")):
            self.manifest.write_text(manifest, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Local disc content"):
                build(self.mods, self.output)
        self.assertFalse(self.output.exists())

    def test_required_metadata_and_no_libraries(self):
        for key in ["authors", "license", "description", "category", "library"]:
            with self.subTest(field=key):
                text = MOD.replace(key + " =", "omitted =")
                if key == "library":
                    text += "\n[library]\n"
                self.manifest.write_text(text, encoding="utf-8")
                with self.assertRaises(ValueError):
                    build(self.mods, self.output)
                self.assertFalse(self.output.exists())

    def test_no_programs_or_whole_game_containers(self):
        for name in ["hidden.DLL", "test.exe", ".so", "a.so.1", "GLOBALB.LZC", "InGameB.lzc", "ATTRIBUTES.BIN",
                     "KEEP.BIN", "track.bun", "intro.WMV", "renamed.bin"]:
            with self.subTest(name=name):
                path = self.mod / name
                path.write_bytes(b"MZ" if name == "renamed.bin" else b"data")
                with self.assertRaises(ValueError):
                    build(self.mods, self.output)
                self.assertFalse(self.output.exists())
                path.unlink()
