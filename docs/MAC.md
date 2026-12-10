# Mac launcher: local files and SSH

[Guide](README.md) · [Installation](LINUX.md) · [Natural-language commands](NATURAL_LANGUAGE.md)

Open `~/Applications/TrajCLI.command`, or run `trajcli` in Terminal. Choose
**Files on this Mac** for the local file browser, or **Files over SSH** for a
remote host and input path. The last SSH host and input path are remembered in
`~/.config/trajcli/launcher.json`; no passwords are stored there.
Use Left/Right and Backspace to edit prompt input. Up recalls the suggested
value or earlier input; Down moves forward through the session history. Enter
accepts a bracketed default without editing it.

Explicit inputs skip the source chooser:

```sh
trajcli /path/to/structure.pdb
trajcli /path/to/production.tpr /path/to/production.xtc
trajcli --remote SSH_HOST /remote/production.tpr /remote/production.xtc
trajcli --remote SSH_HOST /remote/simulation_directory
```

`SSH_HOST` is an alias from your normal SSH configuration. Use
`--ssh-config /path/to/config` for a separate configuration. Authentication uses
your existing SSH setup; remote-reader commands use non-interactive SSH. Sign in
through your institution's normal procedure first when credentials expire.

## Remote reading

The interface, rendering, exports and Ollama run on the Mac. An SSH reader on
the remote machine supplies selected atoms and requested frames. The full
trajectory stays remote. Standard and custom initial atom groups are available
before loading; water is included only when selected.

The current remote backend requires Slurm's CPU partition and an existing
TrajCLI reader installation in `~/software/TrajCLI`, including its MDAnalysis
Python environment and `current-source` link. `--reader-python PATH` selects
another remote interpreter. A temporary reader allocation is created and
released when the session closes. Reader size/time can be set with
`--reader-cpus`, `--reader-memory` and `--reader-time`.

`--plan` shows the intended launch without contacting SSH, allocating resources,
starting Ollama or changing the font:

```sh
trajcli --remote SSH_HOST /remote/production.tpr /remote/production.xtc --plan
```

Remote mode supports static structures and trajectories. Downloads, saved-source
reopening and coordinate-file export use local mode; normal viewer controls,
selections, calculations and local image/video exports share the existing API.
A processed-frame cache is bounded and removed on exit. Normal and compressed
reader responses preserve the source data's precision.

## Ollama

Install Ollama and download `qwen3:4b` once, as described in the
[natural-language guide](NATURAL_LANGUAGE.md). Model weights remain outside the
TrajCLI installation. The launcher reuses an available local Ollama service, or
starts an installed local runtime when possible; it does not download software
or weights during launch. Ordinary viewer commands work without Ollama.

For a runtime outside PATH, `launcher.json` can contain `ollama_binary` and
`ollama_models` paths. `TRAJCLI_OLLAMA_MODEL` chooses the model and
`TRAJCLI_OLLAMA_URL` selects an already running loopback endpoint.

Press `/` and enter `ask` followed by the request on the same line, for example:

```text
ask highlight all ions within 5 Å of chain B
```

Use the chain's actual topology identifier. Review/edit the proposed commands,
then Enter applies them; Esc discards them. `ask confirm off` enables direct
execution, and `ask confirm on` restores review. One undo reverts an applied
request. In SSH mode, the language model still runs on the Mac.
Use `ask mode on` for repeated natural-language requests without the prefix;
Esc or `ask mode off` leaves that mode. Ctrl+R retries the last interpretation,
always for review. Enter `undo`, or close the bar and press Ctrl+Z, to revert an
applied request.

## Automatic font switching

The full Mac installation installs the bundled fonts and wraps each Terminal
session. It selects the font face fitted to the tab's current size and restores
that tab's exact previous font/size afterward, including failed launches. This
works for both local and SSH inputs. It does not install or start a login font
monitor and does not type keyboard input.

Terminal automation permission may be required by macOS. Other terminal apps
use their configured font. The separate `--terminal-only` companion remains an
option for users who run the entire viewer inside an existing SSH tab, rather
than through the local Mac launcher.
