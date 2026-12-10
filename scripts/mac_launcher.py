"""Choose local/SSH inputs without interpreting remote paths on the Mac."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request


def settings_path():
    root = Path(os.environ.get("XDG_CONFIG_HOME", ""))
    if not root.is_absolute():
        root = Path.home() / ".config"
    return root / "trajcli/launcher.json"


def load_settings():
    path = settings_path()
    if not path.exists():
        return {}
    if path.stat().st_size > 16384:
        raise ValueError("Launcher settings exceed 16 KiB")
    value = json.loads(path.read_text())
    if not isinstance(value, dict) or not all(isinstance(k, str) and isinstance(v, str) for k, v in value.items()):
        raise ValueError("Launcher settings must contain text values")
    return value


def save_settings(value):
    path = settings_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(prefix=".launcher-", dir=path.parent)
    try:
        with os.fdopen(fd, "w") as output:
            json.dump(value, output, indent=2)
            output.write("\n")
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def read_line(message, stream, output, default=""):
    if stream is sys.stdin and stream.isatty() and sys.stdout.isatty():
        try:
            import readline
        except ImportError:
            pass
        else:
            if default:
                readline.add_history(default)
            return input(message)
    print(message, end="", file=output, flush=True)
    line = stream.readline()
    if not line:
        raise EOFError
    return line.rstrip("\r\n")


def answer(question, default, stream, output):
    message = question + (f" [{default}]" if default else "") + ": "
    try:
        line = read_line(message, stream, output, default)
    except EOFError:
        raise KeyboardInterrupt from None
    return line.strip() or default


def route(argv, install_dir, platform=None, stream=None, output=None):
    """Return a local argument list or a remote launch command; never contact SSH."""
    platform = platform or sys.platform
    stream = stream or sys.stdin
    output = output or sys.stdout
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--remote", "--remote-host", dest="host")
    parser.add_argument("--ssh-config")
    options, rest = parser.parse_known_args(argv)
    config = load_settings() if options.host or (not argv and platform == "darwin") else {}
    host = options.host
    chosen_remote = False
    if not argv and platform == "darwin" and stream.isatty():
        while True:
            print("TrajCLI\n  1  Files on this Mac\n  2  Files over SSH\n  q  Quit", file=output)
            choice = answer("Open", "1", stream, output).lower()
            if choice in ("1", "local"):
                return {"mode": "local", "args": ["--local"]}
            if choice in ("q", "quit"):
                return {"mode": "cancel"}
            if choice in ("2", "ssh", "remote"):
                host = answer("SSH host", config.get("remote_host", ""), stream, output)
                chosen_remote = True
                break
            print("Choose 1, 2 or q.", file=output)
    if not host:
        if options.ssh_config:
            raise ValueError("--ssh-config requires --remote HOST")
        return {"mode": "local", "args": rest}
    if not re.fullmatch(r"[A-Za-z0-9_@.:%\[\]-]+", host) or host.startswith("-"):
        raise ValueError("Use an SSH hostname or configured alias, without shell options")
    if "--local" in rest:
        raise ValueError("Choose either --local or --remote HOST")
    if not rest and stream.isatty():
        chosen_remote = True
    if chosen_remote:
        source = answer("Remote structure, trajectory or simulation directory", config.get("remote_path", ""), stream, output)
        if not source or source.startswith("-"):
            raise ValueError("Supply a remote file or simulation directory")
        trajectory = answer("Remote trajectory (optional; Enter to infer or use a static structure)", "", stream, output)
        rest = [source, *(["--trajectory", trajectory] if trajectory else [])]
        config.update(remote_host=host, remote_path=source)
        save_settings(config)
    if not rest:
        raise ValueError("Supply a remote file or simulation directory after --remote HOST")
    ssh_config = options.ssh_config or config.get("ssh_config")
    remote = Path(install_dir) / "bin/remote/launcher.py"
    return {
        "mode": "remote", "host": host,
        "command": [sys.executable, str(remote), "--binary", str(Path(install_dir) / "bin/trajcli"),
                    "--remote-host", host, *(["--ssh-config", str(Path(ssh_config).expanduser())] if ssh_config else []),
                    *[arg for arg in rest if arg != "--plan"]],
    }


def start_ollama(config=None):
    """Reuse an installed local service; never download software or model weights."""
    try:
        config = load_settings() if config is None else config
    except (OSError, ValueError):
        return False
    model = config.get("ollama_model")
    if model:
        if len(model) > 128 or not re.fullmatch(r"[\w./:@-]+", model) or "cloud" in model.casefold():
            return False
        os.environ.setdefault("TRAJCLI_OLLAMA_MODEL", model)
    endpoint = os.environ.get("TRAJCLI_OLLAMA_URL", "http://127.0.0.1:11434")
    if endpoint.rstrip("/") not in ("http://127.0.0.1:11434", "http://localhost:11434"):
        return False
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def ready():
        try:
            with opener.open(endpoint.rstrip("/") + "/api/version", timeout=.3) as response:
                return isinstance(json.loads(response.read(4096)).get("version"), str)
        except (OSError, ValueError):
            return False
    if ready():
        return True
    binary = config.get("ollama_binary") or shutil.which("ollama")
    app_binary = Path("/Applications/Ollama.app/Contents/Resources/ollama")
    if not binary and app_binary.is_file():
        binary = str(app_binary)
    if not binary or not Path(binary).is_file():
        return False
    root = Path(os.environ.get("XDG_STATE_HOME", ""))
    if not root.is_absolute():
        root = Path.home() / ".local/state"
    root = root / "trajcli"
    root.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, OLLAMA_NO_CLOUD="1", OLLAMA_HOST="127.0.0.1:11434")
    if config.get("ollama_models"):
        env["OLLAMA_MODELS"] = config["ollama_models"]
    try:
        fd = os.open(root / "ollama.log", os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        with os.fdopen(fd, "ab") as log:
            child = subprocess.Popen([binary, "serve"], env=env, stdin=subprocess.DEVNULL,
                                     stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        deadline = time.monotonic() + 5
        while child.poll() is None and time.monotonic() < deadline:
            if ready():
                return True
            time.sleep(.2)
    except OSError:
        return False
    return False
