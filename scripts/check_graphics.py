#!/usr/bin/env python3
"""Emulate graphics capability replies through a real PTY; no desktop automation."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import time

ROOT = Path(__file__).resolve().parents[1]
ESC = '\x1b'


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args()
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass()
    folder = fixture.ReaderTests.root
    binary = args.binary.resolve()

    class Terminal(tui.Session):
        def __init__(self, reply, label, extra=(), early_quit=False, reply_delay=0):
            self.reply, self.replied = reply, False
            self.reply_delay, self.query_at = reply_delay, None
            self.log = folder/(label+'.log')
            try:
                super().__init__(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc,
                                 ('--log', str(self.log), *extra))
            except AssertionError:
                if not (early_quit and self.replied and self.child.wait(timeout=3) == 0):
                    raise

        def resize(self, columns, rows):
            super().resize(80, 24)

        def wait_protocol(self, protocol):
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                self.pump(.03)
                if "protocol=" + protocol in self.log.read_text(): return
            raise AssertionError("Missing protocol: " + protocol)

        def close(self):
            if self.master is None:
                return
            if self.child.poll() is None:
                super().close()
            else:
                os.close(self.master)
            self.master = None
            assert self.child.returncode == 0

        def pump(self, seconds=.1):
            super().pump(seconds)
            if self.query_at is None and b'\x1b[5n' in self.raw:
                self.query_at = time.monotonic()
            if not self.replied and self.query_at is not None and time.monotonic() >= self.query_at + self.reply_delay:
                self.replied = True
                if self.reply is not None:
                    # Responses can be split across network packets.
                    for part in (self.reply[:7], self.reply[7:23], self.reply[23:]):
                        if part:
                            os.write(self.master, part)
                            time.sleep(.01)

    checks = []
    session = None
    try:
        for label, reply, marker in [
            ('Kitty', b'\x1b[6;12;6t\x1b_Gi=31;OK\x1b\\\x1b[0n', b'a=T,U=1,f=32,o=z,t=d,'),
            ('Sixel', b'\x1b[?1;4c\x1b[6;12;6t\x1b[0n', None),
            ('Iterm2', b'\x1b]1337;ReportCellSize=12;6;2\x07\x1b[0n', b'\x1b]1337;File='),
        ]:
            session = Terminal(reply, label)
            session.wait('Braille')
            session.wait_protocol(label)
            before = len(session.raw)
            session.send('\x10')
            session.wait('FullHD')
            deadline = time.monotonic()+12
            while time.monotonic() < deadline:
                session.pump(.15)
                data = bytes(session.raw[before:])
                native = marker in data if marker else re.search(rb'\x1bP[0-9;?]*q', data)
                if native:
                    break
            else:
                raise AssertionError('No native image transmission: '+label)
            session.send('\x10')
            session.wait('HD')
            session.close(); session = None
        checks.append('Kitty/Sixel/iTerm2 replies detected without CLI flags; Braille startup and Ctrl+P native image transmissions')

        for label, reply, extra in [
            ('silent', None, ()),
            ('text', b'\x1b[?1;2c\x1b[6;12;6t\x1b[0n', ()),
            ('requested-unavailable', None, ('--fullhd',)),
        ]:
            session = Terminal(reply, label, extra)
            session.wait('Braille')
            session.wait_protocol('Halfblocks')
            session.send('\x10')
            session.wait('Braille')
            assert 'FullHD' not in '\n'.join(session.screen.display)
            # These delayed reports must not open Groups or Guide windows.
            session.send('\x1b_Gi=31;OK\x1b\\\x1b]1337;ReportCellSize=12;6;2\x07')
            session.send('bUD')
            tui.Session.resize(session, 207, 54);session.pump(.3)
            session.wait('Viewer settings')
            session.wait('Silhouette outlines: [x]');session.wait('Flat colours: [x]')
            session.send(ESC)
            session.send('\x03');session.wait('Quit ProteinView?');session.send('\x18');session.child.wait(timeout=3)
            assert session.child.returncode == 0
            session.close(); session = None
        checks.append('silent/text terminals time out cleanly; delayed replies cannot trigger commands; no false FullHD label and all keys still work')

        # A slow SSH response must not block the first paint or ordinary keys.
        reply = b'\x1b[6;12;6t\x1b_Gi=31;OK\x1b\\\x1b[0n'
        session = Terminal(reply, 'delayed-kitty', ('--fullhd',), reply_delay=.6)
        assert not session.replied and 'protocol=' not in session.log.read_text()
        session.send('D');session.wait('Viewer settings')
        assert time.monotonic() < session.query_at + .6, 'Controls waited for detection'
        session.send(ESC);session.wait('FullHD');session.wait_protocol('Kitty')
        session.close();session = None
        checks.append('First paint and settings work before delayed graphics replies; requested FullHD activates when detection completes')

        # A report split exactly at the timeout must not turn its tail into keys.
        session = Terminal(b'\x1b[6;12;', 'split-timeout')
        session.wait_protocol('Halfblocks')
        session.send('6t\x1b_Gi=31;OK\x1b\\D')
        session.wait('Viewer settings')
        assert 'Go to frame' not in '\n'.join(session.screen.display)
        session.send(ESC);session.close();session = None
        checks.append('Partially received reports retain their filter across the probe timeout; trailing size bytes cannot seek frames')

        reply = 'Hprobe-über.png\x1b[6;12;6t\x1b[0n'.encode()
        session = Terminal(reply, 'typed')
        session.wait('probe-über.png_')
        session.send(ESC);session.close();session = None
        session = Terminal(b'\x18', 'early-quit', early_quit=True)
        assert session.child.wait(timeout=3) == 0
        session.close();session = None
        checks.append('Unicode filenames and immediate exit typed during the startup probe are preserved')
        print(json.dumps(dict(status='passed', checks=checks)))
    finally:
        if session is not None:session.close()
        fixture.ReaderTests.tearDownClass()


if __name__ == '__main__':main()
