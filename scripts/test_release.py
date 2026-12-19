"""Offline tests for the interactive release task. Run with python -B scripts/test_release.py."""

import contextlib
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import release


FILES = {
    release.MANIFEST: b'[package]\nname = "rustbuddy"\nversion = "1.0.0"\n',
    release.LOCK: (
        b'[[package]]\r\nname = "other"\r\nversion = "1.0.0"\r\n'
        b'[[package]]\r\nname = "rustbuddy"\r\nversion = "1.0.0"\r\n'
    ),
}


class ReleaseTask(unittest.TestCase):
    def test_only_the_application_version_changes(self):
        updated = release.updated_files(FILES, "1.0.0", "1.2.3")
        for path, data in FILES.items():
            prefix, _, suffix = data.rpartition(b"1.0.0")
            self.assertEqual(updated[path], prefix + b"1.2.3" + suffix)
        with self.assertRaises(ValueError):
            release.updated_files({**FILES, release.LOCK: b""}, "1.0.0", "1.2.3")

    def test_stable_msi_versions(self):
        self.assertEqual(release.version_parts("255.255.65535"), (255, 255, 65535))
        for version in ["01.1.1", "1.2", "1.0.1-rc.1", "1.0.1+build", "256.0.0", "1.256.0", "1.0.65536"]:
            with self.subTest(version=version), self.assertRaises(ValueError):
                release.version_parts(version)

    def test_failed_checks_restore_only_untouched_files(self):
        def fail_check(cmd, check):
            self.assertEqual(cmd, ["task", "check"])
            self.assertIn(b"1.0.1", release.MANIFEST.read_bytes())
            self.assertIn(b"1.0.1", release.LOCK.read_bytes())
            release.MANIFEST.write_bytes(b"concurrent edit")
            raise subprocess.CalledProcessError(1, cmd)

        with (
            tempfile.TemporaryDirectory() as work,
            contextlib.chdir(work),
            patch("builtins.input", return_value="v1.0.1"),
            patch.object(release, "git", side_effect=lambda *a: "head" if a[0] == "rev-parse" else ""),
            patch.object(release, "checkout", return_value=("main", "head", ["origin"])),
            patch.object(release, "check_tag"),
            patch.object(subprocess, "run", side_effect=fail_check),
        ):
            for path, data in FILES.items():
                path.write_bytes(data)
            with self.assertRaises(subprocess.CalledProcessError):
                release.release()
            self.assertEqual(Path("Cargo.toml").read_bytes(), b"concurrent edit")
            self.assertEqual(Path("Cargo.lock").read_bytes(), FILES[release.LOCK])


if __name__ == "__main__":
    unittest.main()
