"""Exact reader transport with a bounded, session-local processed-frame cache."""
from collections import OrderedDict
import fcntl
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile
import time
import zlib


def bootstrap(source, compressed):
    import base64
    payload = repr(base64.b64encode(zlib.compress(source.encode(), 1)).decode())
    return '''import os,sys,tempfile,base64,zlib,tty
for fd in (0,1):
 if os.isatty(fd):tty.setraw(fd)
original_stdout=sys.stdout
class Wire:
 def __init__(self):self.encoder=zlib.compressobj(1);self.finished=False
 @property
 def buffer(self):return self
 def write(self,data):
  count=len(data)
  if isinstance(data,str):data=data.encode("utf8")
  original_stdout.buffer.write(self.encoder.compress(data));return count
 def flush(self):
  if not self.finished:
   original_stdout.buffer.write(self.encoder.flush(zlib.Z_SYNC_FLUSH));original_stdout.buffer.flush()
 def finish(self):
  original_stdout.buffer.write(self.encoder.flush(zlib.Z_FINISH));original_stdout.buffer.flush();self.finished=True
wire=Wire() if COMPRESSED else None
if wire:sys.stdout=wire
try:
 with tempfile.TemporaryDirectory(prefix="trajcli-remote-reader-") as workspace:
  if "--cache-workspace" in sys.argv:
   index=sys.argv.index("--cache-workspace");sys.argv[index+1]=workspace
  source=zlib.decompress(base64.b64decode(PAYLOAD)).decode("utf8")
  exec(compile(source,"<trajcli-embedded-remote>","exec"),{"__name__":"__main__"})
finally:
 if wire:wire.finish();sys.stdout=original_stdout
'''.replace('COMPRESSED', repr(compressed)).replace('PAYLOAD', payload)


class Decoded:
    def __init__(self, stream, compressed):
        self.stream = stream
        self.decoder = zlib.decompressobj() if compressed else None
        self.buffer = bytearray()
        self.pending = b''
        self.wire_bytes = 0
        self.done = False

    def more(self):
        chunk = self.pending or os.read(self.stream.fileno(), 65536)
        self.pending = b''
        if not chunk:
            self.done = True
            if self.decoder and (not self.decoder.eof or self.decoder.unused_data):
                raise ValueError('Incomplete or trailing compressed reader stream')
            return False
        if self.decoder:
            self.buffer.extend(self.decoder.decompress(chunk, 65536))
            self.pending = self.decoder.unconsumed_tail
        else:
            self.buffer.extend(chunk)
        # Count incoming wire chunks once, not repeated unconsumed tails.
        self.wire_bytes += len(chunk) - len(self.pending)
        return True

    def line(self):
        while b'\n' not in self.buffer:
            if len(self.buffer) > 256 * 1024**2:
                raise ValueError('Reader metadata exceeds 256 MiB')
            if not self.more():
                raise EOFError('Reader closed before a complete message')
        end = self.buffer.index(b'\n') + 1
        value = bytes(self.buffer[:end])
        del self.buffer[:end]
        return value

    def exact(self, count):
        if count < 0 or count > 256 * 1024**2:
            raise ValueError('Reader frame exceeds 256 MiB')
        while len(self.buffer) < count:
            if not self.more():
                raise EOFError('Truncated coordinate frame')
        value = bytes(self.buffer[:count])
        del self.buffer[:count]
        return value


class InputLines:
    def __init__(self):
        self.buffer = bytearray()

    def ready(self):
        return b'\n' in self.buffer or bool(select.select([0], [], [], 0)[0])

    def line(self):
        while b'\n' not in self.buffer:
            chunk = os.read(0, 65536)
            if not chunk:
                if self.buffer:
                    raise EOFError('Incomplete reader request')
                return b''
            self.buffer.extend(chunk)
            if len(self.buffer) > 64 * 1024**2:
                raise ValueError('Reader request exceeds 64 MiB')
        end = self.buffer.index(b'\n') + 1
        line = bytes(self.buffer[:end])
        del self.buffer[:end]
        return line


