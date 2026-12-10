import importlib.util
import os
import sys
import tempfile
import unittest
from importlib.machinery import SourceFileLoader
from pathlib import Path
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))


def module(name, path):
    loader = SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    result = importlib.util.module_from_spec(spec)
    loader.exec_module(result)
    return result


install = module("pv_installer", ROOT / "scripts/install.py")
font = module("pv_terminal", ROOT / "scripts/trajcli-terminal")


class InstallationTests(unittest.TestCase):
    def setUp(self):
        # A machine's unrelated trajcli utility must not affect isolated prefix tests.
        finder = patch.object(install.shutil, "which", return_value=None)
        finder.start()
        self.addCleanup(finder.stop)
        mac_setup = patch.object(install, "setup_mac_viewer")
        mac_setup.start()
        self.addCleanup(mac_setup.stop)

    def test_no_short_name_skips_existing_trajcli(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "compiled viewer"
            binary.write_bytes(b"fixture executable")
            prefix = root / "install"
            existing = root / "elsewhere" / "trajcli"
            existing.parent.mkdir()
            existing.write_text("existing community utility")
            with patch.object(install.shutil, "which", return_value=str(existing)):
                install.main(
                    [
                        "--prefix",
                        str(prefix),
                        "--binary",
                        str(binary),
                        "--no-short-name",
                        "--no-path-update",
                    ]
                )
            self.assertFalse((prefix / "bin/trajcli").exists())
            self.assertEqual(existing.read_text(), "existing community utility")
            self.assertTrue((prefix / "lib/trajcli/bin/trajcli-md").is_file())

    def test_installs_into_paths_with_spaces_and_retains_existing_commands(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "compiled viewer"
            binary.write_bytes(b"fixture executable")
            native = root / "libtrajcli_native.so"
            native.write_bytes(b"fixture native library")
            prefix = root / "install with spaces"
            install.main(
                [
                    "--prefix",
                    str(prefix),
                    "--binary",
                    str(binary),
                    "--short-name",
                    "--no-path-update",
                ]
            )
            self.assertEqual(
                (prefix / "bin/trajcli").resolve(),
                (prefix / "lib/trajcli/bin/trajcli-md").resolve(),
            )
            self.assertEqual(
                (prefix / "lib/trajcli/bin/trajcli").read_bytes(), binary.read_bytes()
            )
            self.assertEqual((prefix / "lib/trajcli/bin/libtrajcli_native.so").read_bytes(), native.read_bytes())
            install.main(
                [
                    "--prefix",
                    str(prefix),
                    "--binary",
                    str(binary),
                    "--short-name",
                    "--no-path-update",
                ]
            )
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "bin").mkdir()
            trajcli = root / "bin/trajcli"
            trajcli.write_text("existing community utility")
            with self.assertRaises(SystemExit):
                install.main(
                    [
                        "--prefix",
                        str(root),
                        "--binary",
                        str(trajcli),
                        "--short-name",
                        "--no-path-update",
                    ]
                )
            self.assertEqual(trajcli.read_text(), "existing community utility")


class FontWrapperTests(unittest.TestCase):
    def run_wrapper(self, side_effect=None):
        child = Mock()
        child.wait.return_value = 7
        with (
            patch.object(
                font.sys,
                "argv",
                ["trajcli-terminal", "--", "literal command", "$(not a shell)"],
            ),
            patch.dict(os.environ, {"TERM_PROGRAM": "Apple_Terminal"}),
            patch.object(font.sys.stdin, "isatty", return_value=True),
            patch.object(font.os, "ttyname", return_value="/dev/test-tty"),
            patch.object(font, "font_available", return_value=True),
            patch.object(
                font,
                "terminal",
                side_effect=[
                    "Menlo-Regular\n14",
                    "TrajCLIGeometry-Regular",
                    "Menlo-Regular",
                ],
            ) as terminal,
            patch.object(
                font.subprocess, "Popen", side_effect=side_effect, return_value=child
            ) as popen,
            patch.object(font.signal, "signal"),
        ):
            if side_effect:
                with self.assertRaises(OSError):
                    font.main()
            else:
                self.assertEqual(font.main(), 7)
                self.assertEqual(
                    popen.call_args.args[0], ["literal command", "$(not a shell)"]
                )
                self.assertEqual(
                    popen.call_args.kwargs["env"]["TRAJCLI_FONT_ACTIVE"], "1"
                )
            self.assertEqual(
                terminal.call_args_list[-1].args,
                ("/dev/test-tty", "Menlo-Regular", "14"),
            )
            self.assertEqual(terminal.call_args_list[1].args,
                             ("/dev/test-tty", font.font_for_size(14), "14"))

    def test_restores_exact_font_and_size_after_normal_exit(self):
        self.run_wrapper()

    def test_restores_font_when_child_cannot_start(self):
        self.run_wrapper(OSError("missing command"))


class FontInstallationTests(unittest.TestCase):
    def test_opt_in_font_install_is_idempotent_and_preserves_conflicting_files(self):
        from terminal_font import install_terminal_font

        with (
            tempfile.TemporaryDirectory() as directory,
            patch("terminal_font.sys.platform", "darwin"),
        ):
            root = Path(directory)
            source = root / "bundled.ttf"
            source.write_bytes(b"own geometric font")
            target = install_terminal_font(source, root / "Fonts")
            self.assertEqual(target.read_bytes(), source.read_bytes())
            self.assertEqual(install_terminal_font(source, root / "Fonts"), target)
            target.write_bytes(b"unrelated font")
            with self.assertRaises(RuntimeError):
                install_terminal_font(source, root / "Fonts")
            self.assertEqual(target.read_bytes(), b"unrelated font")


if __name__ == "__main__":
    unittest.main()
