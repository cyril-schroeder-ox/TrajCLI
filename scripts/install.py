#!/usr/bin/env python3
"""Install TrajCLI for this user on Linux or macOS; no administrator access."""

import argparse
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from terminal_font import FONT_FILES, install_terminal_fonts


def copy_atomic(source, destination, executable=False):
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as handle:
        staging = Path(handle.name)
    try:
        shutil.copyfile(source, staging)
        staging.chmod(0o755 if executable else 0o644)
        staging.replace(destination)
    finally:
        staging.unlink(missing_ok=True)


def copy_python_command(source, destination, python):
    """Retain the interpreter even when python3 is absent from the user's PATH."""
    destination = Path(destination)
    program = destination.with_name(destination.name + ".py")
    copy_atomic(source, program)
    interpreter = shutil.which(str(python)) or str(Path(python).resolve())
    script = "#!/bin/sh\nexec " + shlex.quote(interpreter) + " " + shlex.quote(str(program)) + ' "$@"\n'
    with tempfile.NamedTemporaryFile(mode="w", dir=destination.parent, delete=False) as output:
        staging = Path(output.name)
        output.write(script)
    try:
        staging.chmod(0o755)
        staging.replace(destination)
    finally:
        staging.unlink(missing_ok=True)


def setup_mac_viewer(source, install, python, applications=None):
    """One launcher; font changes are confined to the viewer's Terminal tab."""
    install_terminal_fonts(source)
    (install / "use-terminal-font").touch()
    applications = Path(applications) if applications else Path.home() / "Applications"
    applications.mkdir(parents=True, exist_ok=True)
    launcher = applications / "TrajCLI.command"
    marker = "#!/bin/sh\n# TrajCLI Mac launcher\n"
    if launcher.exists() and not launcher.read_text().startswith(marker):
        raise RuntimeError(str(launcher) + " belongs to another file; it was not replaced")
    text = marker + "exec " + shlex.join([str(python), str(install / "bin/trajcli-md.py")]) + ' "$@"\n'
    with tempfile.NamedTemporaryFile(mode="w", dir=applications, delete=False) as handle:
        temporary = Path(handle.name)
        handle.write(text)
    temporary.chmod(0o755)
    temporary.replace(launcher)
    print("Mac launcher: " + str(launcher))
    return launcher


def validate_terminal_setup(environ=None):
    environ = os.environ if environ is None else environ
    if sys.platform not in ("darwin", "linux"):
        raise RuntimeError("Terminal setup supports macOS and Linux")
    if any(environ.get(name) for name in ("SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY")):
        raise RuntimeError(
            "Run terminal setup on the computer hosting the terminal window, outside SSH. "
            "Keep running trajcli itself on the HPC."
        )


def setup_terminal(
    source,
    home=None,
    environ=None,
    run=subprocess.run,
    which=shutil.which,
    terminal_app="auto",
):
    """Client setup only: no viewer build, trajectory dependencies or SSH wrapper."""
    validate_terminal_setup(environ)
    if terminal_app == "gnome-console" and sys.platform != "linux":
        raise RuntimeError("GNOME Console setup must run on the Linux desktop")
    source = Path(source)
    if sys.platform == "darwin":
        from font_companion import install as install_companion

        root, _ = install_companion(source, home=home, run=run)
        print(
            "Installed the Mac font companion; allow Terminal automation if requested."
        )
        print("Native font switching still needs verification in your Terminal.")
        print("Status: python3 " + str(root / "bin/trajcli-font-companion") + " --status")
    else:
        from terminal_font import user_font_directory

        directory = user_font_directory(home, environ)
        fonts = install_terminal_fonts(source, directory)
        font = fonts[0]
        cache = which("fc-cache")
        if cache:
            result = run([cache, "-f", str(directory)], capture_output=True, text=True)
            if result.returncode:
                raise RuntimeError(
                    f"Font installed at {font}, but fc-cache failed: {result.stderr.strip()}"
                )
        else:
            print(
                "fc-cache is unavailable; restart your terminal after selecting the font."
            )
        print("Installed fonts: " + ", ".join(str(p) for p in fonts))
        from gnome_console import install as install_console

        try:
            if not which("systemctl"):
                raise RuntimeError(
                    "GNOME Console automatic switching needs a systemd user session"
                )
            root, _ = install_console(source, home=home, environ=environ, run=run)
            print("Enabled GNOME Console automatic font switching (all Console tabs).")
            print(
                "Status: python3 " + str(root / "bin/trajcli-font-companion") + " --status"
            )
        except RuntimeError as error:
            if terminal_app == "gnome-console":
                raise
            print("GNOME Console automatic setup unavailable: " + str(error))
            print(
                "Select TrajCLI Geometry Fine Dots in your terminal's font settings instead."
            )
    print("Continue using trajcli normally inside your existing HPC SSH session.")


