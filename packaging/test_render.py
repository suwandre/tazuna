#!/usr/bin/env python3
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent
RENDER = ROOT / "render.py"

SAMPLE_SUMS = """
1111111111111111111111111111111111111111111111111111111111111111  tazuna-aarch64-apple-darwin.tar.gz
2222222222222222222222222222222222222222222222222222222222222222  tazuna-x86_64-apple-darwin.tar.gz
3333333333333333333333333333333333333333333333333333333333333333  tazuna-x86_64-unknown-linux-gnu.tar.gz
4444444444444444444444444444444444444444444444444444444444444444  tazuna-aarch64-unknown-linux-gnu.tar.gz
5555555555555555555555555555555555555555555555555555555555555555  tazuna-x86_64-pc-windows-msvc.zip
""".strip()


class RenderTests(unittest.TestCase):
    def test_renders_homebrew_and_winget_manifests(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            sums = tmp_path / "SHA256SUMS.txt"
            sums.write_text(SAMPLE_SUMS, encoding="utf-8")
            out = tmp_path / "out"
            res = subprocess.run(
                [sys.executable, str(RENDER), "--version", "v0.4.5", "--checksums", str(sums), "--out", str(out)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            rb = (out / "homebrew" / "tazuna.rb").read_text(encoding="utf-8")
            self.assertIn('version "0.4.5"', rb)
            self.assertIn('sha256 "1111111111111111111111111111111111111111111111111111111111111111"', rb)
            self.assertIn('sha256 "4444444444444444444444444444444444444444444444444444444444444444"', rb)
            inst = (out / "winget" / "suwandre.tazuna.installer.yaml").read_text(encoding="utf-8")
            self.assertIn("PackageVersion: 0.4.5", inst)
            self.assertIn("InstallerSha256: 5555555555555555555555555555555555555555555555555555555555555555", inst)
            self.assertTrue((out / "winget" / "suwandre.tazuna.yaml").exists())
            self.assertTrue((out / "winget" / "suwandre.tazuna.locale.en-US.yaml").exists())

    def test_rejects_bad_version_and_missing_assets(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            sums = tmp_path / "SHA256SUMS.txt"
            sums.write_text(SAMPLE_SUMS.splitlines()[0], encoding="utf-8")
            out = tmp_path / "out"
            bad_ver = subprocess.run(
                [sys.executable, str(RENDER), "--version", "not-semver", "--checksums", str(sums), "--out", str(out)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(bad_ver.returncode, 2)
            missing = subprocess.run(
                [sys.executable, str(RENDER), "--version", "0.4.5", "--checksums", str(sums), "--out", str(out)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(missing.returncode, 1)
            self.assertIn("missing assets", missing.stderr)


if __name__ == "__main__":
    unittest.main()
