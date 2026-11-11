#!/usr/bin/env python3
"""A silent terminal must see the static view before capability-probe timeout."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import time

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    binary = parser.parse_args().binary.resolve()
    spec = importlib.util.spec_from_file_location('gallery', ROOT/'scripts/build_showcase.py')
    gallery = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gallery)
    samples = []
    for _ in range(3):
        begin = time.monotonic()
        session = gallery.TerminalCapture(binary, '4HHB.pdb', 'braille',
                                          python=os.sys.executable, columns=120,
                                          rows=36, extra=('--threads', '2'))
        try:
            first = time.monotonic()-begin
            assert first < .75, ('first view waited for the silent terminal probe', first)
            session.send('D')
            session.wait('Viewer settings')
            samples.append(first*1000)
        finally:
            session.close()
    print(json.dumps(dict(status='passed', first_view_ms=samples,
                          scope='three isolated static 4HHB launches, silent PTY, two render threads; not physical paint')))


if __name__ == '__main__':
    main()