class FrameCache:
    """One worker owns one directory; no cache is shared between source sessions."""
    MARKER = b'trajcli-processed-frame-cache-v1\n'

    def __init__(self, limit, base=None):
        self.limit = limit
        self.entries = OrderedDict()
        self.size = self.hits = self.misses = self.peak = 0
        base = Path(base) if base is not None else Path(tempfile.gettempdir()) / ('trajcli-frame-cache-' + str(os.getuid()))
        base.mkdir(mode=0o700, exist_ok=True)
        if base.is_symlink() or base.stat().st_uid != os.getuid():
            raise ValueError('Frame-cache directory has an unexpected owner')
        for old in base.glob('session-*'):
            lock = old / 'owner.lock'
            if old.is_symlink() or not lock.is_file() or lock.is_symlink():
                continue
            try:
                with lock.open('r+b') as handle:
                    fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    if handle.read() == self.MARKER:
                        shutil.rmtree(old)
            except (BlockingIOError, FileNotFoundError):
                pass
        self.temporary = tempfile.TemporaryDirectory(prefix='session-', dir=base)
        self.root = Path(self.temporary.name)
        self.lock = (self.root / 'owner.lock').open('w+b')
        fcntl.flock(self.lock, fcntl.LOCK_EX)
        self.lock.write(self.MARKER)
        self.lock.flush()

    def get(self, key):
        entry = self.entries.get(key)
        if entry is None:
            self.misses += 1
            return None
        self.entries.move_to_end(key)
        path, _, digest = entry
        try:
            result = zlib.decompress(path.read_bytes())
            if hashlib.sha256(result).digest() != digest:
                raise ValueError('Cached frame checksum mismatch')
        except (OSError, zlib.error, ValueError):
            self.clear()
            self.misses += 1
            return None
        self.hits += 1
        return result

    def put(self, key, value):
        if self.limit <= 0 or len(value) > self.limit or key in self.entries:
            return key in self.entries
        data = zlib.compress(value, 1)
        size = max(4096, ((len(data) + 4095) // 4096) * 4096)
        if size > self.limit:
            return False
        while self.entries and (self.size + size > self.limit or len(self.entries) >= 4096):
            _, (path, count, _) = self.entries.popitem(last=False)
            path.unlink(missing_ok=True)
            self.size -= count
        path = self.root / (hashlib.sha256(repr(key).encode()).hexdigest() + '.z')
        path.write_bytes(data)
        self.entries[key] = (path, size, hashlib.sha256(value).digest())
        self.size += size
        self.peak = max(self.peak, self.size)
        return True

    def clear(self):
        for path, _, _ in self.entries.values():
            path.unlink(missing_ok=True)
        self.entries.clear()
        self.size = 0

    def close(self):
        self.temporary.cleanup()
        self.lock.close()


def emit(data):
    view = memoryview(data)
    while view:
        view = view[os.write(1, view):]


def response(reader):
    packets = []
    changed = False
    while True:
        line = reader.line()
        header = json.loads(line)
        if not isinstance(header, dict):
            raise ValueError('Invalid reader response')
        packets.append(line)
        if header.get('type') == 'topology':
            changed = True
            continue
        if header.get('type') == 'frame_binary':
            if type(header.get('count')) is not int:
                raise ValueError('Invalid reader atom count')
            packets.append(reader.exact(header['count'] * 12))
        return b''.join(packets), header, changed


def bridge(command, compressed, arguments):
    binary = '--binary' in arguments
    limit = int(os.environ.get('TRAJCLI_FRAME_CACHE_MIB', '128')) * 1024**2
    prefetch = int(os.environ.get('TRAJCLI_PREFETCH_FRAMES', '4'))
    if limit < 0 or not 0 <= prefetch <= 64:
        raise ValueError('Invalid frame-cache size or prefetch count')
    cache = FrameCache(limit, os.environ.get('TRAJCLI_FRAME_CACHE_BASE')) if binary and limit else None
    try:
        process = subprocess.Popen(command, stdin=subprocess.PIPE if binary else None, stdout=subprocess.PIPE)
    except BaseException:
        if cache:
            cache.close()
        raise
    reader = Decoded(process.stdout, compressed)
    started = time.monotonic()
    enabled = cache is not None
    try:
        if not binary:
            while reader.more():
                emit(reader.buffer)
                reader.buffer.clear()
        else:
            inputs = InputLines()
            metadata = reader.line()
            topology = json.loads(metadata)
            emit(metadata)
            targets = []
            pending_topology = b''
            if '--initial-frame' in arguments:
                initial = int(arguments[arguments.index('--initial-frame') + 1])
                packet, header, changed = response(reader)
                emit(packet)
                if enabled and not changed and header.get('type') == 'frame_binary':
                    cache.put((initial, True), packet)
                    targets = [(n, True) for n in range(initial + 1, min(topology['frames'], initial + 1 + prefetch))]
            while True:
                if enabled and targets and not inputs.ready():
                    key = targets.pop(0)
                    if key not in cache.entries:
                        process.stdin.write((json.dumps(dict(frame=key[0], aligned=key[1]))+'\n').encode())
                        process.stdin.flush()
                        packet, header, changed = response(reader)
                        if changed or header.get('type') != 'frame_binary':
                            # A surprise membership update must never be hidden.
                            # Replay the user's next request on the authoritative worker.
                            enabled = False
                            cache.clear()
                            targets = []
                            if changed:
                                # Topology lines precede the final frame header.
                                # Keep the last one for the next visible response.
                                cursor = 0
                                while cursor < len(packet):
                                    end = packet.index(b'\n', cursor) + 1
                                    line = packet[cursor:end]
                                    if json.loads(line).get('type') != 'topology':
                                        break
                                    pending_topology = line
                                    cursor = end
                        else:
                            if not cache.put(key, packet):
                                targets = []
                    continue
                line = inputs.line()
                if not line:
                    process.stdin.write(b'{"shutdown":true}\n')
                    process.stdin.flush()
                    break
                request = json.loads(line)
                if request.get('shutdown'):
                    process.stdin.write(line)
                    process.stdin.flush()
                    break
                plain = (isinstance(request, dict) and set(request) <= {'frame', 'aligned'}
                         and type(request.get('frame')) is int
                         and type(request.get('aligned', True)) is bool)
                if not plain:
                    enabled = False
                    targets = []
                    if cache:
                        cache.clear()
                key = (request.get('frame'), request.get('aligned', True))
                packet = cache.get(key) if enabled else None
                if packet is None:
                    process.stdin.write(line)
                    process.stdin.flush()
                    packet, header, changed = response(reader)
                    if changed:
                        enabled = False
                        if cache:
                            cache.clear()
                    if enabled and header.get('type') == 'frame_binary':
                        cache.put(key, packet)
                emit(pending_topology + packet)
                pending_topology = b''
                if enabled:
                    targets = [(n, key[1]) for n in range(key[0] + 1, min(topology['frames'], key[0] + 1 + prefetch))]
            process.stdin.close()
            while reader.more():
                if reader.buffer:
                    raise ValueError('Unexpected output after reader shutdown')
        status = process.wait(timeout=30)
        if status:
            raise RuntimeError('Remote reader exited with status ' + str(status))
        return status
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        stats = os.environ.get('TRAJCLI_REMOTE_STATS')
        if stats:
            with open(stats, 'a') as output:
                output.write(json.dumps(dict(compressed=compressed, wire_bytes=reader.wire_bytes,
                    seconds=time.monotonic()-started, exit=process.returncode,
                    cache_hits=cache.hits if cache else 0, cache_misses=cache.misses if cache else 0,
                    peak_cache_bytes=cache.peak if cache else 0))+'\n')
        if cache:
            cache.close()
