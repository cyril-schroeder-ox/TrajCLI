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
    def __init__(self, binary, topology, trajectory):
        self.master, slave = pty.openpty()
        self.resize(207, 49)
        self.decoder = codecs.getincrementaldecoder("utf8")()
        self.raw = bytearray()
        self.child = subprocess.Popen(
            [
                str(binary),
                topology,
                "--trajectory",
                trajectory,
                "--python",
                os.sys.executable,
                "--export-dir",
                str(Path(topology).parent),
                "--select",
                "segid A",
                "--render",
                "braille",
            ],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            start_new_session=True,
            env=dict(os.environ, TERM="xterm-256color", PYTHONWARNINGS="ignore"),
        )
        os.close(slave)
        self.wait("stride")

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
        assert "ProteinView" in self.screen.display[0], self.screen.display[0]
        assert "quit" in self.screen.display[-1], self.screen.display[-1]

    def close(self):
        self.send("q")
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
    spec = importlib.util.spec_from_file_location(
        "fixture", ROOT / "tests/trajectory/test_reader.py"
    )
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    fixture.ReaderTests.setUpClass()
    session = None
    try:
        session = Session(
            args.binary.resolve(), fixture.ReaderTests.top, fixture.ReaderTests.xtc
        )
        session.chrome()
        for columns, rows in [(80, 24), (207, 49), (50, 8), (120, 36)]:
            # No SIGWINCH is sent: the paused viewer must discover the changed
            # kernel dimensions through its inexpensive periodic size check.
            session.resize(columns, rows)
            session.wait("quit")
            session.chrome()
        session.send("G")
        session.wait("Species and atom selection")
        session.raw.clear()
        session.send("e")
        session.wait("REPLACE expression")
        # Expands the cached atom subset and emits real Python cache diagnostics.
        session.send("segid A B L\r")
        session.wait("[x] Chain B")
        session.pump(0.3)
        assert b"\nProteinView:" not in session.raw, "Child stderr escaped into the TUI"
        session.send("\x1b")
        session.wait("quit")
        session.chrome()
        assert "1 ligand " in "\n".join(session.screen.display)
        assert "1 ligands" not in "\n".join(session.screen.display)
        assert "achieved" not in "\n".join(session.screen.display)
        session.send("D")
        session.wait("Export settings")
        session.send("\r")
        session.wait("Setup requested")
        session.send("\x1b")
        session.wait("quit")
        assert "preparing selection cache" not in "\n".join(session.screen.display)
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
        session.wait("File exists")
        assert " · export 2".encode() not in session.raw, (
            "Failed save signalled a download"
        )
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
                        "only a successful completed screenshot emits the export signal",
                    ],
                }
            )
        )
    finally:
        if session:
            session.close()
        fixture.ReaderTests.tearDownClass()


if __name__ == "__main__":
    main()
