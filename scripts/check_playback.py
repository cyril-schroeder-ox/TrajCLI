"""Local playback/cache performance check; outputs scalar diagnostics only."""
import importlib.util
import json
from pathlib import Path
import sys
import time
import numpy as np

path = Path(__file__).resolve().parents[1] / 'src/trajectory_reader.py'
spec = importlib.util.spec_from_file_location('reader', path)
reader = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reader)
topology, trajectory = sys.argv[1:3]
results = {}
readers = []
for label, enabled in [('original', False), ('water_free', True)]:
    start = time.monotonic()
    r = reader.Reader(topology, trajectory, water_cache=enabled)
    setup = time.monotonic() - start
    start = time.monotonic()
    for frame in range(1, min(101, len(r.u.trajectory))):
        r.frame(frame)
    elapsed = time.monotonic() - start
    results[label] = dict(setup_seconds=setup, frames_per_second=min(100,len(r.u.trajectory)-1)/elapsed,
                          decoded_atoms=len(r.u.atoms), frames=len(r.u.trajectory))
    readers.append(r)
for frame in (0, 50, 100):
    a, b = [r.frame(frame) for r in readers]
    assert a['time_ps'] == b['time_ps']
    assert np.allclose(a['positions'], b['positions'], atol=0.0001)
assert readers[0].metadata()['atoms'] == readers[1].metadata()['atoms']
results['equivalent_original_mapping_and_frames'] = True
cache = readers[1].cache_path
results['original_bytes'] = Path(trajectory).stat().st_size
results['cache_bytes'] = Path(cache).stat().st_size if cache else None
print(json.dumps(results, indent=2))
