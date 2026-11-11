"""Opt-in local pull of finished viewer exports; no transfer runs inside trajcli."""

import argparse
import base64
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from trajcli_compat import application_directory, environment


def config_path():
    root = Path(os.environ.get("XDG_CONFIG_HOME") or "")
    if not root.is_absolute():
        root = Path.home() / ".config"
    return application_directory(root) / "sync.json"


def ssh_transport(encoded, argv):
    """Rsync calls this local adapter. Only SSH interprets the quoted command.

    Keeping the directory here avoids old rsync/OpenRSYNC stripping remote-path
    quotes before SSH sees them. No remote Python installation is required.
    """
    options = json.loads(base64.urlsafe_b64decode(encoded))
    ssh = options["ssh"]
    while argv and argv[0] == "-l":
        ssh += argv[:2]
        argv = argv[2:]
    if len(argv) < 2:
        raise ValueError("Incomplete rsync SSH transport invocation")
    host, server = argv[0], argv[1:]
    folder = options["directory"]
    folder = (
        ('"$HOME"/' + shlex.quote(folder[2:]))
        if folder.startswith("~/")
        else shlex.quote(folder)
    )
    # Rsync versions pass either one command string or separate server arguments.
    server = shlex.split(server[0]) if len(server) == 1 else server
    remote = "cd -- " + folder + " && " + shlex.join(server)
    os.execvp(ssh[0], [*ssh, "--", host, remote])


def command(
    host,
    remote_dir,
    local_dir,
    ssh_config=None,
    rsync="rsync",
    transport=None,
    ssh_args=None,
):
    if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.@-]*", host):
        raise ValueError(
            "Use a host/SSH alias, optionally USER@HOST; not a shell command or URL"
        )
    if not remote_dir or any(c in remote_dir for c in "\x00\r\n"):
        raise ValueError("Choose a nonempty remote export directory")
    ssh = transport or [
        "ssh",
        "-oBatchMode=yes",
        "-oConnectTimeout=10",
        "-oServerAliveInterval=15",
    ]
    if ssh_args:
        if not isinstance(ssh_args, list) or any(
            not isinstance(v, str) or "\x00" in v for v in ssh_args
        ):
            raise ValueError("Invalid saved SSH connection options")
        ssh += ssh_args
    if ssh_config:
        ssh += ["-F", str(Path(ssh_config).expanduser().resolve())]
    options = base64.urlsafe_b64encode(
        json.dumps({"directory": remote_dir, "ssh": ssh}).encode()
    ).decode()
    wrapper = [
        sys.executable,
        str(Path(__file__).resolve()),
        "--ssh-transport",
        options,
    ]
    return [
        rsync,
        "-rt",
        "--update",
        "--partial-dir=.trajcli-sync-partial",
        "--include=*.png",
        "--include=*.gif",
        "--include=*.mp4",
        "--include=*.PNG",
        "--include=*.GIF",
        "--include=*.MP4",
        "--exclude=*",
        "-e",
        shlex.join(wrapper),
        "--",
        host + ":./",
        str(Path(local_dir).expanduser().resolve()) + "/",
    ]


def save_config(values, path=None):
    path = Path(path) if path else config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix=".sync-", dir=path.parent)
    try:
        with os.fdopen(fd, "w") as output:
            json.dump(values, output, indent=2)
            output.write("\n")
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def main(argv=None):
    raw = sys.argv[1:] if argv is None else argv
    if len(raw) >= 3 and raw[0] == "--ssh-transport":
        ssh_transport(raw[1], raw[2:])
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--configure",
        action="store_true",
        help="Choose/change the remembered local download folder",
    )
    parser.add_argument(
        "--gui", action="store_true", help="Use a local desktop setup dialog"
    )
    parser.add_argument("--tty", help=argparse.SUPPRESS)
    parser.add_argument("--pid", type=int, help=argparse.SUPPRESS)
    parser.add_argument("--host", help="SSH host alias, optionally USER@HOST")
    parser.add_argument(
        "--remote-dir", help="Dedicated export folder on the viewer host"
    )
    parser.add_argument(
        "--local-dir", type=Path, help="Local destination, e.g. ~/Pictures/TrajCLI"
    )
    parser.add_argument(
        "--ssh-config", type=Path, help="Optional existing SSH config file"
    )
    parser.add_argument(
        "--save",
        action="store_true",
        help="Remember this configuration for later invocations",
    )
    parser.add_argument(
        "--watch", action="store_true", help="Keep downloading new exports until Ctrl+C"
    )
    parser.add_argument(
        "--interval", type=float, default=5, help="Polling interval, minimum 2 seconds"
    )
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)
    if not 2 <= args.interval <= 3600:
        parser.error("--interval must be between 2 and 3600 seconds")
    saved = json.loads(config_path().read_text()) if config_path().exists() else {}
    values = {
        name: str(value) if isinstance(value, Path) else value
        for name in ("host", "remote_dir", "local_dir", "ssh_config", "ssh_args")
        if (value := getattr(args, name, None) or saved.get(name)) is not None
    }
    if args.configure or any(
        not values.get(name) for name in ("host", "remote_dir", "local_dir")
    ):
        from download_setup import Cancelled, configure

        try:
            values = configure(values, gui=args.gui, tty=args.tty, pid=args.pid)
        except Cancelled:
            return 0
        if args.configure:
            print(
                "Download preferences saved. The local companion applies them after each completed export."
            )
            return 0
    executable = shutil.which("rsync")
    if not executable:
        parser.error(
            "Install rsync on this computer; rsync is also needed on the remote host"
        )
    try:
        argv = command(**values, rsync=executable)
    except ValueError as error:
        parser.error(str(error))
    if args.dry_run:
        argv.insert(1, "--dry-run")
    destination = Path(values["local_dir"]).expanduser()
    if not args.dry_run:
        destination.mkdir(parents=True, exist_ok=True)
    if args.save:
        save_config(values)
    last_error = None
    while True:
        try:
            result = subprocess.run(
                argv, check=False, capture_output=True, text=True, timeout=120
            )
            if result.returncode:
                message = f"Export download failed ({result.returncode}): {result.stderr.strip()}"
                if not args.watch:
                    print(message, file=sys.stderr)
                    return result.returncode
                if message != last_error:
                    print(message, file=sys.stderr, flush=True)
                last_error = message
            else:
                if result.stdout:
                    print(result.stdout, end="", flush=True)
                if last_error:
                    print("Export connection restored", flush=True)
                last_error = None
                if not args.watch:
                    return 0
        except subprocess.TimeoutExpired:
            if not args.watch:
                print(
                    "Export download timed out; local and remote files are preserved",
                    file=sys.stderr,
                )
                return 1
            if last_error != "timeout":
                print(
                    "Export connection timed out; retrying", file=sys.stderr, flush=True
                )
            last_error = "timeout"
        time.sleep(args.interval if last_error is None else max(10, args.interval))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(0)
    except (OSError, ValueError, RuntimeError) as error:
        print("trajcli-sync: " + str(error), file=sys.stderr)
        sys.exit(1)
