# Qwen3-4B supervised fine-tuning trial

This experiment compares a task-specific LoRA adapter with the existing local
Qwen3-4B model. It does not change TrajCLI's default model or install training
dependencies into the viewer environment. Data and weights belong outside the
repository.

The [3 December 2026 pilot](results/2026-12-03.md) scored 31/60 complete
requests for the tuned model and 21/60 for the original. Thirteen cases improved
and three regressed; the family-resampled interval spans zero. The default
model remains unchanged. Weights are not included in this repository.

The expanded [compound-request protocol](COMPOUND_PROTOCOL.md) uses 7,500
training cases and separate 300-case development and fresh test sets. The
first pilot's 60 cases serve only as known regressions in that experiment.

## Data and split

`data.py` writes deterministic, original synthetic request/command examples with
scene metadata and the production command reference, system instructions and
few-shot context. Labels are command templates, not model-generated answers.
Training uses 32 task families. Development examples use separate prompts.
The final test uses 10 new compositions of known operations, with six variants
per family, different chain identifiers, intermediate distances and new wording.
Shared primitive operations and inference-time command syntax are intentional.

Training and test request strings and composition-family names are disjoint.
The fixed inference examples remain available to both models; this is not a
claim of novelty relative to the foundation model's unknown pretraining corpus.
The final test is kept on the Mac and is not transferred to the training job.
The manifest records split hashes and source hashes. Freeze it before training
and before inspecting baseline answers.

```sh
python experiments/finetune_4b/data.py --output /private/trial/data
python experiments/finetune_4b/validate_labels.py --binary /path/to/trajcli \
  --data /private/trial/data/train.jsonl --output /private/trial/train-check.json
python experiments/finetune_4b/evaluate.py --binary /path/to/trajcli \
  --data /private/trial/data/test.jsonl --validate-gold \
  --output /private/trial/test-reference-check.json
```

The reference checker executes commands in private synthetic viewers. Before
scoring models, calibrate the evaluator with `--oracle --calibrate` and
`--noop --calibrate`: known-correct plans should pass, while deliberate no-ops
should fail. None of these checks sends desktop keyboard events.

## Training

On Tokyo, put model downloads, the training environment, package caches,
checkpoints and export intermediates under a dedicated directory in
`/mnt/lustre/users/$USER`. Check available space and applicable quotas first;
the base, merged model and conversion intermediate each require about 8 GB,
in addition to dependencies, checkpoints and the final quantized model. Set
`UV_CACHE_DIR`, `HF_HOME` and `TMPDIR` inside that workspace. Keep source and
small configuration files in home storage. Scratch is temporary storage;
preserve selected adapters and reports separately before cleanup.

The pinned foundation checkpoint is `Qwen/Qwen3-4B` revision
`1cfa9a7208912126459214e8b04321603b3df60c`, licensed Apache-2.0. The trial uses
BF16 LoRA, rank 16, alpha 32, dropout 0.05, all attention/MLP projections,
learning rate 1e-4, seed 6729 and two epochs. Microbatch size is one with eight
gradient-accumulation steps. Loss covers completion tokens only; tokenizer
lengths and the loss mask are checked before training. No examples are silently
truncated. The lowest development-loss epoch is selected, without using test
outcomes. The base weights stay frozen during training.

`train.py --root /private/trial` reads `data/train.jsonl` and `data/dev.jsonl`
only, and requires a Slurm GPU allocation. It saves adapter weights, a merged
checkpoint, configuration, package versions, development losses and memory/time
measurements. The experiment uses a separate Python environment; see
`requirements.txt`. One GPU is sufficient for this trial.

If post-training export fails, `recover_export.py --source TRAINING_ROOT
--output NEW_EXPORT_ROOT` verifies and merges the checkpoint selected by the
saved development loss. It runs in a CPU allocation and does not retrain or
select another checkpoint using test results. `export.py --root EXPORT_ROOT`
converts that merged model to BF16 GGUF and then Q4_K_M.
Use `--quantizer PATH` for a separately installed quantizer; `--reuse-bf16`
retries quantization after a successful BF16 conversion. Only an export whose
tools exit successfully is finalized, and the output and utility hashes are
recorded.

## Evaluation

```sh
python experiments/finetune_4b/evaluate.py --binary /path/to/trajcli \
  --data /private/trial/data/test.jsonl --model PINNED_MODEL_TAG \
  --output /private/trial/model-results.json
```

Use `--resume` after an interruption to continue only unrecorded requests.
The evaluator checks the model tag, data and viewer hashes, mode and saved
request identities before proceeding. Recorded successes and failures are
preserved; completed failures are not retried.

Use the same viewer binary, prompt, schema, non-thinking mode, temperature,
seed, guard/repair policy and quantization type for both models. A transparent
loopback relay records model proposals, model calls and timings. A non-test
warm-up is excluded. The primary endpoint is the final scene, compared with the
predefined reference result: membership, visibility, representation, colours,
materials, camera, frame/playback, reader configuration, layers, box and text.
Selections are compared by atom identities; incidental layer names and revision
counters are ignored. Undo must restore the prior scene. Clarification cases
must actually ask a question; a guard blocking a wrong command is not credited
as a correct interpretation.

Report paired case outcomes and differences by composition family, including
failures, model repair counts and latency. Variants within a family are related,
so uncertainty should resample whole families, not treat all requests as
independent. This is a small synthetic pilot with one training seed, not a
general estimate of accuracy on users' trajectories. Record the model/export
hashes; matching quantization type does not guarantee identical quantizer builds.

## Primary references

- [Qwen3-4B checkpoint and licence](https://huggingface.co/Qwen/Qwen3-4B)
- [TRL supervised fine-tuning](https://huggingface.co/docs/trl/v0.26.0/en/sft_trainer)
- [Ollama model import](https://docs.ollama.com/import)
- [GBI project-specific Python environments](https://github.com/EIT-GBI/scientific-computing-docs/blob/main/sections/uv.md)

## Compound and starting-state experiments

The [compound-request comparison](results/2026-12-03-compound.md) reports the
expanded 300-case benchmark. A separate [scope and starting-state protocol](OVERNIGHT_PROTOCOL.md)
compares fresh and continued adapters using new wording and varied scenes.
Its generator is `data_overnight.py`; `fixtures/scene-templates.json` contains
metadata captured from the synthetic viewer fixtures. Model weights and generated
training datasets remain outside this repository.
