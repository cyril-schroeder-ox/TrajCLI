#!/usr/bin/env python3
"""Opt-in PTY regression check using synthetic trajectory fixtures.

Requires a built viewer, MDAnalysis and pyte in the developer Python environment.
No desktop automation, remote files or real simulation inputs are used.
"""

import argparse
import codecs
import fcntl
import importlib.util
import json
import os
import pty
import select
import struct
import subprocess
import termios
import time
from pathlib import Path

import pyte

ROOT = Path(__file__).resolve().parents[1]


class Session:
    def __init__(self, binary, topology, trajectory, extra_args=(), *, selection="segid A", config_dir=None):
        directory = Path(config_dir) if config_dir is not None else Path(topology).parent
        self.master, slave = pty.openpty()
        self.resize(207, 49)
        self.decoder = codecs.getincrementaldecoder("utf8")()
        self.raw = bytearray()
        self.child = subprocess.Popen(
            [
                str(binary),
                topology,
                *(["--trajectory", trajectory] if trajectory is not None else []),
                "--python",
                os.sys.executable,
                "--materials",
                str(directory / "materials.json"),
                "--export-dir",
                str(directory),
                "--select",
                selection,
                *extra_args,
            ],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            start_new_session=True,
            env=dict(os.environ, TERM="xterm-256color", PYTHONWARNINGS="ignore",
                     XDG_CONFIG_HOME=str(directory / "config"),
                     XDG_STATE_HOME=str(directory / "state"),
                     XDG_CACHE_HOME=str(directory / "cache")),
        )
        os.close(slave)
        self.wait("TrajCLI")  # Static structures have no trajectory/stride header.
        self.wait("quit")  # Wait for the complete first paint, including the footer.
        assert self.screen.display[-1].startswith("  "), "Controls should align with Chain text"

    def resize(self, columns, rows):
        fcntl.ioctl(
            self.master, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0)
        )
        self.screen = pyte.Screen(columns, rows)
        self.stream = pyte.Stream(self.screen)

    def pump(self, seconds=0.1):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if select.select([self.master], [], [], 0.03)[0]:
                try:
                    data = os.read(self.master, 1 << 20)
                except OSError:
                    return
                if not data:
                    return
                self.raw.extend(data)
                self.stream.feed(self.decoder.decode(data))

    def wait(self, text):
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            self.pump()
            if text in "\n".join(self.screen.display):
                return
            if self.child.poll() is not None:
                break
        raise AssertionError(f"Missing {text!r}:\n" + "\n".join(self.screen.display))

    def send(self, text):
        os.write(self.master, text.encode())
        self.pump(0.2)

    def chrome(self):
        assert "TrajCLI" in self.screen.display[0], self.screen.display[0]
        assert "quit" in self.screen.display[-1], self.screen.display[-1]

    def close(self):
        self.send("\x18")
        try:
            self.child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.wait()
        os.close(self.master)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    spec = importlib.util.spec_from_file_location(
        "fixture", ROOT / "tests/trajectory/test_reader.py"
    )
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    fixture.ReaderTests.setUpClass()
    launch_directory = Path.cwd()
    os.chdir(fixture.ReaderTests.root)
    session = None
    try:
        session = Session(
            args.binary.resolve(), fixture.ReaderTests.top, fixture.ReaderTests.xtc
        )
        session.chrome()
        assert "Braille" in "\n".join(session.screen.display)
        assert "box:on" in "\n".join(session.screen.display)
        line = session.screen.display[0]
        start = line.index("PAUSE")
        end = line.index("test.xtc:1") + len("test.xtc:1")
        assert abs((start + end) / 2 - session.screen.columns / 2) <= 1.5, line
        assert b"\x1b[?1002h" in session.raw and b"\x1b[?1003h" not in session.raw
        for columns, rows in [(80, 24), (207, 49), (50, 8), (120, 36)]:
            # No SIGWINCH is sent: the paused viewer must discover the changed
            # kernel dimensions through its inexpensive periodic size check.
            session.resize(columns, rows)
            session.wait("quit")
            session.chrome()
        session.send("G")
        session.wait("Species and atom selection")
        session.raw.clear()
        session.send("\r")
        session.wait("REPLACE expression")
        # Expands the cached atom subset and emits real Python cache diagnostics.
        session.send("seg\t")
        session.wait("Expression: segid ")
        session.send("A B L\x1b[BMy atoms\r")
        session.wait("Custom: My atoms")
        session.pump(0.3)
        assert b"\nTrajCLI:" not in session.raw, "Child stderr escaped into the TUI"
        session.send("\x1b")
        session.wait("quit")
        session.chrome()
        session.wait("1 ligand ")
        assert "1 ligand " in "\n".join(session.screen.display)
        assert "1 ligands" not in "\n".join(session.screen.display)
        assert "achieved" not in "\n".join(session.screen.display)
        session.send("L")
        session.wait("Representation layers")
        session.send("\x0eresid 1:4")
        session.send("\x1b[B")
        session.send("Site")
        session.send("\x1b[B\x1b[B\x1b[B\x1b[B")
        session.send("\x15FF2200\x1b[B\r")
        session.wait("Site | Sidechains + CA")
        session.send("\x1b[B\x04")
        session.wait("> Expression: resid 1:4")
        session.send("\x1b[B\x1b[B\x06Surface\r\x1b[B\r")
        session.wait("Site copy | Surface")
        session.send("\x1b[A ")
        session.wait("[ ] Base viewer representation")
        session.send(" ")
        session.wait("[x] Base viewer representation")
        session.send("\x1b")
        session.wait("quit")
        # A tightly framed synthetic surface can fill every glyph cell in both
        # poses. Compare the saved camera, not a saturated character mask.
        import gzip
        folder=fixture.ReaderTests.root/'trajcli-views'
        def camera_state(name):
            session.send('S\x0e'+name+'\r');session.wait('Saved trajcli-views/'+name+'.pvstate.json.gz');session.send('\x1b')
            return json.loads(gzip.decompress((folder/(name+'.pvstate.json.gz')).read_bytes()))['camera']
        before=camera_state('mouse-before')
        for gesture in ("\x1b[<0;20;10M", "\x1b[<32;35;16M", "\x1b[<0;35;16m", "\x1b[<64;35;16M"):
            session.send(gesture)
        after=camera_state('mouse-after')
        assert any(before[k]!=after[k] for k in ('rot_x','rot_y','rot_z')), 'SGR drag did not rotate the camera'
        assert after['zoom']>before['zoom'], 'SGR wheel did not zoom the camera'
        session.send("D")
        session.wait("Viewer settings")
        session.send("\r")
        session.wait("Setup requested")
        session.send("\x1b")
        session.wait("quit")
        assert "preparing selection cache" not in "\n".join(session.screen.display)
        session.send("M\x06Protein defaults\r\r")
        session.wait("Rendering: materials and geometry")
        session.wait("Protein representations")
        session.send("\x04\x15Test matte\r")
        session.wait("Saved material: Test matte")
        saved = Path(fixture.ReaderTests.top).parent / "materials.json"
        assert json.loads(saved.read_text())["custom"]["Test matte"]["specular"] == 0
        session.wait("Helix width multiplier")
        session.send("\x1b")
        session.wait("Materials by group")
        session.send("\x1b")
        session.send("vv")
        session.wait("Surface")
        session.send("vvvv")
        session.wait("NewCartoon")
        session.send("H")
        session.wait("High-resolution screenshot")
        session.raw.clear()
        destination = Path(fixture.ReaderTests.top).parent / "tui-export.png"
        session.send(str(destination) + "\r")
        session.wait("Saved ")
        session.pump(0.2)
        assert destination.is_file(), "Saved notification precedes the finished export"
        assert " · export 1".encode() in session.raw, "No completed-export signal"
        session.raw.clear()
        session.send("\r")
        session.wait("Replace existing file?")
        previous = destination.read_bytes()
        session.send("\x1b")
        session.wait("Existing file kept")
        assert destination.read_bytes() == previous
        assert " · export 2".encode() not in session.raw, (
            "Declined save signalled a download"
        )
        session.send("\r")
        session.wait("Replace existing file?")
        session.send("\x1b[C\r")
        session.wait("Saved ")
        session.pump(0.2)
        assert " · export 2".encode() in session.raw, (
            "Confirmed replacement did not finish"
        )
        session.send("\x1b")
        session.send("V")
        session.wait("Recording options")
        session.wait("> Appearance: Terminal view")
        session.send("\x1b[C")
        session.wait("> Appearance: Smooth render")
        session.send("\x1b[D\r")
        session.pump(0.4)
        session.send("V")
        session.wait("Save recording")
        recording = destination.with_name("tui-recording.gif")
        session.send(str(recording) + "\r")
        session.wait("Saved ")
        assert recording.read_bytes().startswith(b"GIF89a")

        session.send("\x1b")

        print(
            json.dumps(
                {
                    "status": "passed",
                    "checks": [
                        "paused view follows PTY shrink/grow without SIGWINCH",
                        "header and footer remain visible at 207x49, 80x24, 50x8 and 120x36",
                        "real synthetic selection-cache expansion stays inside the TUI",
                        "closing the selection menu leaves no diagnostic text on the viewport",
                        "ligand count uses singular and achieved FPS is absent",
                        "export settings emit a fixed local setup request",
                        "successful screenshots and confirmed replacements emit export signals; No preserves the file",
                        "named custom selections are created from the visible form",
                        "recording menu selects terminal view or smooth render before capture",
                        "matte material copies persist and surface mode is accessible",
                        "completion, overlapping sidechain/surface layers, base visibility, centred status and SGR mouse input work",
                    ],
                }
            )
        )
    finally:
        if session:
            session.close()
        os.chdir(launch_directory)
        fixture.ReaderTests.tearDownClass()


if __name__ == "__main__":
    main()
