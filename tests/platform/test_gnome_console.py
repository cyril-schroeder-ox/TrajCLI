"""Desktop-independent tests for shared Console settings and safe restoration."""

import contextlib
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import gnome_console as console


def title(second, mode="Braille"):
    return f"TrajCLI · {mode} · 00:{second:02}"


class Settings:
    def __init__(self, original=None):
        self.values = original or {"custom-font": None, "use-system-font": None}
        self.writes = []

    def snapshot(self):
        return self.values.copy()

    def font_settings(self):
        return {"custom-font": "TrajCLI Geometry 12", "use-system-font": False}

    def write(self, values):
        self.values = values.copy()
        self.writes.append(values.copy())


class ConsoleTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.state = Path(self.temp.name) / "appearance.json"
        self.desktop = Settings()
        self.worker = console.ConsoleCompanion(self.desktop, self.state)

    def start(self):
        self.worker.tick({"window-a": title(0)}, 0)
        self.worker.tick({"window-a": title(1)}, 1)

    def test_fontconfig_must_resolve_our_font_instead_of_a_silent_fallback(self):
        run = Mock(
            return_value=Mock(returncode=0, stdout="TrajCLIGeometryFineDots-Regular")
        )
        console.verify_font(run=run, which=lambda _: "/usr/bin/fc-match")
        self.assertEqual(run.call_args.args[0][-1], "TrajCLI Geometry Fine Dots")
        run.return_value.stdout = "DejaVuSansMono"
        with self.assertRaisesRegex(RuntimeError, "not selected by Fontconfig"):
            console.verify_font(run=run, which=lambda _: "/usr/bin/fc-match")
        with self.assertRaisesRegex(RuntimeError, "needs Fontconfig"):
            console.verify_font(run=run, which=lambda _: None)

    def test_refused_console_setting_is_reported_and_keeps_rollback_journal(self):
        self.worker.tick({"window-a": title(0)}, 0)
        self.desktop.write = Mock()  # Desktop refuses the requested preference.
        with self.assertRaisesRegex(RuntimeError, "did not select"):
            self.worker.tick({"window-a": title(1)}, 1)
        saved = json.loads(self.state.read_text())
        self.assertEqual(saved["original"], self.desktop.snapshot())

    def test_status_checks_desktop_health_as_well_as_the_systemd_process(self):
        from font_companion import write_health

        root = Path(self.temp.name)
        args = SimpleNamespace(install=False, status=True, stop=False, run=False)
        with (
            patch.object(
                console, "locations", return_value=(root, root / "unit", root)
            ),
            patch.object(console.subprocess, "run", return_value=Mock(returncode=0)),
            contextlib.redirect_stdout(io.StringIO()) as output,
        ):
            write_health(root, True, 1, None)
            self.assertEqual(console.main(args), 0)
            self.assertIn("font transaction(s) verified", output.getvalue())
            write_health(root, True, 0, "GNOME accessibility bus is unavailable")
            self.assertEqual(console.main(args), 1)
            self.assertIn("accessibility bus is unavailable", output.getvalue())

    def test_advancing_title_changes_console_only_and_restores_unset_defaults(self):
        self.worker.tick({"window-a": title(0)}, 0)
        self.assertEqual(self.desktop.writes, [])
        self.worker.tick({"window-a": title(1)}, 1)
        self.assertEqual(self.desktop.snapshot(), self.desktop.font_settings())
        saved = json.loads(self.state.read_text())
        self.assertEqual(
            saved["original"], {"custom-font": None, "use-system-font": None}
        )
        self.worker.tick({"window-a": "SSH shell"}, 2)
        self.assertEqual(self.desktop.snapshot(), saved["original"])

    def test_all_renderers_keep_one_console_font_transaction(self):
        self.start()
        for second, mode in enumerate(
            ("ASCII", "Quadrant", "Blocks", "FullHD", "Shaded", "Braille"), 2
        ):
            self.worker.tick({"window-a": title(second, mode)}, second)
        self.assertEqual(len(self.desktop.writes), 1)
        self.worker.tick({"window-a": "shell"}, 8)
        self.assertEqual(len(self.desktop.writes), 2)

    def test_parallel_windows_keep_font_until_last_viewer_stops(self):
        self.start()
        self.worker.tick({"window-a": title(2), "window-b": title(0, "Octant")}, 2)
        self.worker.tick({"window-b": title(1, "Octant")}, 3)
        self.assertEqual(len(self.desktop.writes), 1)
        self.worker.tick({"window-b": "shell"}, 4)
        self.assertEqual(len(self.desktop.writes), 2)

    def test_frozen_clock_expires_and_only_new_advances_reacquire(self):
        self.start()
        self.worker.tick({"window-a": title(1)}, 8)
        self.assertIsNone(self.worker.transaction)
        self.worker.tick({"window-a": title(1)}, 9)
        self.assertEqual(len(self.desktop.writes), 2)
        self.worker.tick({"window-a": title(2)}, 10)
        self.assertEqual(len(self.desktop.writes), 3)

    def test_manual_preference_change_is_not_overwritten(self):
        self.start()
        self.desktop.values = {
            "custom-font": "User Choice 14",
            "use-system-font": False,
        }
        self.worker.tick({"window-a": title(2)}, 2)
        self.worker.tick({"window-a": title(3)}, 3)
        self.worker.restore()
        self.assertEqual(self.desktop.values["custom-font"], "User Choice 14")
        self.assertEqual(len(self.desktop.writes), 1)
        self.worker.tick({}, 4)
        self.worker.tick({"window-a": title(0)}, 5)
        self.worker.tick({"window-a": title(1)}, 6)
        self.worker.restore()
        self.assertEqual(self.desktop.values["custom-font"], "User Choice 14")

    def test_crash_recovery_restores_original_custom_font_and_size(self):
        self.desktop.values = {
            "custom-font": "Monospace Bold 9",
            "use-system-font": False,
        }
        self.start()
        recovered = console.ConsoleCompanion(self.desktop, self.state)
        recovered.recover()
        self.assertEqual(self.desktop.values["custom-font"], "Monospace Bold 9")
        self.assertIsNone(json.loads(self.state.read_text()))

    def test_journal_precedes_write_and_survives_failed_restore(self):
        def fail(_values):
            self.assertTrue(self.state.exists())
            raise RuntimeError("desktop unavailable")

        self.start()
        self.desktop.write = fail
        with self.assertRaisesRegex(RuntimeError, "desktop unavailable"):
            self.worker.restore()
        self.assertIsNotNone(json.loads(self.state.read_text()))

    def test_other_modes_and_spoofed_commands_never_activate(self):
        for mode in ("stopped", "EvilFont", "$(injected)"):
            self.worker.tick({"w": title(0, mode)}, 0)
            self.worker.tick({"w": title(1, mode)}, 1)
        self.assertEqual(self.desktop.writes, [])

    def test_executable_identity_and_systemd_quoting(self):
        root = Path(self.temp.name)
        executable = root / "kgx"
        executable.touch()
        process = root / "123"
        process.mkdir()
        (process / "exe").symlink_to(executable)
        self.assertTrue(console.is_console_process(123, root))
        self.assertFalse(console.is_console_process(999, root))
        self.assertEqual(
            console.systemd_quote("/a b/100%/$viewer"), '"/a b/100%%/$$viewer"'
        )

    def test_user_service_uses_xdg_paths_and_preflights_before_writes(self):
        home = Path(self.temp.name)
        env = {"XDG_DATA_HOME": str(home / "my data")}
        run = Mock()
        root, unit = console.install(ROOT, home, env, run, desktop_factory=Mock())
        self.assertTrue((root / "bin/gnome_console.py").exists())
        self.assertIn('"' + str(root / "bin/trajcli-font-companion") + '"', unit.read_text())
        self.assertIn("PartOf=graphical-session.target", unit.read_text())
        self.assertEqual(
            run.call_args.args[0],
            ["systemctl", "--user", "enable", "--now", console.SERVICE],
        )
        before = list(home.rglob("*"))
        with self.assertRaisesRegex(RuntimeError, "missing GI"):
            console.install(
                ROOT,
                home,
                env,
                run,
                desktop_factory=Mock(side_effect=RuntimeError("missing GI")),
            )
        self.assertEqual(list(home.rglob("*")), before)

    def test_explicit_false_settings_are_distinguished_from_unset_defaults(self):
        class Variant:
            def __bool__(self):
                return False

            def unpack(self):
                return False

        desktop = console.Desktop.__new__(console.Desktop)
        desktop.settings = Mock()
        desktop.settings.get_user_value.side_effect = [None, Variant()]
        self.assertEqual(
            desktop.snapshot(), {"custom-font": None, "use-system-font": False}
        )

    def test_window_observer_only_requests_console_top_level_names(self):
        desktop = console.Desktop.__new__(console.Desktop)
        desktop.GLib = Mock()
        desktop.GLib.MainContext.default.return_value.pending.return_value = False
        desktop.Atspi = Mock()
        desktop.Atspi.Role.FRAME = 1
        desktop.Atspi.Role.WINDOW = 2
        root = desktop.Atspi.get_desktop.return_value
        root.get_child_count.return_value = 2
        other, kgx = Mock(), Mock()
        other.get_process_id.return_value = 5
        kgx.get_process_id.return_value = 8
        kgx.get_child_count.return_value = 1
        window = kgx.get_child_at_index.return_value
        window.path = "/window/stable"
        window.get_role.return_value = 1
        window.get_name.return_value = title(1)
        root.get_child_at_index.side_effect = [other, kgx]
        with patch.object(
            console, "is_console_process", side_effect=lambda pid: pid == 8
        ):
            self.assertEqual(desktop.windows(), {"8:/window/stable": title(1)})
        other.get_name.assert_not_called()
        other.get_child_count.assert_not_called()
        window.get_child_at_index.assert_not_called()

    def test_linux_installer_dispatches_to_console_or_reports_missing_dependencies(
        self,
    ):
        from test_terminal_setup import installer

        with (
            patch.object(sys, "platform", "linux"),
            patch.object(
                console,
                "install",
                return_value=(Path(self.temp.name), Path(self.temp.name) / "unit"),
            ) as setup,
        ):
            run = Mock(return_value=Mock(returncode=0))
            installer.setup_terminal(
                ROOT,
                Path(self.temp.name),
                {},
                run,
                lambda name: name,
                terminal_app="gnome-console",
            )
            setup.assert_called_once_with(
                ROOT, home=Path(self.temp.name), environ={}, run=run
            )
            setup.side_effect = RuntimeError("missing desktop API")
            with self.assertRaisesRegex(RuntimeError, "missing desktop API"):
                installer.setup_terminal(
                    ROOT,
                    Path(self.temp.name),
                    {},
                    run,
                    lambda name: name,
                    terminal_app="gnome-console",
                )


