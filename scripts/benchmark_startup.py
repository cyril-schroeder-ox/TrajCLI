#!/usr/bin/env python3
"""Interleaved real-PTY startup/first-control latency; no desktop automation.

Run beside input data (on a compute allocation on HPC). No cache flushing: the
first process launch and subsequent launches are reported separately; neither
claims a cold OS page cache. Uses isolated preferences, never personal settings.
"""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pty
import select
import statistics
import struct
import subprocess
import sys
import tempfile
import termios
import time


def launch(binary, topology, trajectory, folder, mode, extra):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 36, 120, 0, 0))
    env = dict(os.environ, TERM='xterm-256color', TRAJCLI_NO_TUTORIAL='1',
               XDG_CONFIG_HOME=str(folder/'config'), XDG_STATE_HOME=str(folder/'state'),
               XDG_CACHE_HOME=str(folder/'cache'), OPENBLAS_NUM_THREADS='1', OMP_NUM_THREADS='1')
    cmd = [str(binary), str(topology), '--python', sys.executable,
           '--materials', str(folder/'materials.json'), '--export-dir', str(folder),
           '--threads', '2', *extra]
    if trajectory: cmd += ['--trajectory', str(trajectory), '--no-water-cache']
    begin = time.perf_counter()
    process = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave,
                               start_new_session=True, env=env)
    os.close(slave)
    data = bytearray()
    replied = False
    first = action = None
    deadline = begin + 120
    usage = None
    try:
        while time.perf_counter() < deadline:
            if select.select([master], [], [], .01)[0]:
                try: chunk = os.read(master, 1 << 20)
                except OSError: break
                if not chunk: break
                data.extend(chunk)
            if mode == 'kitty-replies' and not replied and b'\x1b[5n' in data:
                os.write(master, b'\x1b[6;12;6t\x1b_Gi=31;OK\x1b\\\x1b[0n')
                replied = True
            if first is None and b'quit' in data:
                first = time.perf_counter() - begin
                action = time.perf_counter()
                data.clear()
                os.write(master, b'D')
            if action is not None and b'Viewer settings' in data:
                latency = time.perf_counter() - action
                os.write(master, b'\x18')
                break
        else: raise AssertionError('Startup deadline exceeded')
        assert first is not None and b'Viewer settings' in data, bytes(data[-2000:])
        deadline = time.perf_counter() + 5
        while time.perf_counter() < deadline:
            pid, status, usage = os.wait4(process.pid, os.WNOHANG)
            if pid:
                process.returncode = os.waitstatus_to_exitcode(status)
                assert process.returncode == 0, process.returncode
                break
            if select.select([master], [], [], .01)[0]:
                try: os.read(master, 1 << 20)
                except OSError: pass
        else: raise AssertionError('Input thread did not terminate promptly')
        rss = usage.ru_maxrss if sys.platform == 'darwin' else usage.ru_maxrss * 1024
        return dict(first_view_s=first, first_control_s=latency,
                    launch_to_control_s=first + latency,
                    cpu_s=usage.ru_utime + usage.ru_stime, wait4_max_rss_bytes=rss)
    finally:
        if process.returncode is None:
            process.kill(); process.wait()
        os.close(master)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--baseline', required=True, type=Path)
    p.add_argument('--binary', required=True, type=Path)
    p.add_argument('--topology', required=True, type=Path)
    p.add_argument('--trajectory', type=Path)
    p.add_argument('--rounds', type=int, default=7)
    p.add_argument('--mode', choices=('silent', 'kitty-replies'), default='silent')
    p.add_argument('--output', required=True, type=Path)
    p.add_argument('extra', nargs='*')
    a = p.parse_args()
    if a.rounds < 3: p.error('Use at least three rounds')
    bins = dict(baseline=a.baseline.resolve(), current=a.binary.resolve())
    samples = {key: [] for key in bins}
    with tempfile.TemporaryDirectory(prefix='trajcli-startup-') as tmp:
        for round in range(a.rounds + 1):
            for key in (('baseline','current') if round % 2 == 0 else ('current','baseline')):
                folder = Path(tmp)/f'{round}-{key}'; folder.mkdir()
                samples[key].append(launch(bins[key], a.topology.resolve(), a.trajectory.resolve() if a.trajectory else None, folder, a.mode, a.extra))
    result = dict(scope='Complete 120x36 Braille first paint (including geometry), then D opens settings. Two render threads. Silent or emulated graphics replies; local PTY, not a measured SSH network. No page-cache flushing; first process launch reported separately. CPU and maximum RSS use wait4 and may include waited descendants and inherited pre-exec memory. This maximum is not concurrent process-tree RSS; use the separate sampled process-tree profiler for application memory.',
                  mode=a.mode, topology=str(a.topology), trajectory=str(a.trajectory) if a.trajectory else None,
                  binaries={k:dict(path=str(v),sha256=hashlib.sha256(v.read_bytes()).hexdigest()) for k,v in bins.items()},
                  first_process_launch={k:v[0] for k,v in samples.items()}, samples={k:v[1:] for k,v in samples.items()},
                  median={k:{metric:statistics.median(r[metric] for r in v[1:]) for metric in v[0]} for k,v in samples.items()})
    a.output.parent.mkdir(parents=True,exist_ok=True)
    a.output.write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result['median']))


if __name__ == '__main__': main()
