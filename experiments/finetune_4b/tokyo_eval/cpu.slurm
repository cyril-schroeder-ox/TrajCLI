#!/bin/bash
set -euo pipefail
eval_root=/mnt/lustre/users/cyril-schroeder/trajcli-eval-20261204
export TMPDIR=/mnt/lustre/users/cyril-schroeder/te4 PYTHONPATH="$eval_root/deps"
cd "$eval_root"
exec /mnt/gbi-shared/home/cyril-schroeder/software/ProteinView-trajectory-20261106/.venv/bin/python -u "$eval_root/$1.py"