def setup_shell_path(directory, home=None, environ=None):
    """Configure future interactive/login shells without changing existing lines."""
    home = Path(home) if home is not None else Path.home()
    environ = os.environ if environ is None else environ
    directory = Path(directory).resolve()
    shell = Path(environ.get("SHELL", "/bin/sh")).name
    quoted = shlex.quote(str(directory))
    if shell == "zsh":
        # ZDOTDIR is allowed to be relative to the shell's home directory.
        zdot = Path(environ.get("ZDOTDIR") or home).expanduser()
        if not zdot.is_absolute():
            zdot = home / zdot
        files = [zdot / ".zshrc"]
    elif shell == "bash":
        login = next(
            (
                home / name
                for name in (".bash_profile", ".bash_login", ".profile")
                if (home / name).exists()
            ),
            home / ".profile",
        )
        files = [home / ".bashrc", login]
    elif shell in ("sh", "dash", "ksh"):
        files = [home / ".profile"]
    else:
        raise RuntimeError(
            "Automatic PATH setup supports bash, zsh and POSIX shells; use --no-path-update for other shells"
        )
    # Quote the pattern too: spaces, wildcard characters, $, and backticks in a
    # custom prefix must remain literal shell data.
    pattern = shlex.quote(":" + str(directory) + ":")
    snippet = (
        f'case ":$PATH:" in *{pattern}*) ;; *) export PATH={quoted}:"$PATH" ;; esac'
    )
    for path in files:
        text = path.read_text() if path.exists() else ""
        if snippet not in text:
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("a") as output:
                output.write(
                    ("\n" if text and not text.endswith("\n") else "")
                    + "\n# TrajCLI command\n"
                    + snippet
                    + "\n"
                )
    return files


