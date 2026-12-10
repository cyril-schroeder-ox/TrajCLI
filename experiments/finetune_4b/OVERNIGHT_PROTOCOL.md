# Scope and starting-state experiment

This experiment compares two practical training recipes for Qwen3-4B. It
does not isolate the effect of adapter initialization, because learning rate
also differs between recipes.

| Candidate | Initialization | Learning rate | Epochs |
| --- | --- | ---: | ---: |
| Continued | Selected adapter from the compound-request experiment | 3e-5 | 2 |
| Fresh | Original pinned Qwen3-4B instruction model, fresh rank-16 adapter | 1e-4 | 2 |

Training stops cleanly after at most 4h20m per candidate, even if two epochs
have not finished, leaving allocation time for final evaluation and saving.

Both use the same 12,000 training records: 9,030 new requests and 2,970 replayed
records from the previous **training** split. New requests include compact
ion/material/colour phrases, colour-only versus visibility-only scope, distinct
chain colours, existing-layer edits, relative frame/speed changes and incomplete
requests. Phrasing is manually authored; no model generates reference commands.

New starting scenes vary frame, speed, representation, colour scheme, background,
camera, chain visibility, colour overrides, protein material, box visibility,
looping, direction and existing layers. Scene templates come from the actual
viewer. Full-scene oracle controls independently check generated context against
the metadata sent by the viewer. Every new intent is audited against its labels;
all reference commands are executed in private viewer sessions, with prerequisite
layers and baseline restoration. These command checks establish executability,
not language-model accuracy.

Development and fresh test each contain 360 requests in 36 equally sized
operation-set families: 60 requests at each action count from one through six,
including 50 requests requiring clarification. Compound compositions are disjoint
between splits and exclude earlier benchmark compositions. Single-operation
semantics intentionally overlap: those cases test new wording and scene states.
All new normalized request strings are disjoint across splits and from previous
split strings. Starting-state categories and primitive commands remain shared.

Within each candidate, development loss selects a checkpoint at 500-step
intervals, including the final step. Only two checkpoint directories are kept.
Both candidates are exported with the same BF16-to-Q4_K_M toolchain. The same
native viewer and Ollama inference settings then score both candidates and the
current compound-trained model on complete development-scene outcomes.

The new candidate with higher development accuracy is selected; a tie favours
the continued candidate. Selection is recorded before any fresh-test prediction.
That candidate and the current model are evaluated on the same 360 fresh cases,
even if development does not favour the new candidate. Previously inspected
60-case and 300-case tests are secondary regression checks. No test outcome
changes training, checkpoint choice, candidate selection, prompts or scoring.

Scoring compares complete scene state, including unrelated settings and loaded
atom membership. Successfully applied requests must restore the preceding scene
with one undo. Correct clarification requires no commands, a nonempty question
and unchanged state. Results include paired fixes/regressions and uncertainty
from resampling whole operation-set families.

Training uses one H100, four CPU cores and 32 GB RAM, with a hard five-hour
limit per candidate; candidates run sequentially. CPU export requests four cores,
24 GB and 25 minutes per candidate. Base weights and environments are reused;
all remote working files and checkpoints remain on scratch. Fresh test records
stay on the Mac. A resumable Mac collector imports optional model tags and runs
the comparisons after exports finish. Remote training continues if the Mac or
chat disconnects; local evaluation needs the Mac and its Ollama service running.

This remains synthetic, finite-template training with one seed and small
two-chain fixtures. It does not establish unrestricted language reliability or
coverage of every application feature. Neither recipe automatically replaces
the application's default model.
