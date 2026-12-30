import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import build_release as release
import check_sdk as sdk


class Checks(unittest.TestCase):
    def test_controlled_pcm_change(self):
        raw = bytes(91056 * 2)
        vectors = [raw] * 7
        ref = {"voices": [{"name": "sample", "sha256": hashlib.sha256(raw).hexdigest()}] * 7}
        with patch.object(sdk, "REFERENCE", ref):
            for bad in [b"\2" + raw[1:], b"\1\0"*10 + raw[20:]]:
                with self.assertRaisesRegex(ValueError, "x86 mismatch"):
                    sdk.compare(vectors, [bad, *vectors[1:]])
                with self.assertRaisesRegex(ValueError, "x64 mismatch"):
                    sdk.compare([bad, *vectors[1:]], vectors)

    def test_wrong_version_and_missing_lite(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            for name in release.FILES:
                path = folder / name
                path.write_bytes(b"fixture")
                (folder / (name+".sha256")).write_text(release.sha(path)+"  "+name)
            manifest = folder / "manifest.json"
            manifest.write_text(json.dumps({"version": "0.0.0", "commit": "test",
                                            "artifacts": release.inventory(folder)}))
            with self.assertRaisesRegex(ValueError, "version"):
                release.check_manifest(folder, "test")
            (folder / (sdk.name("x86", "-lite") + ".zip")).unlink()
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                release.inventory(folder)

    def test_invalid_zip_before_execution(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            path = folder / (sdk.name("x86", "") + ".zip")
            with zipfile.ZipFile(path, "x") as archive:
                archive.writestr("not-a-library", "fixture")
            checksum = folder / (path.name+".sha256")
            checksum.write_text("0"*64+"  "+path.name)
            with self.assertRaisesRegex(ValueError, "checksum"):
                sdk.checked_zip(folder, "x86", "", folder)
            checksum.write_text(release.sha(path)+"  "+path.name)
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                sdk.checked_zip(folder, "x86", "", folder)
