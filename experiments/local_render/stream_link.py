#!/usr/bin/env python3
"""Bounded duplex byte-stream emulator; no machine/network settings change.

Delay is pipelined per direction, not a sleep between every read. Bandwidth is
serialized per direction. This models application transport, not TCP loss,
congestion control, SSH handshakes, or a geographically different computer.
"""
import argparse
from collections import deque
import fcntl
import json
import math
import os
import pty
import select
import signal
import subprocess
import sys
import termios
import time
import tty


class Direction:
    def __init__(self, delay, rate, limit=262144):
        self.delay, self.rate, self.limit = delay, rate, limit
        self.queue = deque()
        self.size = self.total = self.peak = 0
        self.finish = 0.0

    def append(self, data, now):
        self.finish = max(now, self.finish) + (len(data) / self.rate if self.rate else 0)
        self.queue.append([self.finish + self.delay, memoryview(data)])
        self.size += len(data)
        self.total += len(data)
        self.peak = max(self.peak, self.size)

    def write(self, fd):
        head = self.queue[0]
        try:
            count = os.write(fd, head[1])
        except BlockingIOError:
            return
        self.size -= count
        if count == len(head[1]):
            self.queue.popleft()
        else:
            head[1] = head[1][count:]


def run(command, rtt_ms=0, mbps=0, terminal=False, stats_path=None):
    if any(not math.isfinite(v) or v < 0 for v in (rtt_ms, mbps)):
        raise ValueError('Delay and bandwidth must be finite and nonnegative')
    saved = termios.tcgetattr(0) if terminal and os.isatty(0) else None
    master = None
    process = None
    directions = [Direction(rtt_ms / 2000, mbps * 1e6 / 8) for _ in range(2)]
    started = time.monotonic()
    try:
        if saved:
            tty.setraw(0)
        if terminal:
            master, slave = pty.openpty()
            if os.isatty(0):
                fcntl.ioctl(slave, termios.TIOCSWINSZ, fcntl.ioctl(0, termios.TIOCGWINSZ, bytes(8)))
            process = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave, start_new_session=True)
            os.close(slave)
            child_input = child_output = master
            def resize(signum, frame):
                if os.isatty(0):
                    fcntl.ioctl(master, termios.TIOCSWINSZ, fcntl.ioctl(0, termios.TIOCGWINSZ, bytes(8)))
            signal.signal(signal.SIGWINCH, resize)
        else:
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            child_input, child_output = process.stdin.fileno(), process.stdout.fileno()
        for fd in (child_input, child_output):
            os.set_blocking(fd, False)
        input_open = output_open = True
        child_input_open = True
        while output_open or directions[1].size:
            now = time.monotonic()
            readers = ([0] if input_open and directions[0].size < directions[0].limit else [])
            if output_open and directions[1].size < directions[1].limit:
                readers.append(child_output)
            writers = []
            for direction, fd in zip(directions, (child_input, 1)):
                if direction.queue and direction.queue[0][0] <= now:
                    writers.append(fd)
            deadlines = [d.queue[0][0] for d in directions if d.queue and d.queue[0][0] > now]
            timeout = min(.05, max(0, min(deadlines) - now)) if deadlines else .05
            readable, writable, _ = select.select(readers, writers, [], timeout)
            for fd in readable:
                direction = directions[0 if fd == 0 else 1]
                try:
                    data = os.read(fd, min(16384, direction.limit - direction.size))
                except (BlockingIOError, InterruptedError):
                    continue
                except OSError:
                    if fd == 0:
                        raise
                    data = b''  # A closed PTY reports EIO.
                if data:
                    direction.append(data, time.monotonic())
                elif fd == 0:
                    input_open = False
                else:
                    output_open = False
            for direction, fd in zip(directions, (child_input, 1)):
                if fd in writable and direction.queue:
                    direction.write(fd)
            if not input_open and not directions[0].size and child_input_open:
                child_input_open = False
                if not terminal:
                    process.stdin.close()
                elif process.poll() is None:
                    process.terminate()
            if not output_open:
                directions[0].queue.clear()
                directions[0].size = 0
        return process.wait(timeout=10)
    finally:
        if process and process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        if master is not None:
            os.close(master)
        if saved:
            termios.tcsetattr(0, termios.TCSADRAIN, saved)
        if stats_path:
            with open(stats_path, 'a') as output:
                output.write(json.dumps(dict(rtt_ms=rtt_ms, mbps=mbps,
                    elapsed_s=time.monotonic()-started, bytes=[d.total for d in directions],
                    peak_queued_bytes=[d.peak for d in directions]))+'\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rtt-ms', type=float, default=0)
    parser.add_argument('--mbps', type=float, default=0)
    parser.add_argument('--pty', action='store_true')
    parser.add_argument('--stats')
    parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ['--'] else args.command
    if not command:
        parser.error('Supply a child command after --')
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    return run(command, args.rtt_ms, args.mbps, args.pty, args.stats)


if __name__ == '__main__':
    raise SystemExit(main())
