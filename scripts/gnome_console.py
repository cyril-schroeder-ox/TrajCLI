"""GNOME Console appearance adapter; works through GNOME APIs on X11/Wayland.

Console exposes one application-wide font setting, not per-tab settings. Observe
only its top-level window names over AT-SPI, and lease the font while any selected
viewer tab has an advancing title. Never inspect terminal text or widget children.
"""

import fcntl
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from trajcli_compat import application_directory, environment
from terminal_font import FONT_FILES

SCHEMA = "org.gnome.Console"
SERVICE = "proteinview-font-companion.service"  # Stable upgrade identity.
FONT_FAMILY = "TrajCLI Geometry Fine Dots"
KEYS = ("custom-font", "use-system-font")


def xdg_path(name, fallback, home=None, environ=None):
    home = Path(home) if home is not None else Path.home()
    environ = os.environ if environ is None else environ
    value = Path(environ.get(name) or "")
    return value if value.is_absolute() else home / fallback


def locations(home=None, environ=None):
    data = xdg_path("XDG_DATA_HOME", ".local/share", home, environ)
    config = xdg_path("XDG_CONFIG_HOME", ".config", home, environ)
    state = xdg_path("XDG_STATE_HOME", ".local/state", home, environ)
    return (
        application_directory(data) / "terminal-helper",
        config / "systemd/user" / SERVICE,
        application_directory(state) / "gnome-console",
    )


def is_console_process(pid, proc=Path("/proc")):
    """Identify the owning executable, not a translated or spoofed app title."""
    try:
        entry = proc / str(int(pid))
        return entry.stat().st_uid == os.getuid() and (entry / "exe").resolve(
            strict=True
        ).name in ("kgx", "gnome-console")
    except (OSError, ValueError):
        return False