class ShellPathTests(unittest.TestCase):
    def test_default_full_install_provides_pv_without_manual_path_or_symlink_work(self):
        from test_terminal_setup import installer

        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp).resolve()
            binary = home / "compiled-viewer"
            binary.write_bytes(b"fixture executable")
            with (
                patch.object(installer.Path, "home", return_value=home),
                patch.object(installer.shutil, "which", return_value=None),
                patch.object(installer, "setup_mac_viewer"),
                patch.dict(installer.os.environ, {"SHELL": "/bin/bash"}),
            ):
                installer.main(["--binary", str(binary)])
            self.assertTrue((home / ".local/bin/trajcli").is_symlink())
            env = {"PATH": "/usr/bin:/bin", "HOME": str(home)}
            startup = (home / ".bashrc").read_text()
            result = subprocess.run(
                ["/bin/sh", "-c", startup + "\ncommand -v trajcli"],
                env=env,
                text=True,
                capture_output=True,
                check=True,
            )
            self.assertEqual(result.stdout.strip(), str(home / ".local/bin/trajcli"))

    def test_zsh_setup_is_idempotent_and_literal_even_with_shell_metacharacters(self):
        from test_terminal_setup import installer

        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            target = home / 'bin spaces $(echo bad) `echo bad` * : "quotes"'
            env = {"SHELL": "/bin/zsh", "ZDOTDIR": str(home / "zsh config")}
            files = installer.setup_shell_path(target, home, env)
            first = files[0].read_text()
            installer.setup_shell_path(target, home, env)
            self.assertEqual(first, files[0].read_text())
            # Execute the actual generated shell code; substitutions must stay literal.
            result = subprocess.run(
                ["/bin/sh", "-c", first + '\nprintf "%s" "$PATH"'],
                env={"PATH": "/usr/bin:/bin"},
                capture_output=True,
                text=True,
                check=True,
            )
            self.assertEqual(result.stdout, str(target.resolve()) + ":/usr/bin:/bin")

    def test_bash_preserves_existing_startup_content_and_configures_login_too(self):
        from test_terminal_setup import installer

        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            (home / ".bashrc").write_text("# user configuration\n")
            (home / ".bash_profile").write_text("# custom login")
            files = installer.setup_shell_path(
                home / ".local/bin", home, {"SHELL": "/bin/bash"}
            )
            self.assertEqual(files, [home / ".bashrc", home / ".bash_profile"])
            self.assertTrue(files[0].read_text().startswith("# user configuration\n"))
            self.assertTrue(files[1].read_text().startswith("# custom login\n"))


if __name__ == "__main__":
    unittest.main()
