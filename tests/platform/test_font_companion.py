"""Exercise the appearance state machine without controlling a real Terminal."""

import contextlib
import io
import json
import plistlib
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import font_companion as fonts
from macos_terminal import FONT_NAME, FONT_NAME_12


def record(
    second=0, *, tty="/dev/ttys001", window=5, font="SFMono-Regular", title=None
):
    return {
        "window": window,
        "tty": tty,
        "font": font,
        "size": 14,
        "title": title
        if title is not None
        else f"shell — ProteinView · Braille · {second // 60:02}:{second % 60:02} — 180x40",
    }


class FontPresenceTests(unittest.TestCase):
    def test_fitted_twelve_point_font_is_used_and_original_appearance_restored(self):
        change = Mock()
        worker = fonts.Companion(change, font_size=12)
        worker.tick([record()], 0)
        worker.tick([record(1)], 1)
        self.assertEqual(change.call_args.args[1:], (FONT_NAME_12, 12))
        worker.tick([record(2, font=FONT_NAME_12)], 2)
        self.assertEqual(change.call_count, 1)
        worker.tick([record(title="shell", font=FONT_NAME_12)], 3)
        self.assertEqual(change.call_args.args[1:], ("SFMono-Regular", 14))
        self.assertFalse(worker.active)
        with patch.object(fonts, "terminal", return_value=FONT_NAME_12) as terminal:
            fonts.change_font(record(), FONT_NAME_12, 12)
            self.assertEqual(terminal.call_args.args[1], FONT_NAME_12)

    def test_font_stays_selected_across_every_renderer_and_inactive_tabs(self):
        change = Mock()
        worker = fonts.Companion(change)
        worker.tick([record(0)], 0)
        worker.tick([record(1)], 1)
        for second, mode in enumerate(
            ("ASCII", "FineDots", "Quadrant", "Blocks", "FullHD", "Shaded", "Octant", "Braille"), 2
        ):
            worker.tick(
                [
                    record(
                        second,
                        font=FONT_NAME,
                        title=f"ProteinView · {mode} · 00:{second:02}",
                    )
                ],
                second,
            )
        inactive = record(font=FONT_NAME, title="")
        inactive["selected"] = False
        worker.tick([inactive], 30)
        self.assertEqual(change.call_count, 1)
        worker.tick([record(title="shell", font=FONT_NAME)], 31)
        self.assertEqual(change.call_args.args[1:], ("SFMono-Regular", 14))

    def test_viewer_size_preference_restores_the_original_shell_size(self):
        change=Mock(); worker=fonts.Companion(change,font_size=10)
        worker.tick([record()],0);worker.tick([record(1)],1)
        self.assertEqual(change.call_args.args[1:],(FONT_NAME,10))
        shown=record(2,font=FONT_NAME);shown["size"]=10
        worker.tick([shown],2)
        worker.tick([record(title="shell",font=FONT_NAME)],3)
        self.assertEqual(change.call_args.args[1:],("SFMono-Regular",14))
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);p=root/"font-settings.json"
            self.assertIsNone(fonts.read_font_size(root))
            p.write_text('{"font_size":10}')
            self.assertEqual(fonts.read_font_size(root),10)
            for value in (True,0,100,11.5):
                p.write_text(json.dumps({"font_size":value}))
                with self.assertRaises(RuntimeError):fonts.read_font_size(root)

    def test_status_reports_actual_switching_health_instead_of_only_a_running_process(
        self,
    ):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            running = Mock(returncode=0, stdout="state = running")
            with (
                patch.object(fonts.sys, "platform", "darwin"),
                patch.object(
                    fonts, "locations", return_value=(root, root / "agent.plist")
                ),
                patch.object(fonts.subprocess, "run", return_value=running),
                contextlib.redirect_stdout(io.StringIO()) as output,
            ):
                fonts.write_health(root, True, 1, None)
                self.assertEqual(fonts.main(["--status"]), 0)
                self.assertIn("1 selected tab(s) verified", output.getvalue())
                fonts.write_health(root, True, 0, "Terminal permission denied")
                self.assertEqual(fonts.main(["--status"]), 1)
                self.assertIn("Terminal permission denied", output.getvalue())
                data = json.loads((root / "health.json").read_text())
                self.assertNotIn("tty", data)
                data["checked_at"] = time.time() - 30
                (root / "health.json").write_text(json.dumps(data))
                self.assertEqual(fonts.main(["--status"]), 1)
                self.assertIn("stale", output.getvalue())

    def test_update_waits_until_the_previous_launchagent_is_unregistered(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(fonts.sys, "platform", "darwin"),
            patch("terminal_font.sys.platform", "darwin"),
        ):
            fonts.install(ROOT, Path(temp), run=Mock())
            stopping = iter([0, 0, 113])

            def run(command, **_kwargs):
                return Mock(returncode=next(stopping) if command[1] == "print" else 0)

            calls = Mock(side_effect=run)
            with patch.object(fonts.time, "sleep") as sleep:
                fonts.install(ROOT, Path(temp), run=calls)
            self.assertEqual(sleep.call_count, 2)
            self.assertEqual(
                [c.args[0][1] for c in calls.call_args_list],
                ["bootout", "print", "print", "print", "bootstrap"],
            )

    def test_existing_ssh_title_activates_and_exit_restores_exact_font(self):
        change = Mock()
        worker = fonts.Companion(change)
        worker.tick([record()], 0)
        change.assert_not_called()
        worker.tick([record(1)], 1)
        self.assertEqual(change.call_args.args[1:], (FONT_NAME, 14))
        worker.tick([record(2, font=FONT_NAME)], 2)
        self.assertEqual(change.call_count, 1)
        worker.tick([record(title="user@hpc", font=FONT_NAME)], 3)
        self.assertEqual(change.call_args.args[1:], ("SFMono-Regular", 14))
        self.assertFalse(worker.active)

    def test_frozen_titles_expire_without_immediately_reacquiring(self):
        change = Mock()
        worker = fonts.Companion(change)
        worker.tick([record()], 0)
        worker.tick([record(1)], 1)
        worker.tick([record(1, font=FONT_NAME)], 8)
        self.assertFalse(worker.active)
        self.assertEqual(change.call_count, 2)
        for now in range(9, 20):
            worker.tick([record(1)], now)
        self.assertEqual(change.call_count, 2)
        worker.tick([record(2)], 20)
        self.assertEqual(change.call_count, 3)

    def test_switching_tabs_and_parallel_windows_never_change_the_wrong_tty(self):
        change = Mock()
        worker = fonts.Companion(change)
        worker.tick([record(), record(0, tty="/dev/ttys002", window=8)], 0)
        worker.tick([record(1), record(1, tty="/dev/ttys002", window=8)], 1)
        self.assertEqual(len(worker.active), 2)
        worker.tick([record(2, tty="/dev/ttys002", window=8, font=FONT_NAME)], 2)
        self.assertEqual(change.call_args.args[0]["tty"], "/dev/ttys001")
        self.assertEqual(change.call_args.args[0]["window"], 5)
        self.assertEqual(len(worker.active), 1)
        worker.close()
        self.assertFalse(worker.active)

    def test_user_font_override_is_preserved_until_the_viewer_exits(self):
        change = Mock()
        worker = fonts.Companion(change)
        worker.tick([record()], 0)
        worker.tick([record(1)], 1)
        worker.tick([record(2, font="Menlo-Regular")], 2)
        worker.tick([record(3, font="Menlo-Regular")], 3)
        self.assertEqual(change.call_count, 1)
        worker.tick([record(title="shell", font="Menlo-Regular")], 4)
        worker.tick([record(0, font="Menlo-Regular")], 5)
        worker.tick([record(1, font="Menlo-Regular")], 6)
        self.assertEqual(change.call_count, 2)
        self.assertEqual(change.call_args.args[0]["font"], "Menlo-Regular")

    def test_remote_titles_are_data_and_cannot_choose_fonts_or_execute_commands(self):
        for text in (
            "pv path",
            "ProteinView · stopped",
            "$(osascript injected)",
            "ProteinView · Braille · 00:99",
            "ProteinView · EvilFont · 00:01",
        ):
            self.assertIsNone(fonts.presence(text))
        self.assertEqual(fonts.presence(record(61)["title"]), ("Braille", 61))
        self.assertEqual(fonts.presence("ProteinView · Shaded · 00:02"), ("Shaded", 2))

    def test_original_font_is_journalled_before_the_change_and_recovered(self):
        with tempfile.TemporaryDirectory() as temp:
            state = Path(temp) / "state.json"

            def change(saved, font, size, **kwargs):
                if font == FONT_NAME:
                    self.assertEqual(
                        json.loads(state.read_text())[0]["font"], "SFMono-Regular"
                    )

            worker = fonts.Companion(change, state)
            worker.tick([record()], 0)
            worker.tick([record(1)], 1)
            denied = Mock(side_effect=RuntimeError("permission denied"))
            recovered = fonts.Companion(denied, state)
            with self.assertRaises(RuntimeError):
                recovered.recover()
            self.assertEqual(len(json.loads(state.read_text())), 1)
            recovered.change = Mock()
            recovered.recover()
            self.assertEqual(recovered.change.call_args.kwargs, {"recover": True})
            self.assertEqual(json.loads(state.read_text()), [])

    def test_unsupported_font_switch_is_not_retried_for_every_clock_tick(self):
        change = Mock(side_effect=RuntimeError("shared profile"))
        worker = fonts.Companion(change)
        worker.tick([record()], 0)
        with self.assertRaises(RuntimeError):
            worker.tick([record(1)], 1)
        worker.tick([record(2)], 2)
        self.assertFalse(worker.active)
        self.assertEqual(change.call_count, 1)

    def test_transient_timeout_retries_without_permanently_blocking_the_tab(self):
        change = Mock(side_effect=[fonts.subprocess.TimeoutExpired("osascript", 5), None, None])
        worker = fonts.Companion(change, font_size=10)
        worker.tick([record()], 0)
        with self.assertRaises(fonts.subprocess.TimeoutExpired):
            worker.tick([record(1)], 1)
        worker.tick([record(2)], 2)
        self.assertEqual(change.call_count, 1)
        worker.tick([record(6)], 6)
        self.assertEqual(change.call_count, 2)
        shown = record(7, font=FONT_NAME)
        shown["size"] = 10
        worker.tick([shown], 7)
        self.assertTrue(worker.active)
        self.assertFalse(worker.blocked)
        worker.tick([record(title="shell", font=FONT_NAME)], 8)
        self.assertEqual(change.call_args.args[1:], ("SFMono-Regular", 14))

    def test_timeout_that_completed_is_adopted_and_manual_override_is_respected(self):
        for observed, expected_calls, active in ((FONT_NAME, 1, True), ("Menlo-Regular", 1, False)):
            change = Mock(side_effect=fonts.subprocess.TimeoutExpired("osascript", 5))
            worker = fonts.Companion(change, font_size=10)
            worker.tick([record()], 0)
            with self.assertRaises(fonts.subprocess.TimeoutExpired):
                worker.tick([record(1)], 1)
            shown = record(2, font=observed)
            shown["size"] = 10
            worker.tick([shown], 2)
            self.assertEqual(change.call_count, expected_calls)
            self.assertEqual(bool(worker.active), active)

    def test_standalone_installer_needs_no_local_viewer_or_rust_build(self):
        with (
            tempfile.TemporaryDirectory(prefix="font home ") as temp,
            patch.object(fonts.sys, "platform", "darwin"),
            patch("terminal_font.sys.platform", "darwin"),
        ):
            run = Mock()
            root, plist = fonts.install(
                ROOT, Path(temp), python=sys.executable, run=run
            )
            config = plistlib.loads(plist.read_bytes())
            self.assertEqual(config["Label"], fonts.LABEL)
            self.assertTrue(config["RunAtLoad"])
            self.assertEqual(config["ProgramArguments"][-1], "--run")
            self.assertTrue((root / "bin/macos_terminal.py").is_file())
            self.assertTrue(
                (Path(temp) / "Library/Fonts/ProteinViewGeometry-Regular.ttf").is_file()
            )
            self.assertFalse((root / "bin/proteinview").exists())
            self.assertEqual(run.call_args.args[0][:2], ["launchctl", "bootstrap"])
            # Updating from the installed bundle also works; no repository needed.
            fonts.install(root, Path(temp), python=sys.executable, run=run)
            self.assertEqual(run.call_count, 4)

    def test_installer_rejects_linux_before_writing_files(self):
        with (
            tempfile.TemporaryDirectory() as temp,
            patch.object(fonts.sys, "platform", "linux"),
        ):
            with self.assertRaises(RuntimeError):
                fonts.install(ROOT, Path(temp))
            self.assertEqual(list(Path(temp).iterdir()), [])


if __name__ == "__main__":
    unittest.main()
