#!/bin/bash
set -euo pipefail
eval_root=/mnt/lustre/users/cyril-schroeder/trajcli-eval-20261204
export TMPDIR=/mnt/lustre/users/cyril-schroeder/te4
export PYTHONPATH="$eval_root/deps"
export TRAJCLI_NATIVE_PBC="$eval_root/libtrajcli_native.so"
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1 RAYON_NUM_THREADS=1
export XDG_CACHE_HOME="$eval_root/cache/$SLURM_JOB_ID" HF_HOME="$eval_root/hf-cache"
cd "$eval_root"
exec /mnt/gbi-shared/home/cyril-schroeder/software/ProteinView-trajectory-20261106/.venv/bin/python -u "$eval_root/run_gpu.py" "$@"
