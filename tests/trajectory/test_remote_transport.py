"""Transport correctness, bounded caching, selection identity and link timing."""
import fcntl
import io
import json
import os
from pathlib import Path
import select
import signal
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch
import zlib

ROOT = Path(__file__).resolve().parents[2]
HELPERS = ROOT / 'experiments/local_render'
sys.path.insert(0, str(HELPERS))
from groups import choose, discovery_source
from reader_bridge import bootstrap, Decoded, FrameCache, response
from stream_link import Direction


FAKE = '''import json,os,struct,sys
def emit(value):
 print(json.dumps(value,separators=(',',':')),flush=True)
def frame(n):
 emit(dict(type='frame_binary',frame=n,count=2))
 sys.stdout.buffer.write(struct.pack('<6f',n,1,2,n,3,4));sys.stdout.buffer.flush()
emit(dict(type='topology',frames=12,atoms=2))
frame(0)
for line in sys.stdin:
 request=json.loads(line)
 if request.get('shutdown'):break
 if os.environ.get('REQUEST_LOG'):
  with open(os.environ['REQUEST_LOG'],'a')as log:log.write(line)
 if 'selection'in request:emit(dict(type='topology',frames=12,atoms=2,changed=True))
 frame(request['frame'])
'''


class CacheTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.patch = patch('tempfile.tempdir', self.temp.name)
        self.patch.start()
        self.caches = []

    def tearDown(self):
        for cache in self.caches:
            cache.close()
        self.patch.stop()
        self.temp.cleanup()

    def cache(self, size=8192):
        value = FrameCache(size)
        self.caches.append(value)
        return value

    def test_budget_lru_corruption_and_exact_binary(self):
        cache = self.cache()
        value = bytes(range(256)) * 4
        self.assertTrue(cache.put((0, True), value))
        cache.put((1, True), value)
        self.assertEqual(cache.get((0, True)), value)
        cache.put((2, True), value)
        self.assertIsNone(cache.get((1, True)))
        self.assertLessEqual(cache.peak, cache.limit)
        cache.entries[(0, True)][0].write_bytes(b'damaged')
        self.assertIsNone(cache.get((0, True)))
        self.assertEqual(cache.size, 0)

    def test_live_cache_survives_and_stale_owned_cache_is_removed(self):
        first = self.cache()
        root = first.root
        first.put((0, True), b'coordinates')
        second = self.cache()
        self.assertTrue(root.is_dir())
        fcntl.flock(first.lock, fcntl.LOCK_UN)
        third = self.cache()
        self.assertFalse(root.exists())
        self.assertTrue(second.root.is_dir())
        self.assertTrue(third.root.is_dir())

    def test_unmarked_directory_and_symlink_are_preserved(self):
        cache = self.cache()
        unknown = cache.root.parent / 'session-unrelated'
        unknown.mkdir()
        (unknown / 'owner.lock').write_text('someone else')
        link = cache.root.parent / 'session-link'
        link.symlink_to(unknown, target_is_directory=True)
        self.cache()
        self.assertTrue(unknown.is_dir())
        self.assertTrue(link.is_symlink())

    def test_undersized_cache_does_not_create_frame_files(self):
        cache = self.cache(100)
        self.assertFalse(cache.put((1, True), b'x'))
        self.assertEqual(cache.size, 0)

    def test_launcher_removes_worker_cache_after_forced_worker_exit(self):
        parent = FrameCache(0)
        directory = parent.root
        source = ('import sys,time;sys.path.insert(0,sys.argv[1]);from reader_bridge import FrameCache;'
                  'cache=FrameCache(8192,sys.argv[2]);cache.put((0,True),b"private coordinates");'
                  'print(cache.root,flush=True);time.sleep(30)')
        worker = subprocess.Popen([sys.executable, '-c', source, str(HELPERS), str(directory / 'frames')],
                                  stdout=subprocess.PIPE, text=True)
        try:
            self.assertTrue(Path(worker.stdout.readline().strip()).is_dir())
        finally:
            worker.kill(); worker.wait(timeout=5); worker.stdout.close()
            parent.close()
        self.assertFalse(directory.exists())


