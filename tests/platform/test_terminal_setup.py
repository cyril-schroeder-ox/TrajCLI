"""Git-checkout terminal setup: portable paths, client-side preflight and dispatch."""

import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
spec = importlib.util.spec_from_file_location(
    "pv_terminal_installer", ROOT / "scripts/install.py"
)
installer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(installer)
import font_companion
import terminal_font


class TerminalSetupTests(unittest.TestCase):
    def test_mac_fonts_are_registered_only_at_the_real_user_destination(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(sys, "platform", "darwin"):
            folder=Path(temp)/"fonts"
            with patch("macos_terminal.register_fonts") as register:
                terminal_font.install_terminal_fonts(ROOT,folder)
                register.assert_not_called()
            with patch.object(terminal_font,"user_font_directory",return_value=folder), patch("macos_terminal.register_fonts") as register:
                installed=terminal_font.install_terminal_fonts(ROOT,folder)
                register.assert_called_once_with(installed)

    def test_fitted_faces_cover_every_even_size_and_restore_lists_share_one_inventory(self):
        import macos_terminal
        self.assertEqual(set(name.removesuffix(".ttf") for name in terminal_font.FONT_FILES),set(macos_terminal.MANAGED_FONT_NAMES))
        for size in range(6,21,2):
            name=macos_terminal.font_for_size(size)
            self.assertIn(name,macos_terminal.MANAGED_FONT_NAMES)
            self.assertTrue((ROOT/"assets/fonts"/(name+".ttf")).is_file())
            self.assertIn('"'+name+'"',macos_terminal.SCRIPT)
        for size in (6,8,12,14,16,18):
            self.assertIn(str(size),macos_terminal.font_for_size(size))
        self.assertEqual(macos_terminal.font_for_size(20),macos_terminal.FONT_NAME)

    def test_known_project_font_upgrade_keeps_a_backup_and_refuses_unknown_files(self):
        import hashlib
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);source=root/"new.ttf";source.write_bytes(b"new owned font")
            folder=root/"fonts";folder.mkdir();target=folder/terminal_font.FINE_FONT_FILE
            target.write_bytes(b"old owned font")
            digest=hashlib.sha256(target.read_bytes()).hexdigest()
            with patch.dict(terminal_font.OWNED_PREVIOUS,{terminal_font.FINE_FONT_FILE:{digest}}):
                terminal_font.install_terminal_font(source,folder,filename=terminal_font.FINE_FONT_FILE)
            self.assertEqual(target.read_bytes(),source.read_bytes())
            self.assertEqual(next(folder.glob("*.previous-*")).read_bytes(),b"old owned font")
            target.write_bytes(b"unknown user font")
            with self.assertRaises(RuntimeError):terminal_font.install_terminal_font(source,folder,filename=terminal_font.FINE_FONT_FILE)
            self.assertEqual(target.read_bytes(),b"unknown user font")

    def test_linux_user_paths_follow_xdg_and_ignore_relative_values(self):
        with patch.object(sys, "platform", "linux"):
            home = Path("/home/test-scientist")
            for value in (None, "", "relative/data"):
                env = {} if value is None else {"XDG_DATA_HOME": value}
                self.assertEqual(
                    terminal_font.user_font_directory(home, env),
                    home / ".local/share/fonts/ProteinView",
                )
            self.assertEqual(
                terminal_font.user_font_directory(
                    home, {"XDG_DATA_HOME": "/data/user fonts"}
                ),
                Path("/data/user fonts/fonts/ProteinView"),
            )

    def test_linux_setup_installs_only_the_bundled_font_and_refreshes_that_directory(
        self,
    ):
        with (
            tempfile.TemporaryDirectory(prefix="linux fonts ") as temp,
            patch.object(sys, "platform", "linux"),
        ):
            home = Path(temp)
            data = home / "XDG data"
            run = Mock(return_value=Mock(returncode=0))
            installer.setup_terminal(
                ROOT,
                home,
                {"XDG_DATA_HOME": str(data)},
                run,
                lambda name: "/usr/bin/fc-cache" if name == "fc-cache" else None,
            )
            destination = data / "fonts/ProteinView/ProteinViewGeometry-Regular.ttf"
            self.assertEqual(
                destination.read_bytes(),
                (ROOT / "assets/fonts/ProteinViewGeometry-Regular.ttf").read_bytes(),
            )
            run.assert_called_once_with(
                ["/usr/bin/fc-cache", "-f", str(destination.parent)],
                capture_output=True,
                text=True,
            )
            self.assertFalse((home / ".local/lib/proteinview/bin/proteinview").exists())
            self.assertFalse((home / "Library").exists())

    def test_linux_without_fontconfig_reports_the_manual_step(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(sys, "platform", "linux"),
            patch("sys.stdout", new_callable=io.StringIO) as output,
        ):
            run = Mock()
            installer.setup_terminal(ROOT, Path(temp), {}, run, lambda _: None)
            run.assert_not_called()
            self.assertIn("fc-cache is unavailable", output.getvalue())
            self.assertIn("automatic setup unavailable", output.getvalue())

    def test_fontconfig_failure_reports_the_installed_path(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(sys, "platform", "linux"),
        ):
            run = Mock(return_value=Mock(returncode=1, stderr="cache write failed"))
            with self.assertRaisesRegex(
                RuntimeError, "Font installed at .*fc-cache failed"
            ):
                installer.setup_terminal(
                    ROOT, Path(temp), {}, run, lambda _: "/usr/bin/fc-cache"
                )

    def test_mac_setup_dispatches_to_the_existing_ssh_companion(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(sys, "platform", "darwin"),
            patch.object(
                font_companion,
                "install",
                return_value=(Path(temp), Path(temp) / "agent.plist"),
            ) as setup,
        ):
            run = Mock()
            installer.setup_terminal(ROOT, Path(temp), {}, run)
            setup.assert_called_once_with(ROOT, home=Path(temp), run=run)
            run.assert_not_called()

    def test_terminal_only_git_command_never_builds_or_installs_a_viewer(self):
        with (
            patch.object(installer, "validate_terminal_setup"),
            patch.object(installer, "setup_terminal") as setup,
            patch.object(installer, "setup_sync") as sync,
            patch.object(installer.subprocess, "run") as run,
        ):
            installer.main(["--terminal-only"])
            setup.assert_called_once_with(ROOT)
            sync.assert_called_once()
            run.assert_not_called()

    def test_remote_terminal_setup_is_rejected_before_writing(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(sys, "platform", "linux"),
        ):
            with self.assertRaisesRegex(RuntimeError, "outside SSH"):
                installer.setup_terminal(
                    ROOT, Path(temp), {"SSH_CONNECTION": "test connection"}
                )
            self.assertEqual(list(Path(temp).iterdir()), [])

    def test_font_registration_delay_does_not_kill_the_mac_companion(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(sys, "platform", "darwin"),
            patch.object(
                font_companion,
                "locations",
                return_value=(Path(temp), Path(temp) / "agent.plist"),
            ),
            patch.object(
                font_companion, "font_available", side_effect=[False, True]
            ) as available,
            patch.object(font_companion, "terminal_tabs", return_value=[]) as tabs,
        ):
            handlers = {}
            sleeps = []

            def sleep(_seconds):
                sleeps.append(1)
                if len(sleeps) == 2:
                    handlers[font_companion.signal.SIGTERM](0, None)

            with (
                patch.object(
                    font_companion.signal,
                    "signal",
                    side_effect=lambda sig, handler: handlers.update({sig: handler}),
                ),
                patch.object(font_companion.time, "sleep", side_effect=sleep),
            ):
                self.assertEqual(font_companion.main(["--run"]), 0)
            self.assertEqual(available.call_count, 2)
            tabs.assert_called_once()


if __name__ == "__main__":
    unittest.main()
