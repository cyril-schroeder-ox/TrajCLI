"""Control a running TrajCLI viewer through its private Unix socket."""
from __future__ import annotations

import json
import os
import shlex
import socket
from typing import Any, Iterable

__all__ = ["Viewer", "CommandError"]


class CommandError(RuntimeError):
    """A viewer command failed; earlier commands in its batch remain applied."""


def _quote(value: Any) -> str:
    return shlex.quote(str(value))


class Viewer:
    """Connect to `trajcli --control-socket PATH`. Requires no external packages.

    Each call waits for completion, including atom loading and exports. A timeout
    disconnects the client; it does not cancel commands already submitted.
    """

    def __init__(self, path: str | os.PathLike | None = None, *, timeout: float = 120):
        path = path if path is not None else os.environ.get("TRAJCLI_CONTROL_SOCKET")
        if not path:
            raise ValueError("Supply a socket path or set TRAJCLI_CONTROL_SOCKET")
        if timeout <= 0:
            raise ValueError("timeout must be positive")
        self.path = os.fspath(path)
        self.timeout = timeout

    def _request(self, payload: dict) -> Any:
        data = json.dumps(payload, ensure_ascii=False).encode("utf-8") + b"\n"
        if len(data) > 1_048_576:
            raise ValueError("Request exceeds 1 MiB")
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
            connection.settimeout(self.timeout)
            connection.connect(self.path)
            connection.sendall(data)
            with connection.makefile("rb") as response:
                line = response.readline(4_194_305)
        if not line.endswith(b"\n") or len(line) > 4_194_304:
            raise CommandError("Viewer closed or returned an oversized response")
        result = json.loads(line)
        if result.get("ok") is not True:
            raise CommandError(result.get("error", "Viewer command failed"))
        return result.get("result")

    def command(self, text: str) -> Any:
        """Execute one command, returning its result or raising CommandError."""
        if not isinstance(text, str):
            raise TypeError("command must be a string")
        return self._request({"command": text})

    def run(self, commands: Iterable[str]) -> Any:
        """Execute a batch in order; stop at its first error. Return last result."""
        if isinstance(commands, str):
            raise TypeError("Use command(text) for a single string")
        lines = list(commands)
        if len(lines) > 4096 or not all(isinstance(line, str) for line in lines):
            raise ValueError("Supply at most 4096 command strings")
        return self._request({"commands": lines})

    def source(self, path: str | os.PathLike) -> Any:
        """Run a command file on the viewer's host."""
        return self.command(f"source {_quote(path)}")

    def state(self) -> dict:
        return self.command("state")

    def ask(self, request: str) -> dict:
        """Interpret a request with local Ollama; return commands/model/timing.

        Confirmation is on by default: result['preview'] is True and the scene is
        unchanged until command('ask apply') or Enter in the viewer. Use
        command('ask confirm off') for direct execution. Clarification or invalid
        output raises CommandError. Runtime failures can retain changes; use undo.
        """
        if not isinstance(request, str) or not request.strip() or "\n" in request or "\r" in request:
            raise ValueError("Supply a nonempty, single-line language request")
        return self.command("ask " + request)

    def get(self, setting: str | None = None) -> Any:
        return self.command("get" if setting is None else f"get {_quote(setting)}")

    def set(self, setting: str, value: Any) -> Any:
        text = json.dumps(value) if isinstance(value, (bool, list, dict)) else str(value)
        return self.command(f"set {_quote(setting)} {_quote(text)}")

    def undo(self) -> Any:
        return self.command("undo")

    def redo(self) -> Any:
        return self.command("redo")

    def history(self) -> dict:
        return self.command("history")

    def property(self, kind: str, *arguments: Any) -> Any:
        return self.command(" ".join(["property", _quote(kind), *(_quote(v) for v in arguments)]))

    def configure(self, **options: Any) -> Any:
        return self.command(f"configure {_quote(json.dumps(options))}")

    def select(self, expression: str, *, mode: str = "replace", name: str | None = None,
               live: bool = False) -> Any:
        if name is not None:
            if mode != "add":
                raise ValueError("Named groups use mode='add'")
            return self.command(f"{'group-live' if live else 'group'} {_quote(name)} {_quote(expression)}")
        if live:
            raise ValueError("Live selections require a group name and mode='add'")
        verb = {"replace": "select", "add": "add", "remove": "remove"}.get(mode)
        if verb is None:
            raise ValueError("mode must be replace, add or remove")
        return self.command(f"{verb} {_quote(expression)}")

    def show(self, group_or_selection: str = "all") -> Any:
        """Show matching loaded atoms without changing group definitions."""
        return self.command(f"show {_quote(group_or_selection)}")

    def hide(self, group_or_selection: str = "all") -> Any:
        """Hide matching atoms from base geometry and representation layers."""
        return self.command(f"hide {_quote(group_or_selection)}")

    def style(self, style: str) -> Any:
        return self.command(f"style {_quote(style)}")

    def color(self, scheme: str) -> Any:
        return self.command(f"color {_quote(scheme)}")

    def material(self, preset: str) -> Any:
        return self.command(f"material {_quote(preset)}")

    def layer(self, name: str, expression: str, *, style: str = "sticks") -> Any:
        """Create a representation layer over currently loaded atoms."""
        return self.command(f"layer add {_quote(name)} {_quote(style)} {_quote(expression)}")

    def layer_color(self, name: str, color: str) -> Any:
        return self.command(f"layer color {_quote(name)} {_quote(color)}")

    def rotate(self, axis: str, degrees: float) -> Any:
        return self.command(f"rotate {_quote(axis)} {_quote(degrees)}")

    def zoom(self, factor: float) -> Any:
        return self.command(f"zoom {_quote(factor)}")

    def fit(self) -> Any:
        return self.command("fit")

    def frame(self, index: int) -> Any:
        return self.command(f"frame {_quote(index)}")

    def play(self) -> Any:
        return self.command("play")

    def pause(self) -> Any:
        return self.command("pause")

    def save(self, path: str | os.PathLike) -> Any:
        return self.command(f"save {_quote(path)}")

    def load(self, path: str | os.PathLike) -> Any:
        return self.command(f"load {_quote(path)}")

    def export(self, path: str | os.PathLike, *, width: int = 1280, height: int = 960) -> Any:
        return self.command(f"export {_quote(path)} {_quote(width)} {_quote(height)}")