class LinkTests(unittest.TestCase):
    def test_direction_pipelines_delay_and_serializes_bandwidth(self):
        direction = Direction(.15, 1000)
        direction.append(b'a' * 100, 10)
        direction.append(b'b' * 100, 10)
        self.assertAlmostEqual(direction.queue[0][0], 10.25)
        self.assertAlmostEqual(direction.queue[1][0], 10.35)

    def test_large_binary_roundtrip_is_exact_and_bounded(self):
        with tempfile.TemporaryDirectory() as folder:
            stats = Path(folder) / 'link.jsonl'
            data = bytes(range(256)) * 4096
            command = [sys.executable, str(HELPERS / 'stream_link.py'),
                       '--rtt-ms', '20', '--mbps', '25', '--stats', str(stats), '--',
                       sys.executable, '-c', 'import os;\nwhile data:=os.read(0,65536):os.write(1,data)']
            result = subprocess.run(command, input=data, capture_output=True, timeout=15)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout, data)
            record = json.loads(stats.read_text())
            self.assertEqual(record['bytes'], [len(data)] * 2)
            self.assertLessEqual(max(record['peak_queued_bytes']), 262144)

    def test_roundtrip_has_requested_delay(self):
        command = [sys.executable, str(HELPERS / 'stream_link.py'), '--rtt-ms', '180', '--',
                   sys.executable, '-c', 'import os;os.write(1,os.read(0,1))']
        started = time.monotonic()
        result = subprocess.run(command, input=b'x', capture_output=True, timeout=5)
        elapsed = time.monotonic() - started
        self.assertEqual(result.stdout, b'x')
        self.assertGreaterEqual(elapsed, .17)
        self.assertLess(elapsed, 2)


class BridgeHarness:
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.workers = []

    def tearDown(self):
        for worker in self.workers:
            if worker.poll() is None:
                worker.terminate()
                worker.communicate(timeout=10)
            worker.stdin.close()
            worker.stdout.close()
            worker.stderr.close()
        self.temp.cleanup()

    def start(self, source=FAKE, arguments=None, compressed=True, prefetch=0, cache=1):
        arguments = arguments or ['--binary', '--initial-frame', '0']
        command = [sys.executable, '-u', '-c', bootstrap(source, compressed), *arguments]
        invocation = ('import sys,signal;sys.path.insert(0,sys.argv[1]);'
                      'from reader_bridge import bridge;'
                      'signal.signal(signal.SIGTERM,lambda *_:sys.exit(143));'
                      'raise SystemExit(bridge(__import__("json").loads(sys.argv[2]),'
                      '__import__("json").loads(sys.argv[3]),__import__("json").loads(sys.argv[4])))')
        env = dict(os.environ, TMPDIR=str(self.root), PYTHONWARNINGS='ignore',
                   TRAJCLI_FRAME_CACHE_MIB=str(cache), TRAJCLI_PREFETCH_FRAMES=str(prefetch),
                   TRAJCLI_REMOTE_STATS=str(self.root / 'stats.jsonl'),
                   REQUEST_LOG=str(self.root / 'requests.jsonl'))
        worker = subprocess.Popen([sys.executable, '-u', '-c', invocation, str(HELPERS),
                                   json.dumps(command), json.dumps(compressed), json.dumps(arguments)],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)
        self.workers.append(worker)
        return worker, Decoded(worker.stdout, False)

    def finish(self, worker):
        worker.stdin.write(b'{"shutdown":true}\n')
        worker.stdin.flush()
        worker.wait(timeout=15)
        self.assertEqual(worker.returncode, 0, worker.stderr.read().decode())
        self.assertEqual(worker.stdout.read(), b'')
        caches = list(self.root.glob('trajcli-frame-cache-*/session-*'))
        self.assertEqual(caches, [])
        return json.loads((self.root / 'stats.jsonl').read_text().splitlines()[-1])

    def request(self, worker, reader, **value):
        worker.stdin.write((json.dumps(value) + '\n').encode())
        worker.stdin.flush()
        return response(reader)


