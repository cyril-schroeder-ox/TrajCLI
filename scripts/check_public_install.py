#!/usr/bin/env python3
"""Smoke-test the public bootstrap against the latest committed version."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
INSTALL = "https://raw.githubusercontent.com/cyril-schroeder-ox/TrajCLI/main/install.sh"


def fetch(url: str, destination: Path) -> None:
    if shutil.which("curl"):
        subprocess.run(
            [
                "curl",
                "--fail",
                "--location",
                "--silent",
                "--show-error",
                "--retry",
                "3",
                "--connect-timeout",
                "20",
                "--max-time",
                "300",
                url,
                "-o",
                str(destination),
            ],
            check=True,
        )
    elif shutil.which("wget"):
        subprocess.run(
            ["wget", "--https-only", "--timeout=300", "--tries=3", "-q", url, "-O", str(destination)],
            check=True,
        )
    else:
        raise SystemExit("Missing required downloader: curl or wget")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", help="expected release version; defaults to Cargo.toml")
    args = parser.parse_args()

    expected = args.version or tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    python = Path(sys.executable).resolve()
    if not python.is_file():
        raise SystemExit("Python executable disappeared")

    with tempfile.TemporaryDirectory(prefix="trajcli-public-install-") as folder:
        root = Path(folder)
        script = root / "install.sh"
        prefix = root / "prefix"
        fetch(INSTALL, script)
        match = re.search(r"^version=([0-9][0-9.]+[0-9])$", script.read_text(), re.M)
        if not match or match.group(1) != expected:
            raise SystemExit(f"Public install.sh has version {match.group(1) if match else 'unknown'}, expected {expected}")

        tools = root / "tools"
        tools.mkdir()
        for name in ("python3", "sh", "uname", "mktemp", "rm", "mkdir", "dirname", "tar"):
            target = python if name == "python3" else shutil.which(name)
            if not target:
                raise SystemExit(f"Missing required tool: {name}")
            (tools / name).symlink_to(target)
        path = str(tools) + os.pathsep + os.environ.get("PATH", "")
        command = ["/bin/sh", str(script), "--prefix", str(prefix), "--minimal", "--no-path-update", "--no-short-name"]
        subprocess.run(command, env={**os.environ, "HOME": str(root / "home"), "PATH": path}, check=True)

        binary = prefix / "lib/trajcli/bin/trajcli-md"
        result = subprocess.run([str(binary), "--version"], text=True, capture_output=True, check=True)
        if result.stdout.strip() != f"trajcli {expected}":
            raise SystemExit(f"Installed {result.stdout.strip()!r}, expected trajcli {expected}")
        print(f"Public install smoke passed for TrajCLI {expected}")


if __name__ == "__main__":
    main()
