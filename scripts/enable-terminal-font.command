#!/bin/sh
# Double-click once on the Mac; everyday pv commands still run inside SSH.
set -eu
pv_helper_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec python3 "$pv_helper_dir/pv-font-companion" --install
