"""Optional Mac appearance companion for a viewer running in an existing SSH tab.

Only tab identities, titles and font settings are read. The process has
no network listener and never reads terminal text/history or simulation data.
Remote titles select a fixed bundled font; they cannot supply commands or paths.
"""

import argparse
import fcntl
import json
import os
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from trajcli_compat import application_directory, environment

from macos_terminal import MANAGED_FONT_NAMES, font_for_size, font_available, terminal, terminal_tabs
from terminal_font import FONT_FILES, install_terminal_fonts

LABEL = "org.proteinview.font-companion"  # Stable upgrade identity; one owner per terminal.
# Terminal can surround the application title with its own profile/TTY labels.
PRESENCE = re.compile(
    r"(?:TrajCLI|ProteinView) · (ASCII|Braille|FineDots|Octant|Quadrant|Blocks|Shaded|FullHD|Starting) · ([0-9]{2,12}):([0-5][0-9])(?:\D|$)"
)
LEASE_SECONDS = 6.0
RETRY_SECONDS = 5.0


def validate_font_size(size):
    if size is not None and (type(size) is not int or not 5 <= size <= 72):
        raise RuntimeError("Viewer font size must be an integer from 5 to 72")
    return size


def read_font_size(root):
    path = Path(root) / "font-settings.json"
    if not path.exists():
        return None
    if path.stat().st_size > 1024:
        raise RuntimeError("Font settings exceed 1 KiB")
    return validate_font_size(json.loads(path.read_text())["font_size"])


def presence(title):
    match = PRESENCE.search(title)
    return None if not match else (match[1], int(match[2]) * 60 + int(match[3]))


class Companion:
    """Font changes are transactions tied to one window/TTY, never a profile.

    Observe a clock advance before activating: a stale title left by a crashed
    viewer cannot acquire the font. Frozen clocks expire, even if SSH stays up.
    Inactive viewer tabs retain their font; returning checks the lease again.
    """

    def __init__(self, change, state=None, font_size=None):
        self.font_size = validate_font_size(font_size)
        self.font_name = font_for_size(font_size)
        self.change = change
        self.state = Path(state) if state else None
        self.active = {}
        self.pending = {}
        self.blocked = set()

    def save(self, records=None):
        if self.state is None:
            return
        self.state.parent.mkdir(parents=True, exist_ok=True)
        fd, name = tempfile.mkstemp(prefix=".font-state-", dir=self.state.parent)
        try:
            with os.fdopen(fd, "w") as output:
                json.dump(
                    list(self.active.values()) if records is None else records, output
                )
            os.replace(name, self.state)
        finally:
            Path(name).unlink(missing_ok=True)

    def release(self, key, record=None):
        saved = self.active[key]
        # Respect a deliberate user font change during the viewer session.
        if record is None or record["font"] == self.font_name:
            self.change(saved, saved["font"], saved["size"])
        del self.active[key]
        self.save()

    def recover(self):
        if self.state and self.state.exists():
            data = json.loads(self.state.read_text())
            # Recovery passes expected window+TTY and checks the current font
            # natively before changing anything. A recycled/closed tab is ignored.
            pending = []
            for saved in data:
                try:
                    self.change(saved, saved["font"], saved["size"], recover=True)
                except RuntimeError:
                    pending.append(saved)
            self.save(pending)
            if pending:
                raise RuntimeError(
                    "Waiting for Terminal permission to restore the saved font"
                )

    def tick(self, records, now):
        current = {(r["window"], r["tty"]): r for r in records}
        for key in list(self.active):
            record = current.get(key)
            marker = presence(record["title"]) if record else None
            saved = self.active[key]
            if key in self.blocked:
                self.release(key, record)
            elif saved.get("awaiting"):
                if record is None or marker is None:
                    self.release(key, record)
                elif not record.get("selected", True):
                    continue
                elif record["font"] == self.font_name and record["size"] == (self.font_size or saved["size"]):
                    # A timed-out AppleEvent may have completed in Terminal.
                    saved.pop("awaiting")
                    saved.update(marker=marker, advanced=now)
                elif record["font"] not in (saved["font"], self.font_name):
                    self.blocked.add(key)
                    self.release(key, record)
                elif marker == tuple(saved["marker"]) and now - saved["advanced"] > LEASE_SECONDS:
                    self.release(key, record)
                    self.pending[key] = marker
                else:
                    if marker != tuple(saved["marker"]):
                        saved.update(marker=marker, advanced=now)
                    if now >= saved["retry_after"]:
                        self.apply(key, saved, now)
            elif record and record["font"] != self.font_name:
                self.blocked.add(key)
                self.release(key, record)
            elif record and not record.get("selected", True):
                # Keep an inactive viewer tab stable. Some Terminal versions do
                # not expose its advancing OSC title until it is selected again.
                continue
            elif marker is None:
                self.release(key, record)
            elif marker != tuple(saved["marker"]):
                saved.update(marker=marker, advanced=now)
            elif now - saved["advanced"] > LEASE_SECONDS:
                self.release(key, record)
                self.pending[key] = marker
        for key, record in current.items():
            marker = presence(record["title"])
            if marker is None:
                self.pending.pop(key, None)
                self.blocked.discard(key)
                continue
            if key in self.active or key in self.blocked:
                continue
            previous = self.pending.get(key)
            self.pending[key] = marker
            if previous is None or previous == marker:
                continue
            saved = {k: record[k] for k in ("window", "tty", "font", "size")}
            saved.update(marker=marker, advanced=now)
            # Journal the original appearance before attempting the change.
            self.active[key] = saved
            self.save()
            self.apply(key, saved, now)
        self.pending = {k: v for k, v in self.pending.items() if k in current}

    def apply(self, key, saved, now):
        saved.update(awaiting=True, retry_after=now + RETRY_SECONDS)
        try:
            self.change(saved, self.font_name, self.font_size or saved["size"])
        except (subprocess.TimeoutExpired, OSError):
            # A temporary Automation failure must not permanently disable the
            # correct font until the viewer exits. Inspect before retrying.
            raise
        except RuntimeError:
            self.blocked.add(key)
            raise
        else:
            saved.pop("awaiting")

    def close(self):
        for key in list(self.active):
            try:
                self.release(key)
            except RuntimeError:
                # Leave the journal for a later recovery if Terminal refuses.
                pass


