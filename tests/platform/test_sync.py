"""Exercise actual rsync locally through a fake SSH transport; no network needed."""

import json
import os
import time
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import trajcli_sync


class SyncTests(unittest.TestCase):
    def test_remote_command_quotes_paths_and_rejects_option_injection(self):
        argv = trajcli_sync.command(
            "USER@cluster",
            "~/exports with spaces; $(touch NO)",
            "/tmp/local folder",
        )
        transport = argv[argv.index("-e") + 1]
        self.assertIn("--ssh-transport", transport)
        self.assertEqual(argv[-2], "USER@cluster:./")
        self.assertNotIn("--delete", argv)
        self.assertIn("--update", argv)
        for host in ["-oProxyCommand=bad", "host;echo bad", "ssh://host", "host name"]:
            with self.assertRaises(ValueError):
                trajcli_sync.command(host, "/exports", "/tmp/local")

    @unittest.skipUnless(shutil.which("rsync"), "rsync unavailable")
    def test_actual_transfer_only_fetches_completed_media_and_preserves_existing_files(
        self,
    ):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "exports with spaces; literal"
            source.mkdir()
            target = root / "local images"
            target.mkdir()
            for name, data in [
                ("image.png", b"new png"),
                ("clip.gif", b"gif"),
                ("movie.mp4", b"video"),
                ("simulation.xtc", b"not an export"),
                (".unfinished", b"incomplete"),
            ]:
                (source / name).write_bytes(data)
            (source / "existing.png").write_bytes(b"new remote version")
            (target / "existing.png").write_bytes(b"preserve local version")
            newer = time.time() + 60
            os.utime(target / "existing.png", (newer, newer))
            (source / "nested").mkdir()
            (source / "nested/private.png").write_bytes(b"not selected")
            (source / "symlink.png").symlink_to(source / "simulation.xtc")
            transport = root / "fake-ssh"
            transport.write_text(
                '#!/bin/sh\n[ "$1" = -- ] && shift\nshift\nexec /bin/sh -c "$*"\n'
            )
            transport.chmod(0o755)
            argv = trajcli_sync.command(
                "local-test",
                str(source),
                target,
                rsync=shutil.which("rsync"),
                transport=[str(transport)],
            )
            result = subprocess.run(argv, check=False, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((target / "image.png").read_bytes(), b"new png")
            self.assertEqual(
                (target / "existing.png").read_bytes(), b"preserve local version"
            )
            self.assertEqual(
                {p.name for p in target.iterdir()},
                {"image.png", "clip.gif", "movie.mp4", "existing.png"},
            )
            second = subprocess.run(argv, check=False, capture_output=True, text=True)
            self.assertEqual(second.returncode, 0, second.stderr)
            # A confirmed, later remote export replaces its previously downloaded
            # copy while a newer local edit is still left alone.
            (source / "image.png").write_bytes(b"replacement png")
            stamp = time.time() + 10
            os.utime(source / "image.png", (stamp, stamp))
            third = subprocess.run(argv, check=False, capture_output=True, text=True)
            self.assertEqual(third.returncode, 0, third.stderr)
            self.assertEqual((target / "image.png").read_bytes(), b"replacement png")
            self.assertEqual(
                (target / "existing.png").read_bytes(), b"preserve local version"
            )

    def test_saved_configuration_is_private_and_can_be_reused(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "config/sync.json"
            values = {
                "host": "example-cluster",
                "remote_dir": "~/exports",
                "local_dir": str(Path(temp) / "local"),
            }
            trajcli_sync.save_config(values, path)
            self.assertEqual(json.loads(path.read_text()), values)
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            with (
                patch.object(trajcli_sync, "config_path", return_value=path),
                patch.object(trajcli_sync.subprocess, "run") as run,
            ):
                run.return_value.returncode = 0
                run.return_value.stdout = ""
                self.assertEqual(trajcli_sync.main([]), 0)
                self.assertIn("example-cluster:./", run.call_args.args[0])

    def test_sync_only_install_never_builds_a_viewer(self):
        from test_terminal_setup import installer

        with tempfile.TemporaryDirectory() as temp:
            prefix = Path(temp) / "prefix with spaces"
            with (
                patch.object(installer, "validate_terminal_setup"),
                patch.object(installer.subprocess, "run") as build,
            ):
                installer.main(
                    ["--sync-only", "--prefix", str(prefix), "--no-path-update"]
                )
                build.assert_not_called()
            self.assertTrue((prefix / "bin/trajcli-sync").is_symlink())
            self.assertFalse((prefix / "lib/trajcli/bin/trajcli").exists())


if __name__ == "__main__":
    unittest.main()
