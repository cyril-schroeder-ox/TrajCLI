# Natural-language commands

[Guide](README.md) · [Commands and scripting](SCRIPTING.md)

`ask` translates a request through a local Ollama model into viewer commands.
Model installation is optional; ordinary commands work without it.
Natural-language interpretation is experimental; the generated commands remain
visible and requests share the viewer's undo history.

## Setup

Install [Ollama](https://ollama.com/download), then download a model:

```sh
ollama pull qwen3:4b
```

Start the Ollama application, or run `OLLAMA_NO_CLOUD=1 ollama serve`. The default
endpoint is `http://127.0.0.1:11434`. No API key is needed. Model weights are
cached by Ollama outside the TrajCLI repository and reused between sessions.
The Qwen3 4B model download is approximately 2.5 GB, excluding Ollama itself.

Open the command bar with `/`, then enter `ask` and the request on the same line:

```text
ask highlight all ions within 5 Å of chain B
ask hide chain A without unloading it
ask hide periodic boundary condition box
ask use perspective projection and make the background #18202A
ask highlight residue 42 of chain A as red spheres
```

By default, the generated commands appear in the command bar with **Did you mean
this?**. The scene stays unchanged. Edit the commands if needed, then press
**Enter** to run them; **Esc** discards the review. Multiple commands share one
editable line, separated by semicolons outside quotes.
To keep entering natural-language requests, enter `ask mode on`. The prompt
becomes **Ask >**; subsequent requests need no `ask` prefix. Review still shows
ordinary commands, and Enter applies those commands literally. The next input
returns to **Ask >**. **Esc** leaves the mode (and discards a pending review),
or enter `ask mode off` to return to ordinary commands. Single-use
`ask REQUEST` remains available outside this mode.
The output lists the proposed or applied commands in plain text. For example,
the periodic-box request proposes `box off`; `hide` applies to molecular
selections. Entering a sentence without `ask` treats it as an ordinary command.

Choose the mode for the current viewer session:

```text
ask confirm on
ask confirm off
ask confirm
```

`on` enables review, `off` enables direct execution, and the command without a
value reports the current mode. Results list the generated
commands, model and elapsed translation time. `undo` or **Ctrl+Z**
reverts the changes from one request; `redo` or **Ctrl+Y** reapplies them.
`ask cancel` stops an in-progress translation or discards a pending review.
Esc during translation closes the bar without cancelling the request.
Press **Ctrl+R** in the command bar, or enter `ask retry`, to reinterpret the
last request. Retry uses a new seed, moderate sampling and the preceding proposal
as feedback. It always presents a review, even with direct execution enabled.
An unambiguous request can legitimately produce the same commands again.
Retry does not undo previously applied commands; use **Esc**, then **Ctrl+Z**,
or enter `undo` to revert them first.
With confirmation on, `ask apply` executes the pending proposal through the API
or a command file; Enter in the command bar also supports editing it first.

Requests can use informal wording and omit punctuation. Ordinary language is
case-insensitive; molecular identifiers retain their topology spelling. A
different case can only identify a target when the match is unambiguous.
Chain/group names come from the open topology. For example, a chain named
`PROB` is not automatically interpreted as chain B. Missing or ambiguous targets
require a more specific request. Each request is independent: repeat the target
rather than relying on a pronoun from an earlier request.

## Selection and playback

- **Hide/show** changes visibility while preserving loaded atoms.
- **Load/add** changes which atoms are loaded. Layers operate on loaded atoms.
- **Highlight** adds a representation while retaining the base view.
- Nearby-ion requests use the viewer's periodic distance calculation and ion
  overlay, including ions excluded from the initial load. Membership updates
  during playback. Other spatial layer selections use membership at creation.
- Ion spheres use the existing overlay: `material apply ions Neon` changes their
  material, and `entity ion '*' #FFC0CB` sets the fallback ion colour. Individual
  ion-element colours take precedence. These settings also apply as ions enter
  the cutoff during playback. The protein representation stays unchanged.
- Distances are in Å unless specified otherwise. Natural-language frame numbers
  are one-based unless explicitly described as zero-based; ordinary `frame`
  commands remain zero-based.

The model interprets language; TrajCLI evaluates selections and calculates
distances. Model output is checked against the command parser before any part of
the plan executes. This catches invalid commands, but cannot guarantee that a
valid command captures the intended meaning. A runtime failure stops execution;
earlier changes from that request remain undoable together.
An oversized layer overlay is omitted while an enabled base representation
remains visible. Use `undo` to revert the request, or hide/remove the layer.
Additional checks reject unknown materials and selection identifiers, invalid
frame/stride values, altered literal colour codes, and loading changes that
contradict an explicit preservation constraint. Nearby-ion overlays cannot be
combined with additional atom layers in one interpretation. A rejected plan gets
one correction attempt; a second rejected plan applies no commands. These checks
do not establish that every otherwise valid plan matches the request.

Session viewing, selections, playback and calculations are supported. File
operations, downloads, shell/Python/code execution and unrelated topics are
rejected before the model receives scene metadata. Model output must be a short
JSON object containing either a viewer command list or one clarification
question. The command list is limited to known TrajCLI commands and shell
metacharacters are rejected before parser validation.

## Models and local connections

Select an installed model when launching TrajCLI:

```sh
TRAJCLI_OLLAMA_MODEL=qwen3:1.7b trajcli structure.pdb
```

The Mac launcher also reads an optional `ollama_model` value from
`~/.config/trajcli/launcher.json`. An explicit `TRAJCLI_OLLAMA_MODEL` takes
precedence. The configured model must already be installed in the local service.

`qwen3:1.7b` downloads approximately 1.4 GB, but is not recommended for command
interpretation. The 4B model is the default based on the comparison below.

Use `TRAJCLI_OLLAMA_URL=http://127.0.0.1:PORT` for a different local port.
Only loopback HTTP endpoints are accepted; redirects, HTTP proxies and
cloud-backed models are disabled. The model receives the request, command
reference and bounded scene metadata such as group definitions and chain names.
Coordinates, trajectory arrays and source file paths are not included.

When TrajCLI runs over SSH, localhost refers to the remote host. To use Ollama
on the Mac while viewing on a remote host, forward a remote loopback port:

```sh
ssh -R 11435:127.0.0.1:11434 user@host
# In that remote shell:
TRAJCLI_OLLAMA_URL=http://127.0.0.1:11435 trajcli structure.pdb
```

Keep Ollama bound to loopback. If running a model on a shared cluster instead,
use an allocated compute job under that cluster's resource policy.
The tunnel must reach the machine running the viewer: forwarding to a login
node alone does not make its loopback port available inside a job on another node.

The [Mac launcher](MAC.md) runs language translation on the local
computer automatically, while its existing trajectory reader stays remote.
Ollama on the Mac therefore needs no additional SSH tunnel in that mode.

## Python

```python
from trajcli import Viewer

viewer = Viewer("/private/directory/viewer.sock", timeout=160)
result = viewer.ask("highlight all ions within 5 Å of chain B")
print(result["commands"])
if result["preview"]:
    viewer.command("ask apply")  # execute after inspecting the proposal
viewer.undo()
```

The viewer process chooses the model and endpoint. Set the environment variables
before starting that process. The same `ask` command also works in command files
and through `--command`. No extra Python packages are required for translation.

## Model comparison

The 2026-12-02 comparison used Ollama 0.40.19 on an Apple M5 with Metal GPU
inference, quantised Qwen3 models, an 8,192-token context, temperature 0 and
thinking disabled and confirmation off for execution checks. Inference with thinking enabled was too slow for interactive
use in the development trial and was not used for the full comparison.

| Model | Download | Passed checks | Median translation time |
| --- | --- | --- | --- |
| Qwen3 1.7B | 1.4 GB | 26 / 40 | 0.31 s |
| Qwen3 4B | 2.5 GB | 39 / 40 | 2.56 s |

These are synthetic end-to-end checks, including local input policies and
execution guards. Some requests were used during prompt development; the
results are not an independent estimate of general language accuracy. Timings
exclude command execution and preflight rejections, and vary with model loading,
cache state, hardware and other work. This verification also overlapped build
and remote-reader checks; it was not an isolated timing benchmark. The full
[requests, outputs and failures](natural-language-results.json) are retained.

The 4B failure was `Paint chain B yellow`: it proposed an invalid command and
the view remained unchanged. The explicit equivalent is `entity chain B yellow`.
The 1.7B model also misinterpreted frame numbering, visibility and colours, so
its smaller download does not justify using it as the default.

The optional benchmark requires the developer Python environment, both models
already installed, and a running local Ollama service:

```sh
python scripts/check_natural_language.py --binary /path/to/trajcli \
  --models qwen3:1.7b qwen3:4b --output /tmp/trajcli-model-comparison.json
```

It uses a synthetic trajectory with known chains, waters, ions and a ligand.
Each request runs through the actual viewer and is checked against expected
commands or scene state. It also checks unwanted camera/load changes and shared
undo/redo. Every result, including failures and timings, is retained in JSON.