def change_font(saved, name, size, recover=False):
    # A closed tab must never turn into "whichever tab is now frontmost".
    if recover or name not in MANAGED_FONT_NAMES:
        result = terminal(
            saved["tty"], "--recover", name, str(saved["window"]), str(size)
        )
    else:
        result = terminal(saved["tty"], name, str(size), str(saved["window"]))
    if not recover and name in MANAGED_FONT_NAMES and result != name:
        raise RuntimeError("Terminal did not select the requested font")


def locations(home):
    home = Path(home)
    root = application_directory(home / "Library/Application Support", "TrajCLI", "ProteinView") / "terminal-helper"
    return root, home / "Library/LaunchAgents" / (LABEL + ".plist")


def write_health(root, font_ready, managed_tabs, error):
    """Expose verified appearance health, without titles, TTYs or screen text."""
    with tempfile.NamedTemporaryFile(mode="w", dir=root, delete=False) as output:
        staging = Path(output.name)
        json.dump(
            {
                "checked_at": time.time(),
                "font_ready": font_ready,
                "managed_tabs": managed_tabs,
                "error": error,
            },
            output,
        )
    try:
        staging.replace(root / "health.json")
    finally:
        staging.unlink(missing_ok=True)


def check_health(root, label="selected tab(s) verified using the font"):
    health = root / "health.json"
    if not health.is_file():
        print("Waiting for the first appearance check")
        return 1
    data = json.loads(health.read_text())
    if time.time() - data["checked_at"] > 20:
        print("Appearance checks are stale; inspect the log")
        return 1
    if data["error"]:
        print("Appearance check failed: " + data["error"])
        return 1
    print(f"Automatic switching ready; {data['managed_tabs']} {label}")
    return 0


