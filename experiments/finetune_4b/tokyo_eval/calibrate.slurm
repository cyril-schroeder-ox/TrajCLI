#!/bin/bash
set -euo pipefail
eval_root=/mnt/lustre/users/cyril-schroeder/trajcli-eval-20261204
export TMPDIR=/mnt/lustre/users/cyril-schroeder/te4 PYTHONPATH="$eval_root/deps"
export TRAJCLI_NATIVE_PBC="$eval_root/libtrajcli_native.so"
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1 RAYON_NUM_THREADS=1
python=/mnt/gbi-shared/home/cyril-schroeder/software/ProteinView-trajectory-20261106/.venv/bin/python
cd "$eval_root"
"$python" - <<'PY'
from pathlib import Path
import hashlib,json,tarfile
r=Path.cwd();assert json.loads((r/'setup-result.json').read_text())['status']=='passed'
(r/'data').mkdir(exist_ok=True)
with tarfile.open(r/'evaluation-data.tar.gz') as t:t.extractall(r/'data',filter='data')
for name,wanted in json.loads((r/'data-hashes.json').read_text()).items():assert hashlib.sha256((r/'data'/name).read_bytes()).hexdigest()==wanted,name
PY
"$python" evaluate_shard.py --binary "$eval_root/trajcli" --data "$eval_root/data/new/test.jsonl" --oracle --calibrate --output "$eval_root/oracle.json" > oracle.log 2>&1 &
correct_pid=$!
"$python" evaluate_shard.py --binary "$eval_root/trajcli" --data "$eval_root/data/new/test.jsonl" --wrong --calibrate --output "$eval_root/wrong.json" > wrong.log 2>&1 &
wrong_pid=$!
wait "$correct_pid"
wait "$wrong_pid"
"$python" - <<'PY'
from pathlib import Path
import json
r=Path.cwd();good=json.loads((r/'oracle.json').read_text());bad=json.loads((r/'wrong.json').read_text())
assert good['summary']=={'passed':36,'total':36},good['summary']
assert bad['summary']=={'passed':0,'total':36},bad['summary']
result=dict(status='passed',correct=good['summary'],wrong=bad['summary'],binary_sha256=good['binary_sha256'],scope='Linux source-matched viewer, full scene metadata and undo controls')
(r/'calibration-result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
PY
