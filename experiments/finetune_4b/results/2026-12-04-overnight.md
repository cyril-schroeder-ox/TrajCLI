# Scope and starting-state results

On the same 360 fresh held-out requests, the selected new adapter passed **305/360 (84.7%)**, compared with **246/360 (68.3%)** for the preceding compound-trained adapter: **+16.4 percentage points**. There were **70 fixes and 11 regressions**. The paired 95% whole-family bootstrap interval for improvement was **+8.6 to +24.4 points** (36 families, 10 variants each; 10,000 resamples).

## Selection

| Recipe | Development accuracy | Selected checkpoint |
| --- | ---: | --- |
| Preceding compound adapter | 275/360 (76.4%) | Existing model |
| Continue that adapter, learning rate 3e-5 | 319/360 (88.6%) | Step 2,000 |
| Fresh adapter on original base, learning rate 1e-4 | **355/360 (98.6%)** | Step 500 |

Development accuracy selected the fresh recipe before fresh-test predictions.
The continued recipe was not evaluated on the new held-out test. Both recipes
completed two epochs and 3,000 optimizer steps, within their clean time budgets.
Their recorded training-stage elapsed times were approximately 3h50m each,
including initial/final development evaluation. They ran concurrently, one H100
each. Checkpoints were selected by development loss within each recipe.

Initialization and learning rate both differed, so this experiment compares two
practical recipes rather than isolating the causal effect of initialization.
The selected checkpoints preceded the final step; additional epochs were not
needed to obtain either selected checkpoint in this run.

## Fresh-test behaviour

Both models correctly clarified all 50 incomplete/unknown-target requests.
Actionable requests improved from **196/310 to 255/310**. All **255 successful
new-model applications** restored the preceding scene with one undo. The new
model still failed **55 requests**; improved aggregate accuracy does not remove
the need to review proposals.

| Requested action blocks | Previous model | Selected model |
| --- | ---: | ---: |
| 1 | 47/60 | 49/60 |
| 2 | 45/60 | 55/60 |
| 3 | 34/60 | 45/60 |
| 4 | 43/60 | 51/60 |
| 5 | 46/60 | 55/60 |
| 6 | 31/60 | 50/60 |

Compositions differ between action counts, so these rows do not isolate an
effect of request length.

## Known regression sets

| Previously inspected set | Previous model | Selected model | Fixes / regressions |
| --- | ---: | ---: | ---: |
| 300 compound requests | 228/300 (76.0%) | 253/300 (84.3%) | 37 / 12 |
| 60 original requests | 51/60 (85.0%) | 53/60 (88.3%) | 7 / 5 |

The visibility/frame/pause family in the older 60-case set regressed from 6/6
to 1/6. These sets are known regressions, not fresh evidence. Their failures
remain recorded; no training or scoring changes followed inspection.

## Execution and limits

All comparisons used the same source-matched Linux viewer, MDAnalysis 2.11.0,
H100/CUDA inference, Ollama 0.40.19, Q4_K_M weights, prompts, schema, temperature
zero, seed 42, context length 8,192 and guard/repair policy. Four independent
viewer workers partitioned each model's frozen cases. Merging required exact,
disjoint coverage and a model response for every case. Correct-plan controls
passed 36/36; deliberately wrong plans passed 0/36.

The baseline development evaluation took 24.0 minutes; candidate development
evaluations took 22.6 and 22.9 minutes. Fresh-test evaluations took 24.2 minutes
for the previous model and 22.4 minutes for the selected model. Independent
models ran concurrently. The complete report was written at **15:51:41 UTC on
4 December 2026**.

Linux/CUDA and parallel execution can change model outputs relative to Mac/Metal.
Every comparison model was rerun on Tokyo; earlier Mac scores were not reused.
The benchmark remains synthetic, uses finite manually authored templates and
small two-chain fixtures, and has one training seed. It does not establish
reliability for unrestricted user requests or every application feature.

The application default remains unchanged. Model weights and training datasets
remain outside the repository.

[Results and paired statistics](2026-12-04-overnight.json) ·
[Per-case audit](2026-12-04-overnight-cases.json) ·
[Training protocol](../OVERNIGHT_PROTOCOL.md) ·
[Tokyo evaluation](../TOKYO_EVALUATION.md) ·
[Execution amendments](2026-12-04-overnight-execution.json)