class BridgeTests(BridgeHarness, unittest.TestCase):
    def test_cached_binary_matches_and_compressed_and_plain_streams_agree(self):
        packets = []
        for compressed in (False, True):
            worker, reader = self.start(compressed=compressed)
            self.assertEqual(json.loads(reader.line())['type'], 'topology')
            first = response(reader)[0]
            repeated = self.request(worker, reader, frame=0)[0]
            self.assertEqual(first, repeated)
            forward = self.request(worker, reader, frame=7, aligned=False)[0]
            self.assertEqual(self.request(worker, reader, frame=7, aligned=False)[0], forward)
            packets.append(forward)
            stats = self.finish(worker)
            self.assertEqual(stats['cache_hits'], 2)
        self.assertEqual(*packets)

    def test_mutation_disables_cache_and_preserves_topology(self):
        worker, reader = self.start()
        reader.line(); response(reader)
        packet, header, changed = self.request(worker, reader, frame=0, selection='all')
        self.assertTrue(changed)
        self.assertIn(b'"changed":true', packet)
        self.request(worker, reader, frame=0)
        self.request(worker, reader, frame=0)
        stats = self.finish(worker)
        self.assertEqual(stats['cache_hits'], 0)
        requests = (self.root / 'requests.jsonl').read_text().splitlines()
        self.assertEqual(len(requests), 3)

    def test_prefetch_is_hidden_and_used_for_the_next_frame(self):
        worker, reader = self.start(prefetch=3)
        reader.line(); response(reader)
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            log = self.root / 'requests.jsonl'
            if log.exists() and len(log.read_text().splitlines()) == 3:
                break
            time.sleep(.01)
        self.assertFalse(select.select([worker.stdout], [], [], 0)[0])
        self.assertEqual(self.request(worker, reader, frame=2)[1]['frame'], 2)
        self.assertGreaterEqual(self.finish(worker)['cache_hits'], 1)

    def test_termination_removes_owned_cache(self):
        worker, reader = self.start()
        reader.line(); response(reader)
        self.assertEqual(len(list(self.root.glob('trajcli-frame-cache-*/session-*'))), 1)
        worker.terminate(); worker.communicate(timeout=10)
        self.assertEqual(list(self.root.glob('trajcli-frame-cache-*/session-*')), [])

    def test_truncated_compressed_stream_is_rejected(self):
        with tempfile.TemporaryFile() as stream:
            stream.write(zlib.compress(b'test')[:-1]); stream.seek(0)
            reader = Decoded(stream, True)
            with self.assertRaises(ValueError):
                while reader.more():
                    pass


class ScientificTransportTests(BridgeHarness, unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from test_reader import ReaderTests
        cls.fixture = ReaderTests
        cls.fixture.setUpClass()

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def test_group_discovery_defaults_exclude_water_and_union_preserves_atom_order(self):
        import MDAnalysis as mda
        source = discovery_source()
        value = subprocess.check_output([sys.executable, '-c', source, str(ROOT),
                                        json.dumps([self.fixture.top, '--trajectory', self.fixture.xtc])],
                                       env=dict(os.environ, PYTHONWARNINGS='ignore'), text=True)
        groups = json.loads(value)['groups']
        expression, labels = choose(groups, '')
        self.assertEqual(labels, ['Protein'])
        universe = mda.Universe(self.fixture.top)
        self.assertEqual(universe.select_atoms(expression).indices.tolist(), [0, 1, 3, 4, 5, 6, 8, 9])
        expression, labels = choose(groups, 'Protein, Water, Protein')
        self.assertEqual(labels, ['Protein', 'Water'])
        self.assertEqual(universe.select_atoms(expression).indices.tolist(), list(range(10)))
        with self.assertRaises(ValueError):
            choose(groups, 'unknown group')

    def test_actual_reader_cache_prefetch_seek_alignment_and_pbc_preserve_coordinates(self):
        source = ('import sys\nsys.path.insert(0,' + repr(str(ROOT / 'scripts')) + ')\n'
                  + 'MOLECULE_NAMES=' + repr(json.loads((ROOT / 'assets/molecule-names.json').read_text()))
                  + '\nPROPERTY_CODE=' + repr((ROOT / 'src/trajectory_properties.py').read_text())
                  + '\n' + (ROOT / 'src/trajectory_reader.py').read_text())
        arguments = [self.fixture.top, self.fixture.xtc, '--binary', '--initial-frame', '0',
                     '--no-water-cache', '--fit', 'protein', '--select', 'protein', '--pbc', 'continuous']
        snapshots = []
        for cache, prefetch in ((0, 0), (1, 3)):
            worker, reader = self.start(source, arguments, prefetch=prefetch, cache=cache)
            metadata = json.loads(reader.line())
            self.assertEqual(len(metadata['atoms']), 8)
            response(reader)
            frames = []
            for n, aligned in ((5, True), (0, True), (9, False), (5, True), (3, False), (15, True), (0, True)):
                packet, header, _ = self.request(worker, reader, frame=n, aligned=aligned)
                frames.append((header['frame'], packet[-header['count'] * 12:]))
            snapshots.append(frames)
            self.finish(worker)
        self.assertEqual(*snapshots)


if __name__ == '__main__':
    unittest.main()