def install(source, home=None, python=None, run=subprocess.run, font_size=None):
    if sys.platform != "darwin":
        raise RuntimeError(
            "The font companion is macOS-only; the HPC viewer stays on Linux"
        )
    home = Path(home) if home else Path.home()
    source = Path(source)
    font_size = validate_font_size(font_size)
    root, plist = locations(home)

    # Preflight all files before touching an existing installation.
    script_dir = source / "scripts" if (source / "scripts").is_dir() else source / "bin"
    names = (
        "trajcli-font-companion",
        "font_companion.py",
        "macos_terminal.py",
        "terminal_font.py",
        "trajcli_sync.py",
        "trajcli_compat.py",
        "download_setup.py",
    )
    for name in names:
        if not (script_dir / name).is_file():
            raise RuntimeError("Incomplete font companion package: " + name)
    install_terminal_fonts(source, home / "Library/Fonts")
    domain = "gui/" + str(os.getuid())
    if plist.exists():
        # Only our own service is stopped; its SIGTERM handler restores fonts.
        old = plistlib.loads(plist.read_bytes())
        if old.get("Label") != LABEL:
            raise RuntimeError("LaunchAgent path belongs to another service")
        run(
            ["launchctl", "bootout", domain + "/" + LABEL],
            check=False,
            capture_output=True,
        )
        # bootout returns before launchd has finished unregistering the job.
        # Registering immediately can fail with "Input/output error" (code 5).
        for _ in range(100):
            previous = run(
                ["launchctl", "print", domain + "/" + LABEL],
                check=False,
                capture_output=True,
            )
            if previous.returncode != 0:
                break
            time.sleep(0.1)
        else:
            raise RuntimeError(
                "The previous font helper is still stopping; retry setup"
            )
    (root / "bin").mkdir(parents=True, exist_ok=True)
    for name in names:
        destination = root / "bin" / name
        with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as stage:
            staging = Path(stage.name)
        try:
            shutil.copyfile(script_dir / name, staging)
            staging.chmod(0o755 if name == "trajcli-font-companion" else 0o644)
            staging.replace(destination)
        finally:
            staging.unlink(missing_ok=True)
    assets = root / "assets/fonts"
    assets.mkdir(parents=True, exist_ok=True)
    for filename in FONT_FILES:
        font = source / "assets/fonts" / filename
        if font.resolve() != (assets / font.name).resolve():
            shutil.copyfile(font, assets / font.name)
    if font_size is not None:
        with tempfile.NamedTemporaryFile(mode="w", dir=root, delete=False) as output:
            staging = Path(output.name)
            json.dump({"font_size": font_size}, output)
        try:
            staging.replace(root / "font-settings.json")
        finally:
            staging.unlink(missing_ok=True)
    plist.parent.mkdir(parents=True, exist_ok=True)
    config = {
        "Label": LABEL,
        "ProgramArguments": [
            str(Path(python or sys.executable).resolve()),
            str(root / "bin/trajcli-font-companion"),
            "--run",
        ],
        "RunAtLoad": True,
        "ProcessType": "Background",
        "ExitTimeOut": 10,
        "StandardErrorPath": str(root / "companion.log"),
        "StandardOutPath": str(root / "companion.log"),
    }
    plist.write_bytes(plistlib.dumps(config))
    run(["launchctl", "bootstrap", domain, str(plist)], check=True, capture_output=True)
    return root, plist


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument(
        "--install",
        action="store_true",
        help="one-time terminal setup; no Rust build or SSH changes",
    )
    action.add_argument(
        "--stop",
        action="store_true",
        help="stop the companion and restore managed tabs",
    )
    action.add_argument("--status", action="store_true")
    action.add_argument("--run", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--font-size", type=int, choices=range(5,73), help="Mac viewer font size; even sizes 6–20 pt have fitted cells; shell size is restored on exit")
    args = parser.parse_args(argv)
    if args.font_size is not None and (not args.install or sys.platform != "darwin"):
        parser.error("--font-size requires --install on macOS")
    if sys.platform == "linux":
        from gnome_console import main as gnome_main

        return gnome_main(args)
    if sys.platform != "darwin":
        parser.error("The companion supports macOS Terminal and GNOME Console")
    root, _plist = locations(Path.home())
    service = "gui/" + str(os.getuid()) + "/" + LABEL
    if args.install:
        root, _plist = install(Path(__file__).resolve().parents[1], font_size=args.font_size)
        print(
            "Installed the Mac font companion. Allow Terminal automation if macOS asks."
        )
        print("Keep working in your existing HPC SSH session: trajcli YOUR_INPUT")
        print("Status: python3 " + str(root / "bin/trajcli-font-companion") + " --status")
        return 0
    if args.status:
        result = subprocess.run(
            ["launchctl", "print", service], text=True, capture_output=True, check=False
        )
        running = result.returncode == 0 and "state = running" in result.stdout
        print("Running" if running else "Not running; use --install to enable it")
        print("Log: " + str(root / "companion.log"))
        return check_health(root) if running else 1
    if args.stop:
        subprocess.run(["launchctl", "bootout", service], check=True)
        print("Stopped. The helper leaves your font and Terminal profiles installed.")
        return 0
    if not args.run:
        parser.print_help()
        return 0
    root.mkdir(parents=True, exist_ok=True)
    with (root / "companion.lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError("The font companion is already running") from None
        from download_setup import Downloads

        downloads = Downloads(root)
        companion = Companion(change_font, root / "appearance.json", font_size=read_font_size(root))
        stopping = False

        def stop(_signal, _frame):
            nonlocal stopping
            stopping = True

        for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            signal.signal(sig, stop)
        recovered = False
        font_ready = False
        last_error = None
        last_health = None
        health_written = 0.0
        try:
            while not stopping:
                managed_tabs = 0
                try:
                    # A freshly installed font can take time to reach CoreText.
                    # Keep the service alive until registration becomes visible.
                    if not font_ready:
                        font_ready = font_available(companion.font_name)
                        if not font_ready:
                            raise RuntimeError(
                                "Waiting for the installed TrajCLI font to become available"
                            )
                    if not recovered:
                        companion.recover()
                        recovered = True
                    records = terminal_tabs()
                    companion.tick(records, time.monotonic())
                    downloads.tick(records, time.monotonic())
                    managed_tabs = sum(
                        (r["window"], r["tty"]) in companion.active
                        and r["font"] == companion.font_name
                        for r in records
                    )
                    last_error = None
                except (
                    RuntimeError,
                    OSError,
                    ValueError,
                    subprocess.TimeoutExpired,
                ) as error:
                    # Failures never enable arbitrary fonts or block the viewer.
                    # Deduplicate messages; don't log titles or terminal text.
                    message = ("Terminal appearance request timed out; retrying."
                               if isinstance(error, subprocess.TimeoutExpired) else str(error))
                    if message != last_error:
                        print(message, file=sys.stderr, flush=True)
                        last_error = message
                health = (font_ready, managed_tabs, last_error)
                if health != last_health or time.monotonic() - health_written >= 5:
                    write_health(root, *health)
                    last_health = health
                    health_written = time.monotonic()
                time.sleep(0.5)
        finally:
            downloads.close()
            companion.close()
    return 0
