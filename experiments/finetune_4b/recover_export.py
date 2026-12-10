"""Recover a dev-selected adapter after a failed export, without retraining."""
import argparse
import json
import os
from pathlib import Path
import shutil
import time

from export import digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    assert os.environ.get('SLURM_JOB_ID'), 'Recovery belongs in a CPU allocation'
    source, output = args.source.resolve(), args.output.resolve()
    assert source != output and not (output/'merged').exists()
    assert shutil.disk_usage(output.parent).free > 25*2**30
    output.mkdir(exist_ok=True)
    os.environ['HF_HUB_OFFLINE'] = '1'
    os.environ['OMP_NUM_THREADS'] = '4'
    import torch
    from peft import PeftModel
    from safetensors.torch import load_file
    from transformers import AutoModelForCausalLM, AutoTokenizer
    torch.set_num_threads(4)
    started = time.monotonic()
    states = [json.loads(p.read_text()) for p in (source/'checkpoints').glob('checkpoint-*/trainer_state.json')]
    state = max(states, key=lambda s:s['global_step'])
    checkpoint = Path(state['best_model_checkpoint']).resolve()
    assert checkpoint.parent == source/'checkpoints'
    weights = checkpoint/'adapter_model.safetensors'
    tensors = load_file(str(weights), device='cpu')
    assert tensors and all(torch.isfinite(t).all() and torch.count_nonzero(t)>0 for t in tensors.values())
    print(json.dumps(dict(event='checkpoint_verified', checkpoint=str(checkpoint),
                          best_dev_loss=state['best_metric'], sha256=digest(weights))), flush=True)
    del tensors
    adapter = output/'adapter'
    adapter.mkdir()
    for name in ('adapter_model.safetensors', 'adapter_config.json', 'README.md'):
        shutil.copy2(checkpoint/name, adapter/name)
    assert digest(adapter/weights.name) == digest(weights)
    config = json.loads((adapter/'adapter_config.json').read_text())
    config.update(base_model_name_or_path='Qwen/Qwen3-4B', revision='1cfa9a7208912126459214e8b04321603b3df60c')
    (adapter/'adapter_config.json').write_text(json.dumps(config, indent=2)+'\n')
    base = source/'base'
    model = AutoModelForCausalLM.from_pretrained(base, dtype=torch.bfloat16, device_map='cpu',
                                                trust_remote_code=False, attn_implementation='sdpa')
    model = PeftModel.from_pretrained(model, str(checkpoint), is_trainable=False)
    merged = model.merge_and_unload(safe_merge=True)
    merged.save_pretrained(output/'merged', safe_serialization=True, max_shard_size='4GB')
    AutoTokenizer.from_pretrained(base, trust_remote_code=False).save_pretrained(output/'merged')
    for destination in (adapter, output/'merged'):
        shutil.copy2(base/'LICENSE', destination/'LICENSE')
        (destination/'NOTICE').write_text('Derived from Qwen/Qwen3-4B, Apache-2.0.\n'
            'Modified by supervised LoRA fine-tuning on original synthetic TrajCLI examples.\n'
            'Base revision: 1cfa9a7208912126459214e8b04321603b3df60c.\n')
    metadata = json.loads((source/'training-start.json').read_text())
    metadata.update(status='training_complete_export_recovered', best_checkpoint=str(checkpoint),
                    best_dev_loss=state['best_metric'], global_step=state['global_step'],
                    trainer_state=state, adapter_sha256={weights.name:digest(weights)},
                    recovery_job=os.environ['SLURM_JOB_ID'], recovery_seconds=time.monotonic()-started,
                    recovery_reason='Original post-training export failed with EDQUOT in FSS home; no retraining.',
                    peak_allocated_GiB=None, peak_reserved_GiB=None)
    (output/'training-result.json').write_text(json.dumps(metadata, indent=2)+'\n')
    print(json.dumps(dict(event='RECOVERY_COMPLETE', seconds=metadata['recovery_seconds'])), flush=True)


if __name__ == '__main__':
    main()
