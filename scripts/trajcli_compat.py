"""Reuse existing user data without moving files or changing active sessions."""
import os
from pathlib import Path


def application_directory(root, current="trajcli", previous="proteinview"):
    root = Path(root)
    path, legacy = root / current, root / previous
    return legacy if not path.exists() and legacy.is_dir() else path


def environment(name, default=None, environ=None):
    values = os.environ if environ is None else environ
    if name in values:
        return values[name]
    return values.get(name.replace("TRAJCLI_", "PROTEINVIEW_", 1), default)