def setup_sync(source, prefix=None, update_path=True, home=None, environ=None, python=None):
    """Install the optional download client without building a local viewer."""
    home = Path(home) if home else Path.home()
    prefix = Path(prefix) if prefix else home / ".local"
    root = prefix / "lib/trajcli-sync/bin"
    link = prefix / "bin/trajcli-sync"
    if (link.exists() or link.is_symlink()) and (
        not link.is_symlink() or link.resolve() != (root / "trajcli-sync").resolve()
    ):
        raise RuntimeError(str(link) + " belongs to another command")
    for name in ("trajcli-sync", "trajcli_sync.py", "trajcli_compat.py", "download_setup.py"):
        if name == "trajcli-sync" and python:
            copy_python_command(Path(source) / "scripts" / name, root / name, python)
        else:
            copy_atomic(Path(source) / "scripts" / name, root / name, name == "trajcli-sync")
    link.parent.mkdir(parents=True, exist_ok=True)
    if not link.is_symlink():
        link.symlink_to(root / "trajcli-sync")
    if update_path:
        setup_shell_path(prefix / "bin", home, environ)
    print(
        "Installed trajcli-sync; the local companion offers download setup on first use. Run trajcli-sync --configure to change it later."
    )
    return link


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--sync-only",
        action="store_true",
        help="install only the local export downloader; no viewer build",
    )
    parser.add_argument("--prefix", type=Path, default=Path.home() / ".local")
    parser.add_argument(
        "--terminal-app",
        choices=("auto", "gnome-console"),
        default="auto",
        help="require GNOME Console setup instead of falling back to manual font selection",
    )
    parser.add_argument(
        "--terminal-only",
        action="store_true",
        help="one-time local terminal setup; no Rust build, local viewer or MDAnalysis",
    )
    parser.add_argument(
        "--with-trajectories",
        action="store_true",
        help="install MDAnalysis into a dedicated virtual environment",
    )
    parser.add_argument(
        "--with-terminal-font",
        action="store_true",
        help="also set up the local terminal font and supported appearance companion",
    )
    parser.add_argument(
        "--with-video",
        action="store_true",
        help="install an optional FFmpeg binary for MP4 export",
    )
    short = parser.add_mutually_exclusive_group()
    short.add_argument(
        "--short-name", dest="short_name", action="store_true", help=argparse.SUPPRESS
    )
    short.add_argument(
        "--no-short-name",
        dest="short_name",
        action="store_false",
        help=argparse.SUPPRESS,
    )
    parser.set_defaults(short_name=True)
    parser.add_argument(
        "--no-path-update",
        action="store_true",
        help="leave shell startup files unchanged",
    )
    parser.add_argument("--python", default=sys.executable)
    parser.add_argument(
        "--binary",
        type=Path,
        help="install an existing compiled binary instead of building",
    )
    args = parser.parse_args(argv)
    source = Path(__file__).resolve().parents[1]
    if args.terminal_only or args.with_terminal_font or args.sync_only:
        try:
            validate_terminal_setup()
        except RuntimeError as error:
            parser.error(str(error))
    if args.sync_only:
        if (
            args.binary
            or args.with_trajectories
            or args.with_video
            or args.terminal_only
        ):
            parser.error("--sync-only cannot be combined with other installation modes")
        setup_sync(source, args.prefix, not args.no_path_update, python=args.python)
        return
    if args.terminal_only:
        if args.with_trajectories or args.with_video or args.binary:
            parser.error(
                "--terminal-only cannot be combined with viewer installation options"
            )
        if args.terminal_app == "auto":
            setup_terminal(source)
        else:
            setup_terminal(source, terminal_app=args.terminal_app)
        setup_sync(source, args.prefix, not args.no_path_update, python=args.python)
        return
    prefix = args.prefix.expanduser().resolve()
    install = prefix / "lib/trajcli"
    names = {}
    if args.short_name:
        names["trajcli"] = install / "bin/trajcli-md"
        existing = shutil.which("trajcli")
        if existing and Path(existing).resolve() != names["trajcli"].resolve():
            parser.error("trajcli already belongs to another command; choose another prefix")
    if sys.platform == "darwin":
        names["trajcli-terminal"] = install / "bin/trajcli-terminal"
    for name, target in names.items():
        link = prefix / "bin" / name
        if (link.exists() or link.is_symlink()) and (
            not link.is_symlink() or link.resolve() != target
        ):
            parser.error(
                f"{link} already belongs to another command; choose another prefix."
            )
    if args.binary:
        binary = args.binary.expanduser().resolve()
        if not binary.is_file():
            parser.error("--binary does not exist")
    else:
        subprocess.run(
            ["cargo", "build", "--release", "--locked"], cwd=source, check=True
        )
        metadata = json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--no-deps", "--format-version", "1"],
                cwd=source,
                text=True,
            )
        )
        binary = Path(metadata["target_directory"]) / "release/trajcli"
    copy_atomic(binary, install / "bin/trajcli", True)
    for name in ("libtrajcli_native.so", "libtrajcli_native.dylib"):
        native = binary.parent / name
        if native.is_file():
            copy_atomic(native, install / "bin" / name, True)
    copy_python_command(source / "scripts/trajcli-md", install / "bin/trajcli-md", args.python)
    copy_python_command(source / "scripts/trajcli-terminal", install / "bin/trajcli-terminal", args.python)
    for module in (
        "trajcli_inputs.py",
        "trajcli_compat.py",
        "mac_launcher.py",
        "terminal_font.py",
        "macos_terminal.py",
        "font_companion.py",
        "gnome_console.py",
        "trajcli_sync.py",
        "download_setup.py",
        "install.py",
        "trajcli-font-companion",
    ):
        copy_atomic(
            source / "scripts" / module,
            install / "bin" / module,
            module == "trajcli-font-companion",
        )
    for filename in FONT_FILES:
        copy_atomic(source / "assets/fonts" / filename, install / "assets/fonts" / filename)
    for module in (source / "scripts/remote").glob("*.py"):
        copy_atomic(module, install / "bin/remote" / module.name)
    if sys.platform != "darwin" and args.with_terminal_font:
        setup_terminal(source, terminal_app=args.terminal_app)
        # The companion handles both local and remote viewers. Retire the older
        # local-only wrapper hook after successful setup so there is one owner.
        (install / "use-terminal-font").unlink(missing_ok=True)
    if args.with_trajectories or args.with_video:
        subprocess.run([args.python, "-m", "venv", str(install / ".venv")], check=True)
        python = install / ".venv/bin/python"
        if args.with_trajectories:
            subprocess.run(
                [
                    str(python),
                    "-m",
                    "pip",
                    "install",
                    "-r",
                    str(source / "requirements.txt"),
                ],
                check=True,
            )
        if args.with_video:
            subprocess.run(
                [
                    str(python),
                    "-m",
                    "pip",
                    "install",
                    "-r",
                    str(source / "requirements-video.txt"),
                ],
                check=True,
            )
    private_python = install / ".venv/bin/python"
    launch_python = private_python if private_python.is_file() else args.python
    for command in ("trajcli-md", "trajcli-terminal"):
        copy_python_command(source / "scripts" / command, install / "bin" / command, launch_python)
    if sys.platform == "darwin":
        setup_mac_viewer(source, install, launch_python)
    (prefix / "bin").mkdir(parents=True, exist_ok=True)
    for name, target in names.items():
        link = prefix / "bin" / name
        if not link.is_symlink():
            link.symlink_to(target)
    setup_sync(source, prefix, False, python=launch_python)
    if not args.no_path_update:
        files = setup_shell_path(prefix / "bin")
        print("Command path configured in " + ", ".join(map(str, files)))
    command = "trajcli" if args.short_name else str(install / "bin/trajcli-md")
    print(
        f"Installed in {install}\nOpen a new terminal, then run: {command} structure.pdb"
    )
    print(
        "GIF recording is built in. MP4 uses FFmpeg on PATH or --with-video. Mac Terminal fonts switch per session; --terminal-only installs the separate SSH-tab companion."
    )


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"TrajCLI installation failed: {error}", file=sys.stderr)
        sys.exit(1)
