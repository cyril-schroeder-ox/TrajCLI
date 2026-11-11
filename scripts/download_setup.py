"""Local export onboarding and event-driven transfers, shared by desktop companions.

SSH routes come only from the user's local SSH process, never remote titles.
Titles carry fixed settings/export counters, with no executable text or local paths.
"""

import json
import re
import shlex
import subprocess
import sys
from pathlib import Path
from trajcli_compat import application_directory

import trajcli_sync


class Cancelled(Exception):
    pass


def parse_ssh(argv):
    """Retain connection options, dropping the interactive command/TTY options."""
    if not argv or Path(argv[0]).name != "ssh":
        return None
    route = []
    values = set("BbcDEeFIiJLlmOopQRSWw")
    keep = set("FIiJlpS")
    i = 1
    while i < len(argv):
        token = argv[i]
        if token == "--":
            i += 1
            break
        if not token.startswith("-") or token == "-":
            break
        if token.startswith("-o"):
            value = token[2:]
            if not value:
                i += 1
                if i == len(argv):
                    return None
                value = argv[i]
            name = value.split("=", 1)[0].lower()
            if name in {
                "proxycommand",
                "proxyjump",
                "hostname",
                "user",
                "port",
                "identityfile",
                "identityagent",
                "certificatefile",
                "identitiesonly",
                "controlpath",
                "hostkeyalias",
                "userknownhostsfile",
                "globalknownhostsfile",
                "canonicalizehostname",
                "batchmode",
                "stricthostkeychecking",
            }:
                route += ["-o", value]
        elif len(token) >= 2 and token[1] in values:
            option = token[1]
            value = token[2:]
            if not value:
                i += 1
                if i == len(argv):
                    return None
                value = argv[i]
            if option in keep:
                route += ["-" + option, value]
        i += 1
    if i >= len(argv) or not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.@-]*", argv[i]):
        return None
    return {"host": argv[i], "ssh_args": route}


def infer_route(tty=None, pid=None, run=subprocess.run):
    """Read arguments only for SSH processes belonging to this terminal session."""
    try:
        if tty:
            if not re.fullmatch(r"/dev/(?:ttys[0-9]+|pts/[0-9]+)", tty):
                return None
            rows = run(
                ["ps", "-t", tty.removeprefix("/dev/"), "-o", "pid=,comm="],
                check=False,
                text=True,
                capture_output=True,
                timeout=2,
            ).stdout.splitlines()
            candidates = [
                int(row.split(None, 1)[0])
                for row in rows
                if len(row.split(None, 1)) == 2
                and Path(row.split(None, 1)[1]).name == "ssh"
            ]
        elif pid:
            rows = run(
                ["ps", "-eo", "pid=,ppid=,comm="],
                check=False,
                text=True,
                capture_output=True,
                timeout=2,
            ).stdout.splitlines()
            processes = [
                row.split(None, 2) for row in rows if len(row.split(None, 2)) == 3
            ]
            owned = {int(pid)}
            for _ in range(32):
                children = {
                    int(p) for p, parent, _ in processes if int(parent) in owned
                }
                if children <= owned:
                    break
                owned |= children
            candidates = [
                int(p)
                for p, _, command in processes
                if int(p) in owned and Path(command).name == "ssh"
            ]
        else:
            return None
        routes = {}
        for candidate in candidates:
            line = run(
                ["ps", "-p", str(candidate), "-o", "args="],
                check=False,
                text=True,
                capture_output=True,
                timeout=2,
            ).stdout.strip()
            route = parse_ssh(shlex.split(line))
            if route:
                routes[json.dumps(route, sort_keys=True)] = route
        return next(iter(routes.values())) if len(routes) == 1 else None
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


MAC_ENTRY = r"""
on run argv
    try
        set result to display dialog (item 1 of argv) default answer (item 2 of argv) with title "TrajCLI downloads" buttons {"Cancel", "Save"} default button "Save"
        return text returned of result
    on error number -128
        error "Cancelled" number -128
    end try
end run
"""


def ask_gui(prompt, default):
    if sys.platform == "darwin":
        result = subprocess.run(
            ["osascript", "-e", MAC_ENTRY, "--", prompt, default],
            text=True,
            capture_output=True,
            check=False,
        )
        if result.returncode:
            raise Cancelled
        return result.stdout.rstrip("\n")
    # Console already uses GTK 4. Keep this import confined to local onboarding;
    # headless viewers and the downloader have no GTK/PyGObject dependency.
    try:
        import gi

        gi.require_version("Gtk", "4.0")
        from gi.repository import GLib, Gtk
    except (ImportError, ValueError) as error:
        raise RuntimeError(
            "Folder setup needs GTK 4 Python bindings; alternatively run trajcli-sync --configure in a local terminal"
        ) from error
    Gtk.init()
    loop = GLib.MainLoop()
    dialog = Gtk.Dialog(title="TrajCLI downloads", modal=True)
    dialog.add_button("Cancel", Gtk.ResponseType.CANCEL)
    dialog.add_button("Save", Gtk.ResponseType.OK)
    content = dialog.get_content_area()
    content.set_margin_top(16)
    content.set_margin_bottom(16)
    content.set_margin_start(16)
    content.set_margin_end(16)
    content.append(Gtk.Label(label=prompt, wrap=True, max_width_chars=60))
    entry = Gtk.Entry(text=default, hexpand=True)
    content.append(entry)
    answer = []

    def response(_dialog, code):
        if code == Gtk.ResponseType.OK:
            answer.append(entry.get_text())
        dialog.destroy()
        loop.quit()

    dialog.connect("response", response)
    dialog.present()
    loop.run()
    if not answer:
        raise Cancelled
    return answer[0]


