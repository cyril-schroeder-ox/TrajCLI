"""Resolve trajectory paths without opening coordinates or importing MDAnalysis."""
import glob
import os
import re
from pathlib import Path

TRAJECTORY_SUFFIXES = {'.xtc', '.trr', '.dcd', '.nc', '.netcdf', '.pdb', '.gro', '.xyz'}

def natural_key(path):
    return [(0, int(part)) if part.isdigit() else (1, part.casefold())
            for part in re.split(r'(\d+)', str(path))]


def resolve_trajectories(patterns, exclude=()):
    """Preserve argument order; naturally sort each pattern; canonical deduplication."""
    seen = {str(Path(p).expanduser().resolve()) for p in exclude}
    result = []
    for pattern in patterns:
        pattern = os.path.expanduser(str(pattern))
        pattern = re.sub(r'(?:\*\*/)+\*\*', '**', pattern)
        wildcard = glob.has_magic(pattern)
        paths = sorted(set(glob.iglob(pattern, recursive=True)), key=lambda p: (natural_key(p), p)) if wildcard else [pattern]
        matched = False
        for value in paths:
            p = Path(value)
            if wildcard and (not p.is_file() or p.suffix.lower() not in TRAJECTORY_SUFFIXES):
                continue
            if not p.is_file():
                raise ValueError('Trajectory does not exist: ' + str(p))
            canonical = str(p.resolve())
            matched = True
            if canonical not in seen:
                seen.add(canonical)
                result.append(canonical)
        if not matched:
            raise ValueError('No trajectory files match: ' + pattern)
    return result
