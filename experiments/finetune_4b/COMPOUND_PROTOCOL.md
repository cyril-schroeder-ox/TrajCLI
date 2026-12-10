# Compound-request fine-tuning experiment

This experiment evaluates a fresh LoRA adapter on the original pinned Qwen3-4B
checkpoint. It does not continue training the first adapter or change the
application's default model.

## Data

`data_compound.py` generates original synthetic requests and command labels:

| Split | Requests | Operation-set families | Purpose |
| --- | ---: | ---: | --- |
| Training | 7,500 | 250 | Learn primitives and their combinations |
| Development | 300 | 30 | Select the checkpoint |
| Fresh test | 300 | 30 | Compare the original model and both adapters |

Training contains 750 single-action requests and 6,750 compound requests,
with 1,350 each requesting two, three, four, five or six operation blocks.
There are 810 requests requiring clarification, distributed across single and
compound requests. Development and test each contain 50 clarification cases.
An operation block may require more than one native command: a coloured
highlight, for example, needs both layer creation and its colour setting.

Operation sets are disjoint across training, development and test. The fresh
test also excludes the known compositions from the first experiment. Clause
wording is split-specific; all normalized request strings are unique across
splits, and the fresh test requests do not overlap any first-round split.
Primitive operations and the production inference examples remain shared.
This is a compositional benchmark, not a claim of novel foundation-model
pretraining text or coverage of every application command.

Action order is shuffled. Different objects can have different colours and
chain targets, and different boolean settings can have opposing values in the
same request. Cases vary units, frame numbering, distances, named/hex colours,
materials, visibility, camera and playback settings. Fresh-test trajectory
states are paused so the expected frame does not change during measurement.

The generator audits labels against clause text, including chain identifiers,
ion distances and units, frame numbering, colours and boolean values. A unit
test deliberately inserts a wrong hide target and checks that the audit
rejects it. Every training/development label is then executed in a private
viewer; every fresh-test reference target is checked separately. Training
label checks can be sharded with `validate_labels.py --shards N --shard-index I`.
The coverage receipts include source and record-ID hashes.

Before model comparisons or training, the benchmark is calibrated with one
case per family: correct plans must pass 30/30 and deliberate no-ops must pass
0/30. The data hashes, code hashes and experiment settings are then frozen.
The 60 first-round test cases are a known regression set only; they are no
longer reported as unseen evaluation.

## Training

The base revision, LoRA rank 16, alpha 32, dropout 0.05, learning rate 1e-4,
completion-only loss, BF16 precision, microbatch one, gradient accumulation
eight and seed 6729 are retained from the first experiment. Two epochs are
requested. The original base weights remain frozen.

`train.py --checkpoint-steps 250` evaluates and saves every 250 optimizer steps
and at the final step. The lowest development-loss checkpoint is selected.
Only two checkpoint directories are retained, preserving the best checkpoint
and a recent recovery point. Checkpoints include optimizer/scheduler state for
resuming; the selected adapter is also saved separately. Development loss is
a selection proxy, not a claim of complete-request accuracy.

The run uses one H100, four CPU cores and 32 GB host RAM. The Slurm limit is
three hours, with approximately two hours of training expected from the first
run's measured throughput. On the HPC, all new temporary files, datasets, caches,
checkpoints and export intermediates are on scratch. The fresh test records stay
on the Mac, outside the training job. Existing base weights and
the isolated package environment are reused there. CPU-only conversion and
quantization follow successful training, releasing the GPU first.

## Evaluation

The original Q4_K_M model, first adapter and new adapter are evaluated on the
same 300 fresh requests with the same viewer, prompt, schema, non-thinking
mode, generation settings and guard/repair policy. The first adapter and new
adapter use the same pinned base and quantizer release. The original model's
quantizer provenance was not reproduced.

Scoring requires the complete reference scene, including unrelated state
remaining unchanged. Successful applied requests must undo in one action.
Clarification cases require an empty command list, nonempty clarification and
an unchanged scene; a guard rejecting an invented command is not credited as
a correct interpretation. Infrastructure failures are identified separately.

Results are reported by operation-set family and requested action count,
including paired fixes/regressions and warmed local inference timing.
Uncertainty resamples the 30 whole test families, since the ten variants in
each family are related. The final test does not guide checkpoint selection
or further changes to the training data.

This remains a manually designed synthetic benchmark with one training seed.
It does not establish reliability for all natural-language requests. Separate
known trajectory regressions check deployment without increasing the unseen
test count.

Checkpoint retention and model selection follow the pinned
[Transformers Trainer interface](https://huggingface.co/docs/transformers/v4.57.3/en/main_classes/trainer).
