#!/bin/bash
set -euo pipefail
eval_root=/mnt/lustre/users/cyril-schroeder/trajcli-eval-20261204
old_root=/mnt/gbi-shared/home/cyril-schroeder/software/ProteinView-trajectory-20261106
export TMPDIR=/mnt/lustre/users/cyril-schroeder/te4
export PIP_CACHE_DIR="$eval_root/pip-cache" UV_CACHE_DIR="$eval_root/uv-cache"
export CARGO_HOME="$eval_root/cargo" CARGO_TARGET_DIR="$eval_root/target" CARGO_BUILD_JOBS=8
eval_tmp="/tmp/trajcli-eval-build-$SLURM_JOB_ID"
mkdir -m 700 "$eval_tmp"
export ZIG_GLOBAL_CACHE_DIR="$eval_tmp/zig-global" ZIG_LOCAL_CACHE_DIR="$eval_tmp/zig-local"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=/mnt/gbi-shared/home/cyril-schroeder/software/zig-0.14.0/zig-cc
export CC="$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"
export PATH="$old_root/toolchain/rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/bin:$PATH"
python="$old_root/.venv/bin/python"
cd "$eval_root"
mkdir -p source cargo runtime deps results
/mnt/gbi-shared/home/cyril-schroeder/.local/bin/uv pip install --python "$python" --target "$eval_root/deps" pyte==0.8.2 zstandard==0.25.0 > dependencies.log 2>&1
export PYTHONPATH="$eval_root/deps"
"$python" - <<'PY'
from pathlib import Path
import hashlib,json,tarfile,urllib.request,zstandard
r=Path.cwd()
with tarfile.open(r/'source.tar.gz') as t:t.extractall(r/'source',filter='data')
for name,wanted in json.loads((r/'source-manifest.json').read_text()).items():assert hashlib.sha256((r/'source'/name).read_bytes()).hexdigest()==wanted,name
url='https://github.com/ollama/ollama/releases/download/v0.40.19/ollama-linux-amd64.tar.zst'
wanted='8eb99f9dd91c82f4c51a2c891415bfbdf07bd43f627d82514c47dfd613d2070f'
f=r/'ollama-linux-amd64.tar.zst'
if not f.exists():
 with urllib.request.urlopen(url,timeout=120) as incoming,f.open('wb') as out:
  while block:=incoming.read(8*1024*1024):out.write(block)
h=hashlib.sha256()
with f.open('rb') as data:
 while block:=data.read(8*1024*1024):h.update(block)
assert h.hexdigest()==wanted,'Ollama artifact hash mismatch'
with f.open('rb') as raw,zstandard.ZstdDecompressor().stream_reader(raw) as reader,tarfile.open(fileobj=reader,mode='r|') as archive:archive.extractall(r/'runtime',filter='data')
(r/'ollama-artifact.json').write_text(json.dumps(dict(url=url,sha256=wanted,version='0.40.19'),indent=2)+'\n')
print('VIEWER SOURCE AND OLLAMA ARTIFACT VERIFIED',flush=True)
PY
if [ ! -d "$CARGO_HOME/registry" ]; then cp -a "$old_root/toolchain/cargo/registry" "$CARGO_HOME/registry"; fi
cd "$eval_root/source"
cargo rustc --locked --release --bin trajcli -- -C link-arg=-target -C link-arg=x86_64-linux-gnu.2.35 > "$eval_root/build.log" 2>&1
cargo rustc --locked --release --lib -- -C link-arg=-target -C link-arg=x86_64-linux-gnu.2.35 > "$eval_root/build-native.log" 2>&1
cp "$CARGO_TARGET_DIR/release/trajcli" "$CARGO_TARGET_DIR/release/libtrajcli_native.so" "$eval_root/"
"$python" - <<'PY'
import hashlib,json,MDAnalysis,platform
from pathlib import Path
r=Path('/mnt/lustre/users/cyril-schroeder/trajcli-eval-20261204')
assert MDAnalysis.__version__=='2.11.0'
result=dict(status='passed',platform=platform.platform(),MDAnalysis=MDAnalysis.__version__,binary_sha256=hashlib.sha256((r/'trajcli').read_bytes()).hexdigest(),native_sha256=hashlib.sha256((r/'libtrajcli_native.so').read_bytes()).hexdigest())
(r/'setup-result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result),flush=True)
PY
