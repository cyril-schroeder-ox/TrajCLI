"""Local onboarding and download lifecycle without desktop/network access."""

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import download_setup as setup
import trajcli_sync


class DownloadSetupTests(unittest.TestCase):
    def test_ssh_route_keeps_the_access_proxy_but_not_a_remote_command_or_forwarding(
        self,
    ):
        route = setup.parse_ssh(
            [
                "/usr/bin/ssh",
                "-tt",
                "-F",
                "/tmp/config with spaces",
                "-p2222",
                "-oProxyCommand=access-proxy host",
                "-L",
                "1234:localhost:9999",
                "USER@cluster",
                "do-not-replay-this",
            ]
        )
        self.assertEqual(route["host"], "USER@cluster")
        self.assertEqual(
            route["ssh_args"],
            [
                "-F",
                "/tmp/config with spaces",
                "-p",
                "2222",
                "-o",
                "ProxyCommand=access-proxy host",
            ],
        )
        for argv in [["ssh", "-F"], ["ssh", "host;bad"], ["not-ssh", "host"]]:
            self.assertIsNone(setup.parse_ssh(argv))

    def test_route_detection_reads_arguments_only_for_the_matching_terminal_ssh_process(
        self,
    ):
        run = Mock(
            side_effect=[
                Mock(stdout="10 /bin/zsh\n11 /usr/bin/ssh\n12 /usr/bin/unrelated\n"),
                Mock(stdout="ssh -F /tmp/local-config example-cluster command"),
            ]
        )
        self.assertEqual(
            setup.infer_route("/dev/ttys001", run=run)["host"], "example-cluster"
        )
        self.assertEqual(
            run.call_args_list[1].args[0], ["ps", "-p", "11", "-o", "args="]
        )
        self.assertIsNone(setup.infer_route("invalid; tty", run=run))

    def test_first_use_only_needs_a_folder_when_the_connection_is_identified(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "sync.json"
            folder = Path(temp) / "Pictures/TrajCLI"
            ask = Mock(return_value=str(folder))
            with (
                patch.object(trajcli_sync, "config_path", return_value=path),
                patch.object(
                    setup,
                    "infer_route",
                    return_value={"host": "cluster", "ssh_args": ["-F", "/tmp/route"]},
                ),
            ):
                setup.configure(tty="/dev/ttys001", ask=ask)
            self.assertEqual(ask.call_count, 1)
            self.assertTrue(folder.is_dir())
            values = json.loads(path.read_text())
            self.assertEqual(values["remote_dir"], "~/trajcli-exports")
            self.assertEqual(values["local_dir"], str(folder.resolve()))
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_cancelling_setup_preserves_the_previous_folder_and_connection(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "sync.json"
            values = {"host": "cluster", "remote_dir": "~/exports", "local_dir": temp}
            trajcli_sync.save_config(values, path)
            before = path.read_bytes()
            with (
                patch.object(trajcli_sync, "config_path", return_value=path),
                patch.object(setup, "infer_route", return_value=None),
                self.assertRaises(setup.Cancelled),
            ):
                setup.configure(values, ask=Mock(side_effect=setup.Cancelled))
            self.assertEqual(path.read_bytes(), before)

    def test_only_completed_exports_start_a_transfer_and_settings_are_one_shot(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            path = root / "sync.json"
            trajcli_sync.save_config(
                {"host": "cluster", "remote_dir": "~/exports", "local_dir": temp}, path
            )
            worker = setup.Downloads(root)
            child = Mock(pid=12345)
            child.poll.return_value = None
            worker.spawn = Mock(return_value=child)

            def record(second, suffix=""):
                return [
                    {
                        "window": 1,
                        "tty": "/dev/ttys001",
                        "title": f"TrajCLI · ASCII · 00:{second:02}{suffix}",
                    }
                ]

            with (
                patch.object(trajcli_sync, "config_path", return_value=path),
                patch.object(setup, "infer_route", return_value=None),
            ):
                for second in range(5):
                    worker.tick(record(second), second)
                worker.spawn.assert_not_called()
                worker.tick(record(5, " · export 1"), 5)
                self.assertNotIn("--watch", worker.spawn.call_args.args[0])
                self.assertNotIn("--configure", worker.spawn.call_args.args[0])
                worker.tick(record(6, " · export 1"), 6)
                self.assertEqual(worker.spawn.call_count, 1)
                # A later save coalesces behind the running transfer.
                worker.tick(record(7, " · export 2"), 7)
                self.assertEqual(worker.spawn.call_count, 1)
                child.poll.return_value = 0
                worker.tick(record(8, " · export 2"), 8)
                self.assertEqual(worker.spawn.call_count, 2)
                worker.tick(record(9, " · downloads 1 · export 2"), 9)
                self.assertIn("--configure", worker.spawn.call_args.args[0])
                self.assertIn("--gui", worker.spawn.call_args.args[0])
                calls = worker.spawn.call_count
                worker.tick(record(10, " · downloads 1 · export 2"), 10)
                self.assertEqual(worker.spawn.call_count, calls)
                worker.tick([], 11)
                worker.close()
                child.terminate.assert_not_called()
                child.kill.assert_not_called()


if __name__ == "__main__":
    unittest.main()