def verify_font(run=subprocess.run, which=shutil.which):
    """Reject silent Fontconfig fallback before touching Console preferences.

    A valid family name in GSettings alone does not prove the font is installed.
    This runs on setup/service startup, never in the viewer or per-frame loop.
    """
    matcher = which("fc-match")
    if not matcher:
        raise RuntimeError(
            "GNOME Console font verification needs Fontconfig (fc-match)"
        )
    try:
        result = run(
            [matcher, "--format=%{postscriptname}", FONT_FAMILY],
            capture_output=True,
            text=True,
            timeout=3,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise RuntimeError("Cannot verify the installed TrajCLI font") from error
    if result.returncode or result.stdout.strip() != "TrajCLIGeometryFineDots-Regular":
        raise RuntimeError(
            "TrajCLI Geometry is not selected by Fontconfig; rerun --terminal-only setup"
        )


class Desktop:
    """Lazy GI import keeps headless viewers and macOS independent of GNOME."""

    def __init__(self):
        try:
            import gi

            gi.require_version("Atspi", "2.0")
            gi.require_version("Pango", "1.0")
            from gi.repository import Atspi, Gio, GLib, Pango
        except (ImportError, ValueError) as error:
            raise RuntimeError(
                "GNOME Console setup needs system Python with PyGObject, "
                "AT-SPI 2 and Pango introspection bindings"
            ) from error
        schema = Gio.SettingsSchemaSource.get_default()
        schema = schema.lookup(SCHEMA, True) if schema else None
        if schema is None or any(not schema.has_key(key) for key in KEYS):
            raise RuntimeError(
                "Install GNOME Console (kgx) with custom-font/use-system-font settings"
            )
        self.Atspi, self.Gio, self.GLib, self.Pango = Atspi, Gio, GLib, Pango
        self.settings = Gio.Settings.new_full(schema, None, None)
        if any(not self.settings.is_writable(key) for key in KEYS):
            raise RuntimeError("GNOME Console font settings are locked by policy")
        verify_font()
        Atspi.set_timeout(800, 1000)

    def snapshot(self):
        # Save explicit/unset values separately so reset restores system defaults.
        return {
            key: value.unpack()
            if (value := self.settings.get_user_value(key)) is not None
            else None
            for key in KEYS
        }

    def font_settings(self):
        description = self.settings.get_string("custom-font")
        if self.settings.get_boolean("use-system-font") or not description:
            system = self.Gio.Settings.new("org.gnome.desktop.interface")
            description = system.get_string("monospace-font-name")
        font = self.Pango.FontDescription.from_string(description)
        font.set_family(FONT_FAMILY)
        return {"custom-font": font.to_string(), "use-system-font": False}

    def write(self, values):
        if any(not self.settings.is_writable(key) for key in KEYS):
            raise RuntimeError("GNOME Console font settings are locked by policy")
        self.settings.delay()
        try:
            for key in KEYS:
                if values[key] is None:
                    self.settings.reset(key)
                elif not self.settings.set_value(
                    key,
                    self.GLib.Variant(
                        "s" if key == "custom-font" else "b", values[key]
                    ),
                ):
                    raise RuntimeError("GNOME Console refused the font setting")
            self.settings.apply()
            self.Gio.Settings.sync()
        except Exception:
            self.settings.revert()
            raise

    def windows(self):
        # Dispatch notifications so AT-SPI's name cache tracks title updates.
        context = self.GLib.MainContext.default()
        for _ in range(100):
            if not context.pending():
                break
            context.iteration(False)
        desktop = self.Atspi.get_desktop(0)
        if desktop is None:
            raise RuntimeError("GNOME accessibility bus is unavailable")
        result = {}
        for i in range(min(desktop.get_child_count(), 1024)):
            app = desktop.get_child_at_index(i)
            pid = app.get_process_id()
            if not is_console_process(pid):
                continue
            for j in range(min(app.get_child_count(), 256)):
                window = app.get_child_at_index(j)
                window.clear_cache()
                if window.get_role() in (self.Atspi.Role.FRAME, self.Atspi.Role.WINDOW):
                    # The object path is stable when other windows close/reorder.
                    result[f"{pid}:{window.path}"] = window.get_name() or ""
        return result


class ConsoleCompanion:
    """One shared font transaction, with independent leases for Console windows."""

    def __init__(self, desktop, state):
        self.desktop = desktop
        self.state = Path(state)
        self.transaction = None
        self.clocks = {}
        self.blocked = False

    def save(self):
        self.state.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        fd, name = tempfile.mkstemp(prefix=".appearance-", dir=self.state.parent)
        try:
            with os.fdopen(fd, "w") as output:
                json.dump(self.transaction, output)
            os.replace(name, self.state)
        finally:
            Path(name).unlink(missing_ok=True)

    def restore(self):
        if self.transaction is None:
            return
        # A deliberate preference change wins. Do not overwrite it on exit.
        if self.desktop.snapshot() == self.transaction["managed"]:
            self.desktop.write(self.transaction["original"])
            if self.desktop.snapshot() != self.transaction["original"]:
                raise RuntimeError("GNOME Console has not restored the saved font")
        self.transaction = None
        self.save()

    def recover(self):
        if self.state.exists():
            self.transaction = json.loads(self.state.read_text())
            self.restore()

    def tick(self, windows, now):
        from font_companion import LEASE_SECONDS, presence

        current = {}
        for key, title in windows.items():
            marker = presence(title)
            if marker is None:
                continue
            old = self.clocks.get(key)
            current[key] = (
                marker,
                now if old and marker != old[0] else (old[1] if old else None),
            )
        self.clocks = current
        live = any(
            t is not None and now - t <= LEASE_SECONDS for _, t in current.values()
        )
        if self.transaction and self.desktop.snapshot() != self.transaction["managed"]:
            self.blocked = True
            self.restore()
        if not live:
            self.restore()
        if not current:
            self.blocked = False
        if live and not self.blocked and self.transaction is None:
            self.transaction = {
                "original": self.desktop.snapshot(),
                "managed": self.desktop.font_settings(),
            }
            self.save()  # Durable rollback information precedes every change.
            self.desktop.write(self.transaction["managed"])
            if self.desktop.snapshot() != self.transaction["managed"]:
                raise RuntimeError("GNOME Console did not select the requested font")


def systemd_quote(value):
    """ExecStart is not a shell; quote whitespace and escape systemd specifiers."""
    return (
        '"'
        + str(value)
        .replace("%", "%%")
        .replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("$", "$$")
        + '"'
    )


def install(
    source, home=None, environ=None, run=subprocess.run, desktop_factory=Desktop
):
    from install import copy_atomic

    # Preflight desktop APIs before creating a service that would only fail.
    desktop_factory()
    source = Path(source)
    root, unit, _ = locations(home, environ)
    script_dir = source / "scripts" if (source / "scripts").is_dir() else source / "bin"
    names = (
        "trajcli-font-companion",
        "gnome_console.py",
        "font_companion.py",
        "macos_terminal.py",
        "terminal_font.py",
        "install.py",
        "trajcli_sync.py",
        "trajcli_compat.py",
        "download_setup.py",
    )
    for name in names:
        if not (script_dir / name).is_file():
            raise RuntimeError("Incomplete font companion package: " + name)
    if unit.exists() and not any(marker in unit.read_text() for marker in ("# TrajCLI managed service", "# ProteinView managed service")):
        raise RuntimeError("The GNOME Console service path belongs to another service")
    if unit.exists():
        run(["systemctl", "--user", "stop", SERVICE], check=True, capture_output=True)
    (root / "bin").mkdir(parents=True, exist_ok=True)
    for name in names:
        copy_atomic(script_dir / name, root / "bin" / name, name == "trajcli-font-companion")
    assets = root / "assets/fonts"
    assets.mkdir(parents=True, exist_ok=True)
    for filename in FONT_FILES:
        font = source / "assets/fonts" / filename
        if font.resolve() != (assets / font.name).resolve():
            copy_atomic(font, assets / font.name)
    unit.parent.mkdir(parents=True, exist_ok=True)
    command = " ".join(
        systemd_quote(v)
        for v in (sys.executable, root / "bin/trajcli-font-companion", "--run")
    )
    unit.write_text(
        "# TrajCLI managed service\n[Unit]\nDescription=TrajCLI GNOME Console font companion\n"
        "After=graphical-session.target\nPartOf=graphical-session.target\n\n[Service]\n"
        f"ExecStart={command}\nRestart=on-failure\nRestartSec=3\nTimeoutStopSec=10\n"
        "\n[Install]\nWantedBy=graphical-session.target\n"
    )
    run(["systemctl", "--user", "daemon-reload"], check=True, capture_output=True)
    run(
        ["systemctl", "--user", "enable", "--now", SERVICE],
        check=True,
        capture_output=True,
    )
    return root, unit


def main(args):
    from font_companion import check_health, write_health

    if args.install:
        from install import setup_terminal

        setup_terminal(
            Path(__file__).resolve().parents[1], terminal_app="gnome-console"
        )
        return 0
    if args.status or args.stop:
        command = "is-active" if args.status else "stop"
        code = subprocess.run(
            ["systemctl", "--user", command, SERVICE], check=False
        ).returncode
        if args.status and code == 0:
            _, _, root = locations()
            return check_health(root, "active Console font transaction(s) verified")
        return code
    if not args.run:
        return 0
    _, _, root = locations()
    root.mkdir(parents=True, exist_ok=True, mode=0o700)
    with (root / "companion.lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError(
                "The GNOME Console companion is already running"
            ) from None
        desktop = Desktop()
        from download_setup import Downloads

        downloads = Downloads(root)
        worker = ConsoleCompanion(desktop, root / "appearance.json")
        stopping = False

        def stop(_signal, _frame):
            nonlocal stopping
            stopping = True

        for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
            signal.signal(sig, stop)
        last_error = None
        last_health = None
        health_written = 0.0
        try:
            worker.recover()
            while not stopping:
                try:
                    windows = desktop.windows()
                    worker.tick(windows, time.monotonic())
                    downloads.tick(
                        [
                            {
                                "window": key,
                                "pid": int(key.split(":", 1)[0]),
                                "title": title,
                            }
                            for key, title in windows.items()
                        ],
                        time.monotonic(),
                    )
                    last_error = None
                except (RuntimeError, OSError, ValueError, desktop.GLib.Error) as error:
                    worker.restore()
                    if str(error) != last_error:
                        print(str(error), file=sys.stderr, flush=True)
                        last_error = str(error)
                managed = int(worker.transaction is not None)
                health = (True, managed, last_error)
                if health != last_health or time.monotonic() - health_written >= 5:
                    write_health(root, *health)
                    last_health = health
                    health_written = time.monotonic()
                time.sleep(0.5)
        finally:
            downloads.close()
            worker.restore()
    return 0
