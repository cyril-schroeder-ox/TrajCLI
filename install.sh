#!/bin/sh
# Account-local bootstrap: no Git, Python, Rust or administrator access needed.
set -eu
version=0.9.12
repository=https://github.com/cyril-schroeder-ox/TrajCLI
prefix=${HOME}/.local
source_build=0
minimal=0
terminal_only=0
update_path=1
short_name=1
font=0
usage() {
    cat <<'EOF'
Install TrajCLI for this account on macOS or Linux.
  sh install.sh [--prefix PATH] [--minimal] [--source]
  sh install.sh --terminal-only [--prefix PATH]

Default: prebuilt viewer, private Python 3.12, trajectories and MP4 support.
--minimal omits trajectory/video packages. --source builds with Rust (installed
if missing); a C linker is required for this optional source-build route.
--with-terminal-font also configures supported local terminals.
--no-path-update leaves shell profiles unchanged. The command is trajcli.
No sudo, Homebrew or changes to the system Python are used.
EOF
}
while [ "$#" -gt 0 ]; do
    case "$1" in
        --prefix) [ "$#" -ge 2 ] || { echo '--prefix needs a path' >&2; exit 2; }; prefix=$2; shift 2 ;;
        --minimal) minimal=1; shift ;;
        --source) source_build=1; shift ;;
        --terminal-only) terminal_only=1; shift ;;
        --with-terminal-font) font=1; shift ;;
        --no-path-update) update_path=0; shift ;;
        --no-short-name) short_name=0; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "Unknown installer option: $1" >&2; usage >&2; exit 2 ;;
    esac
