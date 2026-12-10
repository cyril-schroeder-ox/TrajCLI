# Tokyo evaluation backend

Evaluation uses the same frozen viewer source, model weights, request records,
prompts, JSON schema, decoding settings, guards and scene/undo scoring as the
Mac workflow. The backend is Linux/CUDA on H100 with the pinned
[Ollama 0.40.19 release](https://github.com/ollama/ollama/releases/tag/v0.40.19).
Backend arithmetic can change model outputs, so every comparison model is
rerun on Tokyo; earlier Mac accuracy values are not substituted into the paired
comparison. The platform and native binary hashes are recorded.

The source-matched Linux build must pass all 36 correct-plan controls and reject
all 36 deliberately wrong plans. Controls include actual scene metadata, unrelated
state and undo. Model inference starts only after those controls pass and GPU
offload is verified.

Each model uses one H100 and four independent viewer workers. Requests are
partitioned deterministically. The existing evaluator and scoring are unchanged;
a thin adapter supplies the case partition and Linux private-terminal ownership.
Result merging rejects duplicate, missing, foreign or mismatched records and
missing model responses. The 16-family development pilot measures serial versus
parallel wall time separately from the benchmark.

The current model's development evaluation can run while training continues.
Each new candidate's development job waits for its own export. Development
accuracy selects the candidate, with the continued adapter winning a tie. Only
after selection is saved do the current and selected models run the fresh test
and the two known regression sets. Models execute in parallel where independent.

Frozen test records are staged in a separate evaluation workspace on scratch.
Neither running training job receives or reads a test file. Compiler outputs,
runtimes, model stores and results remain on scratch. Lock-sensitive disposable
compiler caches use node-local temporary storage. The application installation
and default model are unchanged.

The scripts in `tokyo_eval/` are deployment templates for this recorded
experiment. The original frozen protocol remains the audit record for training;
the transport protocol and execution amendment record the evaluation change.
