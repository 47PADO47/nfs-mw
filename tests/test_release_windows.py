"""Only files explicitly approved for the Windows package can be published."""

import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

from tools import release_windows as release, streamline_headers, third_party_notices


class WindowsRelease(unittest.TestCase):
    def test_exact_files_and_verified_manifest(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name in (*release.PROGRAMS, "BUILD.json", "local.dll", "test.pdb", "launcher.toml"):
                (root / name).write_bytes(name.encode())
            for pack in json.loads(streamline_headers.PINS.read_text(encoding="utf-8")).values():
                for vendor_file in pack["files"]:
                    (root / vendor_file["name"]).write_bytes(b"vendor payload")
            (root / "mods").mkdir()
            (root / "mods" / "mod.toml").write_text("private")
            package = release.build(root, root / "dist", "v1.0.2", "a" * 40, "Crate texts")
            with ZipFile(package) as archive:
                files = {"nfsmw.exe", "nfsmw-launcher.exe", "LICENSE-APACHE", "LICENSE-MIT", "NOTICE"}
                self.assertEqual(set(archive.namelist()), files | {"release.json"})
                manifest = json.loads(archive.read("release.json"))
                self.assertEqual(manifest["version"], "1.0.2")
                self.assertEqual(manifest["revision"], "a" * 40)
                self.assertEqual(set(manifest), {"version", "revision", "files"})
                self.assertEqual({f["name"] for f in manifest["files"]}, files)
                for entry in manifest["files"]:
                    content = archive.read(entry["name"])
                    self.assertEqual(entry["size"], len(content))
                    self.assertEqual(entry["sha256"], hashlib.sha256(content).hexdigest())
                self.assertIn(b"NVIDIA Streamline SDK", archive.read("NOTICE"))
                self.assertIn(b"Crate texts", archive.read("NOTICE"))
                for entry in archive.namelist():
                    self.assertNotIn(b"vendor payload", archive.read(entry))
                for font in release.FONTS:
                    self.assertIn((release.ROOT / "assets/fonts" / font).read_bytes(), archive.read("NOTICE"))

    def test_programs_that_need_the_visual_c_runtime_are_refused(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "nfsmw.exe").write_bytes(b"KERNEL32.dll\0")
            (root / "nfsmw-launcher.exe").write_bytes(b"KERNEL32.dll\0VCRUNTIME140_1.dll\0")
            with self.assertRaisesRegex(ValueError, "nfsmw-launcher.exe"):
                release.build(root, root / "dist", "v1.0.0", "a" * 40, "")
            self.assertFalse((root / "dist" / release.ARCHIVE).exists())

    def test_crate_notices_skip_test_only_crates_and_repeat_no_text(self):
        with tempfile.TemporaryDirectory() as work:
            def package(name, source="registry+x"):
                folder = Path(work) / name
                folder.mkdir()
                (folder / "LICENSE").write_text("Shared terms")
                return {"id": name, "name": name, "version": "1.0.0", "source": source, "license": "MIT",
                        "license_file": None, "repository": None, "manifest_path": str(folder / "Cargo.toml")}

            def node(name, *deps):
                return {"id": name, "deps": [{"pkg": dep, "dep_kinds": [{"kind": kind}]} for dep, kind in deps]}

            data = {
                "packages": [package("nfsmw", None), package("nfsmw-launcher", None)]
                + [package(name) for name in ("one", "two", "tester")],
                "resolve": {"nodes": [node("nfsmw", ("one", None), ("tester", "dev")), node("nfsmw-launcher"),
                                      node("one", ("two", "build")), node("two"), node("tester")]},
            }
            text = third_party_notices.notices(data)
        self.assertIn("one 1.0.0 - MIT", text)
        self.assertIn("two 1.0.0 (LICENSE)", text)
        self.assertNotIn("tester", text)
        self.assertEqual(text.count("Shared terms"), 1)

    def test_sdk_stage_rejects_bad_download_before_writing_headers(self):
        import io
        with tempfile.TemporaryDirectory() as work:
            with self.assertRaises(ValueError):
                streamline_headers.stage(io.BytesIO(b"short data"), Path(work))
            self.assertFalse((Path(work) / "include").exists())

    def test_bad_tags_and_revisions_never_produce_a_package(self):
        for tag in ("v1.0", "v01.0.0", "v1.0.0-test", "main", "v1.0.0\nother"):
            with self.assertRaises(ValueError):
                release.check_tag(tag)
        with tempfile.TemporaryDirectory() as work:
            with self.assertRaises(ValueError):
                release.build(Path(work), Path(work), "v1.0.0", "short", "")
            self.assertFalse((Path(work) / release.ARCHIVE).exists())
