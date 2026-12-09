"""Filesystem contract tests; no GPU, network volume or credentials needed."""
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import file_portal as portal


class PortalTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name) / "environment"
        self.input = self.root / "ComfyUI/input"
        self.output = self.root / "ComfyUI/output"
        self.input.mkdir(parents=True)
        self.output.mkdir()
        self.patch = patch.object(portal, "ROOT", self.root)
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.temp.cleanup()

    def test_upload_exclusive_and_no_partial_after_failure(self):
        with portal.media_root("input") as fd, patch.object(portal, "capacity"):
            portal.upload(fd, "sample.png", io.BytesIO(b"test"), 4)
            with self.assertRaises(portal.Rejected):
                portal.upload(fd, "sample.png", io.BytesIO(b"new!"), 4)
            with self.assertRaises(portal.Rejected):
                portal.upload(fd, "broken.png", io.BytesIO(b"x"), 4)
        self.assertEqual((self.input / "sample.png").read_bytes(), b"test")
        self.assertEqual(sorted(p.name for p in self.input.iterdir()), ["sample.png"])

    def test_path_and_type_rejection(self):
        for path in ("../outside.png", "/tmp/x.png", ".hidden.png", "a\\b.png", "x.py", "x.svg"):
            with self.assertRaises(portal.Rejected):
                portal.media_name(path)

    def test_symlinks_and_hardlinks_are_excluded(self):
        (self.output / "sub").mkdir()
        (self.output / "sub" / "result.mp4").write_bytes(b"output")
        outside = Path(self.temp.name) / "outside.png"
        outside.write_bytes(b"outside")
        (self.output / "link.png").symlink_to(outside)
        (self.output / "linkdir").symlink_to(self.input, target_is_directory=True)
        os.link(outside, self.output / "hard.png")
        with portal.media_root("output") as fd:
            self.assertEqual(portal.list_media(fd)["files"], [{"path": "sub/result.mp4", "bytes": 6}])
            with self.assertRaises(OSError):
                portal.open_regular(fd, "link.png")
            with self.assertRaises(portal.Rejected):
                portal.open_regular(fd, "hard.png")

    def test_relocated_folder_is_rejected(self):
        (self.root / "deas-settings.json").write_text('{"input":"/elsewhere"}')
        with self.assertRaises(portal.Rejected):
            with portal.media_root("input"):
                self.fail("relocation accepted")

    def test_low_capacity_does_not_create_file(self):
        with portal.media_root("input") as fd, patch.object(portal, "RESERVE", 2**63):
            with self.assertRaises(portal.Rejected) as error:
                portal.upload(fd, "sample.png", io.BytesIO(b"x"), 1)
            self.assertEqual(error.exception.status, 507)
        self.assertEqual(list(self.input.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
