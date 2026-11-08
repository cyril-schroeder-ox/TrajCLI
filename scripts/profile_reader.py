"""Small local-only performance diagnostic; prints timings, never coordinates."""
import cProfile
import importlib.util
from pathlib import Path
import pstats
import sys

path=Path(__file__).resolve().parents[1]/'src/trajectory_reader.py'
spec=importlib.util.spec_from_file_location('reader',path)
reader=importlib.util.module_from_spec(spec);spec.loader.exec_module(reader)
profile=cProfile.Profile();profile.enable()
r=reader.Reader(sys.argv[1],sys.argv[2])
for i in range(1,min(6,len(r.u.trajectory))):r.frame(i)
profile.disable();pstats.Stats(profile).sort_stats('cumtime').print_stats(20)
