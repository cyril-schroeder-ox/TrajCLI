#!/usr/bin/env python3
"""Compatibility entry point for the installed remote reader."""
import runpy,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"scripts"))
if __name__=="__main__":
 runpy.run_path(str(Path(__file__).resolve().parents[2]/"scripts/remote/remote_python.py"),run_name="__main__")
