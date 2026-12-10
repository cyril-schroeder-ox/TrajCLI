"""Convert the completed merged checkpoint to Q4_K_M in a CPU allocation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time


def digest(path):
    value=hashlib.sha256()
    with path.open('rb') as handle:
        for block in iter(lambda:handle.read(4*1024*1024),b''):value.update(block)
    return value.hexdigest()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--root',type=Path,required=True)
    p.add_argument('--quantizer',type=Path)
    p.add_argument('--reuse-bf16',action='store_true')
    args=p.parse_args()
    root=args.root.resolve();assert (root/'training-result.json').is_file()
    assert os.environ.get('SLURM_JOB_ID'),'Export belongs in a CPU allocation'
    os.environ['HF_HUB_OFFLINE']='1';os.environ['OMP_NUM_THREADS']='4'
    started=time.monotonic();source=root/'llama.cpp'
    completed=root/'tuned-bf16.gguf'
    if args.reuse_bf16:
        assert completed.is_file() and completed.stat().st_size>7*2**30
        assert completed.open('rb').read(4)==b'GGUF'
    else:
        bf16=root/'tuned-bf16.inprogress.gguf'
        subprocess.run([sys.executable,str(source/'convert_hf_to_gguf.py'),str(root/'merged'),
                        '--outfile',str(bf16),'--outtype','bf16'],check=True)
        bf16.replace(completed)
    quantizer=(args.quantizer or source/'build-zig/bin/llama-quantize').resolve()
    quantized=root/'trajcli-qwen3-4b-q4_k_m.inprogress.gguf'
    subprocess.run([str(quantizer),str(completed),str(quantized),'Q4_K_M','4'],check=True)
    output=root/'trajcli-qwen3-4b-q4_k_m.gguf';quantized.replace(output)
    result=dict(status='passed',job=os.environ['SLURM_JOB_ID'],file=str(output),bytes=output.stat().st_size,
                sha256=digest(output),quantization='Q4_K_M',intermediate='BF16',
                llama_cpp_revision=subprocess.check_output(['git','-C',str(source),'rev-parse','HEAD'],text=True).strip(),
                quantizer=str(quantizer),quantizer_sha256=digest(quantizer),
                bf16_sha256=digest(completed),elapsed_seconds=time.monotonic()-started)
    (root/'export-result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result),flush=True)


if __name__=='__main__':main()