done
case "$prefix" in /*) ;; *) prefix=$PWD/$prefix ;; esac
case "$(uname -s)" in Darwin) platform=apple-darwin ;; Linux) platform=unknown-linux-gnu ;; *) echo 'Supported systems: macOS and Linux.' >&2; exit 1 ;; esac
case "$(uname -m)" in arm64|aarch64) architecture=aarch64 ;; x86_64|amd64) architecture=x86_64 ;; *) echo 'Unsupported CPU architecture.' >&2; exit 1 ;; esac
if ! command -v curl >/dev/null 2>&1 && ! command -v wget >/dev/null 2>&1; then
    echo 'A downloader is needed: install curl or wget, then rerun.' >&2; exit 1
fi
scratch=$(mktemp -d "${TMPDIR:-/tmp}/trajcli-install.XXXXXXXX")
trap 'status=$?; trap - EXIT; rm -rf "$scratch"; exit "$status"' EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM
fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl --fail --location --silent --show-error --proto '=https' --tlsv1.2 --retry 3 --connect-timeout 20 --max-time 300 "$1" -o "$2"
    else
        wget --https-only --timeout=300 --tries=3 -q "$1" -O "$2"
    fi
}
printf 'Installing TrajCLI %s in %s\n' "$version" "$prefix"
runtime=$prefix/lib/trajcli-runtime
if [ ! -d "$runtime" ] && [ -d "$prefix/lib/proteinview-runtime" ]; then
    runtime=$prefix/lib/proteinview-runtime
fi
mkdir -p "$runtime"
python_command=
if command -v python3 >/dev/null 2>&1 && python3 -c 'import ssl,venv,ensurepip,sys; assert sys.version_info[:2]==(3,12)' 2>/dev/null; then
    python_command=$(python3 -c 'import sys; print(sys.executable)')
else
    uv=$runtime/uv/uv
    if [ ! -x "$uv" ]; then
        echo 'Setting up a private Python installer (uv from Astral)...'
        fetch https://astral.sh/uv/install.sh "$scratch/uv-install.sh"
        UV_INSTALL_DIR="$runtime/uv" UV_NO_MODIFY_PATH=1 sh "$scratch/uv-install.sh"
    fi
    export UV_PYTHON_INSTALL_DIR="$runtime/python"
    export UV_PYTHON_BIN_DIR="$runtime/python-bin"
    "$uv" python install 3.12
    python_command=$("$uv" python find --managed-python 3.12)
fi
# A checkout is reusable; downloaded copies use the immutable release tag.
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$script_dir/Cargo.toml" ] && [ -f "$script_dir/scripts/install.py" ]; then
    checkout=$script_dir
else
    fetch "$repository/archive/refs/tags/v$version.tar.gz" "$scratch/source.tar.gz"
    tar -xzf "$scratch/source.tar.gz" -C "$scratch"
    checkout=$scratch/TrajCLI-$version
fi
set -- --prefix "$prefix" --python "$python_command"
[ "$update_path" -eq 1 ] || set -- "$@" --no-path-update
[ "$short_name" -eq 1 ] || set -- "$@" --no-short-name
if [ "$terminal_only" -eq 1 ]; then
    set -- "$@" --terminal-only
else
    if [ "$source_build" -eq 1 ]; then
        if ! command -v cc >/dev/null 2>&1; then
            echo 'Source builds need a C linker. Use the default prebuilt installation on supported platforms, or provide cc.' >&2; exit 1
        fi
        if ! command -v cargo >/dev/null 2>&1 || ! cargo --version | "$python_command" -c 'import sys; v=sys.stdin.read().split()[1].split("."); assert tuple(map(int,v[:2])) >= (1,88)' 2>/dev/null; then
            echo 'Installing a private Rust toolchain (rustup)...'
            fetch https://sh.rustup.rs "$scratch/rustup.sh"
            export CARGO_HOME="$runtime/rust/cargo"
            export RUSTUP_HOME="$runtime/rust/rustup"
            sh "$scratch/rustup.sh" -y --no-modify-path --profile minimal --default-toolchain stable
            PATH=$CARGO_HOME/bin:$PATH; export PATH
        fi
    else
        target=$architecture-$platform
        asset=trajcli-$target
        echo "Installing prebuilt executable for $target..."
        if [ -f "$checkout/bin/$asset" ] && [ -f "$checkout/bin/SHA256SUMS" ]; then
            cp "$checkout/bin/$asset" "$scratch/$asset"
            cp "$checkout/bin/SHA256SUMS" "$scratch/SHA256SUMS"
        else
            if ! fetch "$repository/releases/download/v$version/$asset" "$scratch/$asset"; then
                echo "Release download unavailable for $target. Download its platform installer bundle from the releases page, or use --source with a C linker." >&2; exit 1
            fi
            fetch "$repository/releases/download/v$version/SHA256SUMS" "$scratch/SHA256SUMS"
        fi
        "$python_command" - "$scratch" "$asset" <<'PY'
import hashlib, pathlib, sys
root, name = pathlib.Path(sys.argv[1]), sys.argv[2]
entries = dict(line.split(maxsplit=1)[::-1] for line in (root/'SHA256SUMS').read_text().splitlines() if line.strip())
expected = entries.get(name)
actual = hashlib.sha256((root/name).read_bytes()).hexdigest()
if expected is None or actual != expected:
    raise SystemExit('Executable checksum verification failed; nothing installed.')
(root/name).chmod(0o755)
PY
        case "$platform" in apple-darwin) native=libtrajcli_native.dylib ;; *) native=libtrajcli_native.so ;; esac
        native_asset=$native
        if [ -f "$checkout/bin/$native" ]; then
            cp "$checkout/bin/$native" "$scratch/$native"
        elif [ ! -f "$checkout/bin/$asset" ]; then
            native_asset=${native%.*}-$target.${native##*.}
            fetch "$repository/releases/download/v$version/$native_asset" "$scratch/$native"
        fi
        "$python_command" - "$scratch" "$native" "$native_asset" <<'PY'
import hashlib, pathlib, sys
root, name, asset = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
entries = dict(line.split(maxsplit=1)[::-1] for line in (root/'SHA256SUMS').read_text().splitlines() if line.strip())
if not (root/name).is_file() or entries.get(asset) != hashlib.sha256((root/name).read_bytes()).hexdigest():
    raise SystemExit('Native library checksum verification failed; nothing installed.')
PY
        set -- "$@" --binary "$scratch/$asset"
    fi
    [ "$minimal" -eq 1 ] || set -- "$@" --with-trajectories --with-video
    [ "$font" -eq 0 ] || set -- "$@" --with-terminal-font
fi
"$python_command" "$checkout/scripts/install.py" "$@"
