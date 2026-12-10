import io
import importlib.util
from importlib.machinery import SourceFileLoader
import json
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch, Mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import mac_launcher as launcher
import install


class TerminalInput(io.StringIO):
    def isatty(self):
        return True


class LauncherTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        environment = patch.dict(os.environ, {"XDG_CONFIG_HOME": str(self.root / "config")})
        environment.start()
        self.addCleanup(environment.stop)

    def route(self, args, reply=""):
        return launcher.route(args, self.root / "install with spaces", platform="darwin",
                              stream=TerminalInput(reply), output=io.StringIO())

    def test_local_and_quit_menu(self):
        self.assertEqual(self.route([], "1\n"), {"mode": "local", "args": ["--local"]})
        self.assertEqual(self.route([], "q\n"), {"mode": "cancel"})
        self.assertEqual(self.route(["/some local/file.pdb"])["args"], ["/some local/file.pdb"])
        self.assertFalse(launcher.settings_path().exists())

    def test_remote_paths_are_preserved_without_local_inspection(self):
        path = "/not on this Mac/sim 'quoted'/production.tpr"
        trajectory = "/remote/rep*.xtc"
        with patch.object(Path, "is_file", side_effect=AssertionError("No local path checks")):
            result = self.route(["--remote", "tokyo", path, trajectory, "--plan"])
        self.assertEqual(result["mode"], "remote")
        self.assertIn(path, result["command"])
        self.assertIn(trajectory, result["command"])
        self.assertNotIn("--plan", result["command"])

    def test_remote_menu_remembers_only_host_and_path(self):
        result = self.route([], "2\ntokyo\n~/simulation\n\n")
        self.assertIn("~/simulation", result["command"])
        self.assertEqual(launcher.load_settings(), {"remote_host": "tokyo", "remote_path": "~/simulation"})
        self.assertEqual(launcher.settings_path().stat().st_mode & 0o777, 0o600)
        self.assertIn("~/simulation", self.route([], "2\n\n\n\n")["command"])

    def test_ssh_config_passes_to_normal_ssh(self):
        result = self.route(["--remote=tokyo", "--ssh-config", "/tmp/config with spaces", "/data/input.pdb"])
        self.assertIn("/tmp/config with spaces", result["command"])

    def test_rejects_invalid_modes_and_hosts(self):
        for args in [["--remote", "bad host", "/x"], ["--remote=-x", "/x"],
                     ["--remote", "tokyo", "--local", "/x"], ["--ssh-config", "/tmp/a"]]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                self.route(args)

    def test_noninteractive_empty_launch_does_not_prompt(self):
        self.assertEqual(launcher.route([], self.root, platform="darwin", stream=io.StringIO()), {"mode": "local", "args": []})
        self.assertEqual(launcher.route([], self.root, platform="linux", stream=TerminalInput()), {"mode": "local", "args": []})

    def test_real_terminal_edits_typed_and_remembered_paths(self):
        for default, keys, expected in (
            ("", b"abc\x1b[D\x7fZ\x1b[C\n", "aZc"),
            ("/remote/run1", b"\x1b[A\x1b[D\x1b[C\x7f2\n", "/remote/run2"),
            ("/remote/run1", b"\x1b[A\x1b[B/new/path\n", "/new/path"),
            ("/remote/run1", b"\x15/new/path\n", "/new/path"),
            ("/remote/run1", b"\n", "/remote/run1"),
        ):
            with self.subTest(default=default, keys=keys):
                master, slave = pty.openpty()
                code = ("import json,sys;sys.path.insert(0,sys.argv[1]);"
                        "from mac_launcher import answer;"
                        "value=answer('Path',sys.argv[2],sys.stdin,sys.stdout);"
                        "print('\\nRESULT='+json.dumps(value),flush=True)")
                process = subprocess.Popen([sys.executable, "-c", code, str(ROOT / "scripts"), default],
                                           stdin=slave, stdout=slave, stderr=slave,
                                           env=dict(os.environ, TERM="xterm-256color"), start_new_session=True)
                os.close(slave)
                transcript = b""
                try:
                    deadline = time.monotonic() + 5
                    sent = False
                    while time.monotonic() < deadline and b"RESULT=" not in transcript:
                        if select.select([master], [], [], .1)[0]:
                            try:
                                chunk = os.read(master, 65536)
                            except OSError:
                                break
                            if not chunk:
                                break
                            transcript += chunk
                            if not sent and b"Path" in transcript:
                                os.write(master, keys)
                                sent = True
                    self.assertIn(b"RESULT=", transcript, transcript)
                    value = transcript.split(b"RESULT=", 1)[1].splitlines()[0]
                    self.assertEqual(json.loads(value), expected, transcript)
                    self.assertEqual(process.wait(timeout=2), 0)
                finally:
                    if process.poll() is None:
                        process.kill()
                    process.wait()
                    os.close(master)

    def test_ollama_missing_does_not_break_viewer_or_download(self):
        with patch.object(launcher.urllib.request, "build_opener") as opener, \
             patch.object(launcher.shutil, "which", return_value=None), \
             patch.object(Path, "is_file", return_value=False), \
             patch.object(launcher.subprocess, "Popen") as process:
            opener.return_value.open.side_effect = OSError("not running")
            self.assertFalse(launcher.start_ollama({}))
            process.assert_not_called()

    def test_custom_endpoint_is_not_contacted_by_auto_start(self):
        with patch.dict(os.environ, {"TRAJCLI_OLLAMA_URL": "http://external.example:11434"}), \
             patch.object(launcher.urllib.request, "build_opener") as opener:
            self.assertFalse(launcher.start_ollama({}))
            opener.assert_not_called()

    def test_configured_model_is_used_with_an_existing_service_and_environment_wins(self):
        with patch.dict(os.environ, {}, clear=True), \
             patch.object(launcher.urllib.request, "build_opener") as opener:
            opener.return_value.open.return_value.__enter__.return_value.read.return_value = b'{"version":"test"}'
            self.assertTrue(launcher.start_ollama({"ollama_model": "trajcli-qwen3-4b:trained"}))
            self.assertEqual(os.environ["TRAJCLI_OLLAMA_MODEL"], "trajcli-qwen3-4b:trained")
            os.environ["TRAJCLI_OLLAMA_MODEL"] = "qwen3:4b"
            self.assertTrue(launcher.start_ollama({"ollama_model": "trajcli-qwen3-4b:trained"}))
            self.assertEqual(os.environ["TRAJCLI_OLLAMA_MODEL"], "qwen3:4b")

    def test_mac_install_adds_one_launcher_and_font_marker_without_login_agent(self):
        target = self.root / "install/bin"
        target.mkdir(parents=True)
        with patch.object(install, "install_terminal_fonts") as fonts, \
             patch.object(install.subprocess, "run") as process:
            path = install.setup_mac_viewer(ROOT, target.parent, sys.executable, self.root / "Applications")
            self.assertTrue((target.parent / "use-terminal-font").is_file())
            self.assertIn("trajcli-md.py", path.read_text())
            self.assertEqual(list(path.parent.iterdir()), [path])
            fonts.assert_called_once_with(ROOT)
            process.assert_not_called()
        path.write_text("unrelated file")
        with patch.object(install, "install_terminal_fonts"), self.assertRaises(RuntimeError):
            install.setup_mac_viewer(ROOT, target.parent, sys.executable, path.parent)
        self.assertEqual(path.read_text(), "unrelated file")

    def test_installed_remote_modules_compile(self):
        for file in (ROOT / "scripts/remote").glob("*.py"):
            compile(file.read_text(), str(file), "exec")

    def test_remote_launch_inherits_bundled_video_exporter(self):
        loader = SourceFileLoader("mac_viewer_wrapper", str(ROOT / "scripts/trajcli-md"))
        wrapper = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
        loader.exec_module(wrapper)
        install_dir = self.root / "install"
        exporter = install_dir / ".venv/lib/python3.14/site-packages/imageio_ffmpeg/binaries/ffmpeg-test"
        exporter.parent.mkdir(parents=True)
        exporter.touch(mode=0o700)
        class Executed(Exception):
            pass
        with patch.object(wrapper, "__file__", str(install_dir / "bin/trajcli-md.py")), \
             patch.object(wrapper, "route", return_value={"mode": "remote", "command": ["python", "remote.py"]}), \
             patch.object(wrapper, "start_ollama"), \
             patch.object(wrapper.shutil, "which", return_value=None), \
             patch.dict(os.environ, {"TRAJCLI_FFMPEG": "", "PROTEINVIEW_FFMPEG": ""}), \
             patch.object(wrapper.os, "execv", side_effect=Executed):
            with self.assertRaises(Executed):
                wrapper.main(["--remote", "tokyo", "/remote/input.pdb"])
            self.assertEqual(Path(os.environ["TRAJCLI_FFMPEG"]), exporter.resolve())


if __name__ == "__main__":
    unittest.main()