def configure(values=None, *, gui=False, tty=None, pid=None, ask=None):
    """One-time guided setup. Cancelling never changes an existing preference."""
    values = dict(values or {})
    route = infer_route(tty, pid)
    if route and not values.get("host"):
        values.update(route)
    if ask is None:
        if gui:
            ask = ask_gui
        elif sys.stdin.isatty():
            ask = lambda prompt, default: (
                input(f"{prompt} [{default}]: ").strip() or default
            )
        else:
            raise RuntimeError(
                "Run trajcli-sync --configure in a local terminal, or use --gui"
            )
    if not values.get("host"):
        values["host"] = ask(
            "SSH host or existing SSH alias for your viewer", ""
        ).strip()
    values.setdefault("remote_dir", "~/trajcli-exports")
    default = values.get("local_dir", str(application_directory(Path.home() / "Pictures", "TrajCLI", "ProteinView")))
    values["local_dir"] = str(
        Path(
            ask(
                f"Save images and videos from {values['host']} in which local folder?\nThe folder will be created if needed.",
                default,
            )
        )
        .expanduser()
        .resolve()
    )
    # Validate the exact transport before saving; no network access occurs here.
    trajcli_sync.command(
        **{
            k: values[k]
            for k in ("host", "remote_dir", "local_dir", "ssh_config", "ssh_args")
            if k in values
        }
    )
    Path(values["local_dir"]).mkdir(parents=True, exist_ok=True)
    trajcli_sync.save_config(values)
    return values


class Downloads:
    """Keep configuration dialogs and transfers outside the font/render loop."""

    def __init__(self, root):
        self.root = Path(root)
        self.clocks = {}
        self.requests = set()
        self.prompted = set()
        self.dialog = None
        self.transfer = None
        self.exports = {}
        self.pending = None
        self.log = None

    def spawn(self, argv):
        if self.log is None:
            self.root.mkdir(parents=True, exist_ok=True)
            self.log = (self.root / "downloads.log").open("a")
        return subprocess.Popen(
            argv,
            stdin=subprocess.DEVNULL,
            stdout=self.log,
            stderr=self.log,
            start_new_session=True,
        )

    def tick(self, records, now):
        from font_companion import LEASE_SECONDS, presence

        current = {}
        live = []
        request = None
        exports = {}
        for record in records:
            key = (record.get("window"), record.get("tty", record.get("pid")))
            marker = presence(record["title"])
            if marker is None:
                continue
            old = self.clocks.get(key)
            if old and marker[1] < old[0][1]:
                self.requests = {item for item in self.requests if item[0] != key}
                self.exports.pop(key, None)
                self.prompted.discard(key)
            advanced = now if old and old[0] != marker else (old[1] if old else None)
            current[key] = (marker, advanced)
            if advanced is not None and now - advanced <= LEASE_SECONDS:
                live.append(record)
                saved = re.search(r" · export ([0-9]{1,12})(?:\D|$)", record["title"])
                if saved:
                    exports[key] = saved[1]
                    if self.exports.get(key) != saved[1]:
                        self.pending = record
                token = re.search(
                    r" · downloads ([0-9]{1,12})(?:\D|$)", record["title"]
                )
                if token and (key, token[1]) not in self.requests:
                    request = record
                    self.requests.add((key, token[1]))
        # Retain seen counters until a session ends; no remote directory polling.
        self.exports = {
            key: value for key, value in self.exports.items() if key in current
        }
        self.exports.update(exports)
        self.clocks = current
        if not current:
            self.requests.clear()
        if self.dialog and self.dialog.poll() is not None:
            self.dialog = None
        path = trajcli_sync.config_path()
        configured = path.is_file()
        # A fresh remote viewer can offer setup. Local viewers need no downloader.
        self.prompted.intersection_update(current)
        if not configured:
            for record in live:
                key = (record.get("window"), record.get("tty", record.get("pid")))
                if key in self.prompted:
                    continue
                self.prompted.add(key)
                if infer_route(record.get("tty"), record.get("pid")):
                    request = record
                    break
        if request and self.dialog is None:
            argv = [sys.executable, str(Path(trajcli_sync.__file__)), "--configure", "--gui"]
            if request.get("tty"):
                argv += ["--tty", request["tty"]]
            elif request.get("pid"):
                argv += ["--pid", str(request["pid"])]
            self.dialog = self.spawn(argv)
        if self.transfer and self.transfer.poll() is not None:
            self.transfer = None
        if (
            configured
            and self.pending
            and self.dialog is None
            and self.transfer is None
        ):
            record, self.pending = self.pending, None
            # Access proxies can regenerate SSH config paths on reconnect.
            # Refresh only when actually transferring, using the matching local SSH.
            route = infer_route(record.get("tty"), record.get("pid"))
            if route:
                values = json.loads(path.read_text())
                if (
                    values.get("host") == route["host"]
                    and values.get("ssh_args") != route["ssh_args"]
                ):
                    values.update(route)
                    trajcli_sync.save_config(values)
            self.transfer = self.spawn([sys.executable, str(Path(trajcli_sync.__file__))])

    def close(self):
        # A completed export may still be copying when the viewer/helper exits.
        # Let the bounded, one-shot child finish; it has no watch/retry loop.
        if self.log:
            self.log.close()
