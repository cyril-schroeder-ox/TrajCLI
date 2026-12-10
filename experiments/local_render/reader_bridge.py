"""Compatibility import; runtime code lives in scripts/remote."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"scripts"))
from remote.reader_bridge import *
