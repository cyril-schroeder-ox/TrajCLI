#!/usr/bin/env python3
"""Exercise legacy preferences and state paths with the renamed release in a PTY."""
import argparse
import gzip
import importlib.util
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location("rename_gallery", ROOT / "scripts/build_showcase.py")
    gallery = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gallery)
    original = gallery.subprocess.Popen
    preferences = {
        "keyboard.json": '{"layout":"swiss"}',
        "backup.json": '{"enabled":true,"minutes":5}',
        "tutorial.json": '{"dont_show_again":true}',
        "search.json": '{"wildcards":false}',
    }

    def launch(argv, **kwargs):
        env = kwargs["env"]
        config = Path(env["XDG_CONFIG_HOME"]) / "proteinview"
        config.mkdir(parents=True)
        for name, content in preferences.items():
            (config / name).write_text(content)
        (Path(env["XDG_STATE_HOME"]) / "proteinview").mkdir(parents=True)
        (Path(kwargs["cwd"]) / "proteinview-views").mkdir()
        env.pop("TRAJCLI_NO_TUTORIAL", None)
        env.pop("PROTEINVIEW_NO_TUTORIAL", None)
        argv = list(argv)
        argv.remove("--no-tutorial")
        index = argv.index("--keyboard-layout")
        del argv[index:index + 2]
        return original(argv, **kwargs)

    gallery.subprocess.Popen = launch
    session = None
    try:
        session = gallery.TerminalCapture(args.binary.resolve(), "1UBQ.pdb", "braille", python=sys.executable, columns=207, rows=60)
        session.wait("TrajCLI")
        assert "Welcome to" not in "\n".join(session.screen.display)
        session.send("D")
        session.wait("Keyboard layout: Swiss German")
        session.wait("Search wildcards: literal")
        session.send("\x1b[F")
        session.wait("Automatic backup: [x]")
        session.wait("Backup interval: 5 min")
        session.send("\x1b")
        session.wait("Ctrl+O:open")
        session.send("S\x0erename-compatible\r")
        session.wait("Saved proteinview-views/rename-compatible.pvstate.json.gz")
        session.send("\x1b")
        folder = Path(session.temporary.name)
        state = folder / "proteinview-views/rename-compatible.pvstate.json.gz"
        data = json.loads(gzip.decompress(state.read_bytes()))
        assert data["source"]["topology"]
        for name, content in preferences.items():
            assert (folder / "config/proteinview" / name).read_text() == content
        assert not (folder / "config/trajcli").exists()
        assert not (folder / "trajcli-views").exists()
        session.send("S\x1b[H\x0f" + str(state) + "\r")
        session.wait("View restored")
        print(json.dumps({"status": "passed", "checks": ["TrajCLI UI and legacy tutorial opt-out", "legacy Swiss bindings, five-minute autosave and literal-search preferences", "legacy saved-view directory and compressed state round trip", "existing preference bytes unchanged; no duplicate configuration/view directory"]}))
    finally:
        gallery.subprocess.Popen = original
        if session:
            session.close()


if __name__ == "__main__":
    main()
