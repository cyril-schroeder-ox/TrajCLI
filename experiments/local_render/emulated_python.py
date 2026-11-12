#!/usr/bin/env python3
"""Developer-only local reader behind the controlled application-stream link."""
import os
from pathlib import Path
import signal
import sys
from reader_bridge import bootstrap, bridge


def main():
    args = sys.argv[1:]
    index = args.index('-c')
    source, arguments = args[index + 1], args[index + 2:]
    compressed = os.environ.get('TRAJCLI_REMOTE_COMPRESS', '1') == '1'
    command = [sys.executable, str(Path(__file__).with_name('stream_link.py')),
               '--rtt-ms', os.environ.get('TRAJCLI_EMULATE_RTT_MS', '0'),
               '--mbps', os.environ.get('TRAJCLI_EMULATE_MBPS', '0'), '--',
               os.environ.get('TRAJCLI_READER_PYTHON', sys.executable), '-u', '-c',
               bootstrap(source, compressed), *arguments]
    return bridge(command, compressed, arguments)


if __name__ == '__main__':
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    raise SystemExit(main())
