"""Optional local font setup; never edits a Terminal profile.

The geometric font is an original project asset. Install it on the computer
hosting the terminal window, even when the viewer runs elsewhere over SSH.
Linux uses Fontconfig's XDG user-font directory; no distribution tools are needed.
"""

from pathlib import Path
import hashlib
import os
import shutil
import sys
import tempfile

FONT_FILE = "ProteinViewGeometry-Regular.ttf"
FINE_FONT_FILE = "ProteinViewGeometryFineDots-Regular.ttf"
FONT_FILES = (FONT_FILE, FINE_FONT_FILE)
# Only a known shipped asset can be upgraded automatically. Unknown user fonts
# remain protected; the previous owned font is kept outside the TTF extension.
PREVIOUS_FINE_SHA256 = "0c4e8e23e5fb76d2cfced7b612a41f4d5aba04522dad96b9dedca646928f99d9"


def user_font_directory(home=None, environ=None):
    """Use platform standards; relative XDG paths are invalid and ignored."""
    home = Path(home) if home is not None else Path.home()
    environ = os.environ if environ is None else environ
    if sys.platform == "darwin":
        return home / "Library/Fonts"
    if sys.platform == "linux":
        data = Path(environ.get("XDG_DATA_HOME") or "")
        if not data.is_absolute():
            data = home / ".local/share"
        return data / "fonts/ProteinView"
    raise RuntimeError("Terminal font setup supports macOS and Linux")


def install_terminal_fonts(source, directory=None):
    source = Path(source)
    for filename in FONT_FILES:
        if not (source / "assets/fonts" / filename).is_file():
            raise RuntimeError("Bundled ProteinView font is missing: " + filename)
    return [install_terminal_font(source / "assets/fonts" / name, directory, filename=name) for name in FONT_FILES]


def install_terminal_font(source, directory=None, filename=FONT_FILE):
    """Install the bundled asset for this account; preserve conflicting files.

    ``directory`` allows isolated installer tests. It is not exposed as a user
    option, so normal installations have one predictable, removable location.
    """
    if sys.platform not in ("darwin", "linux"):
        raise RuntimeError("Terminal font setup supports macOS and Linux")
    source = Path(source)
    directory = Path(directory) if directory is not None else user_font_directory()
    if filename not in FONT_FILES:
        raise RuntimeError("Unknown bundled ProteinView font")
    destination = directory / filename
    upgrade = False
    if destination.exists():
        if (
            hashlib.sha256(destination.read_bytes()).digest()
            != hashlib.sha256(source.read_bytes()).digest()
        ):
            if (filename == FINE_FONT_FILE and not destination.is_symlink()
                and hashlib.sha256(destination.read_bytes()).hexdigest() == PREVIOUS_FINE_SHA256):
                upgrade = True
            else:
                raise RuntimeError(
                    f"{destination} already contains a different font. Move it aside before installing this version."
                )
        else:
            return destination
    directory.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix=".proteinview-font-", dir=directory)
    staging = Path(name)
    try:
        os.close(fd)
        shutil.copyfile(source, staging)
        staging.chmod(0o644)
        # A hard link publishes atomically without replacing an existing file.
        if upgrade:
            old = destination.read_bytes()
            if hashlib.sha256(old).hexdigest() != PREVIOUS_FINE_SHA256:
                raise RuntimeError("Installed font changed during upgrade")
            backup = destination.with_name(destination.name + ".previous-" + PREVIOUS_FINE_SHA256[:12])
            if backup.exists():
                if backup.read_bytes() != old:
                    raise RuntimeError("Font backup path contains a different file")
            else:
                os.link(destination, backup)
            os.replace(staging, destination)
        else:
            os.link(staging, destination)
    finally:
        staging.unlink(missing_ok=True)
    return destination
