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


def selection_expression(expression):
    """Expand 'within DIST [Å|A|nm] of (...)'; unqualified lengths are Å.

    Include the reference itself, matching geometric 'within' semantics. Keep
    MDAnalysis around unchanged (it excludes reference atoms). No eval or shell.
    """
    expression = re.sub(r"\batomnr\b", "bynum", expression)
    expression = re.sub(r"\bresnr\b", "resnum", expression)
    pattern = re.compile(
        r"\bwithin\s+([+\-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+\-]?\d+)?)\s*(angstroms?|Å|A|nm)?\s*(?:of\s+)?",
        re.IGNORECASE,
    )
    match = pattern.search(expression)
    if match is None:
        return expression
    distance = float(match.group(1))
    if (match.group(2) or "").lower() == "nm":
        distance *= 10
    if not __import__("math").isfinite(distance) or distance <= 0:
        raise ValueError(
            "within requires a positive finite distance (Å by default; nm accepted)"
        )
    start = match.end()
    if start >= len(expression):
        raise ValueError("Use within 5 of (protein), with a reference selection")
    if expression[start] == "(":
        depth = 1
        end = start + 1
        while end < len(expression) and depth:
            depth += (expression[end] == "(") - (expression[end] == ")")
            end += 1
        if depth:
            raise ValueError("Unbalanced within reference parentheses")
        reference = expression[start + 1 : end - 1]
    else:
        reference = expression[start:]
        end = len(expression)
    reference = selection_expression(reference.strip())
    if not reference:
        raise ValueError("within needs a reference selection")
    replacement = f"((around {distance:.12g} ({reference})) or ({reference}))"
    return selection_expression(
        expression[: match.start()] + replacement + expression[end:]
    )
