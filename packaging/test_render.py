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
                [
                    sys.executable,
                    str(RENDER),
                    "--version",
                    "v0.4.5",
                    "--checksums",
                    str(sums),
                    "--out",
                    str(out),
                    "--release-date",
                    "2027-01-01",
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(res.returncode, 0, res.stderr)
            rb = (out / "homebrew" / "tazuna.rb").read_text(encoding="utf-8")
            self.assertIn("releases/download/v0.4.5/", rb)
            self.assertNotIn('version "0.4.5"', rb)
            self.assertIn("license :cannot_represent", rb)
            self.assertIn("on_arm do", rb)
            self.assertIn("on_intel do", rb)
            self.assertIn('sha256 "1111111111111111111111111111111111111111111111111111111111111111"', rb)
            self.assertIn('sha256 "4444444444444444444444444444444444444444444444444444444444444444"', rb)
            inst = (out / "winget" / "suwandre.tazuna.installer.yaml").read_text(encoding="utf-8")
            self.assertIn("PackageVersion: 0.4.5", inst)
            self.assertIn("ManifestVersion: 1.28.0", inst)
            self.assertIn("ReleaseDate: 2027-01-01", inst)
            self.assertIn("InstallerSha256: 5555555555555555555555555555555555555555555555555555555555555555", inst)
            ver = (out / "winget" / "suwandre.tazuna.yaml").read_text(encoding="utf-8")
            self.assertIn("ManifestVersion: 1.28.0", ver)
            loc = (out / "winget" / "suwandre.tazuna.locale.en-US.yaml").read_text(encoding="utf-8")
            self.assertIn("License: Proprietary", loc)
            self.assertIn("LicenseUrl: https://github.com/suwandre/tazuna/blob/main/LICENSE", loc)
            self.assertIn("ManifestVersion: 1.28.0", loc)

    def test_rejects_bad_version_date_and_missing_assets(self):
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
            bad_date = subprocess.run(
                [
                    sys.executable,
                    str(RENDER),
                    "--version",
                    "0.4.5",
                    "--checksums",
                    str(sums),
                    "--out",
                    str(out),
                    "--release-date",
                    "01/01/2027",
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(bad_date.returncode, 2)
            self.assertIn("invalid release date", bad_date.stderr)
            missing = subprocess.run(
                [sys.executable, str(RENDER), "--version", "0.4.5", "--checksums", str(sums), "--out", str(out)],
                capture_output=True,
                text=True,
            )
            self.assertEqual(missing.returncode, 1)
            self.assertIn("missing assets", missing.stderr)


if __name__ == "__main__":
    unittest.main()
