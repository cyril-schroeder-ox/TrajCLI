//! One task-oriented catalogue for both the guide and its search results.
use crate::keybindings::KeyBindings;
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};
struct Content<'a> {
    bindings: &'a KeyBindings,
    lines: Vec<Line<'static>>,
    width: usize,
}
impl Content<'_> {
    fn heading(&mut self, title: &str) {
        if !self.lines.is_empty() {
            self.lines.push(Line::raw(""));
            self.lines.push(Line::raw(""));
        }
        self.lines.push(Line::from(Span::styled(
            title.to_owned(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        self.lines.push(Line::raw(""));
    }
    fn text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.width == 0 {
            self.lines.push(Line::raw(text));
            return;
        }
        let mut row = String::new();
        for word in text.split_whitespace() {
            let candidate = if row.is_empty() {
                word.to_owned()
            } else {
                format!("{row} {word}")
            };
            if Line::raw(candidate.as_str()).width() > self.width && !row.is_empty() {
                self.lines.push(Line::raw(std::mem::take(&mut row)));
            }
            if !row.is_empty() {
                row.push(' ');
            }
            row.push_str(word);
        }
        self.lines.push(Line::raw(row));
    }
    fn key(&mut self, action: &str, description: &str) {
        self.text(format!("{}: {description}", self.bindings.label(action)));
    }
    fn gap(&mut self) {
        self.lines.push(Line::raw(""));
    }
}
pub fn lines(bindings: &KeyBindings, width: u16) -> Vec<Line<'static>> {
    let mut c = Content {
        bindings,
        lines: Vec::new(),
        width: if width == 0 {
            0
        } else {
            usize::from(width).min(100)
        },
    };
    c.heading("Camera framing and orientation");
    for (a, t) in [
        ("center_fit", "Centre + fit scene"),
        ("follow_center", "Track geometry centre"),
        (
            "mouse",
            "Mouse capture: left drag rotate, right/middle drag pan, wheel zoom",
        ),
        ("reset", "Reset + fit view"),
        ("zoom_in", "Zoom in"),
        ("zoom_out", "Zoom out"),
        ("projection", "Ortho/perspective"),
        (
            "hide_text",
            "Hide/restore interface text and labels; molecule uses the full terminal",
        ),
        (
            "rotation_frame",
            "Toggle screen / molecule axes; the same rotation keys use that frame",
        ),
        ("rotate_left", "Rotate left"),
        ("rotate_right", "Rotate right"),
        ("rotate_up", "Rotate up about the chosen X axis"),
        ("rotate_down", "Rotate down about the chosen X axis"),
        ("roll_left", "Roll left about the chosen Z axis"),
        ("roll_right", "Roll right about the chosen Z axis"),
        (
            "axes",
            "Show/hide system axes: X red, Y yellow, Z blue; D changes position",
        ),
        ("pan_left", "Pan left"),
        ("pan_right", "Pan right"),
        ("pan_up", "Pan up"),
        ("pan_down", "Pan down"),
    ] {
        c.key(a, t);
    }
    c.text("Screen axes remain fixed relative to the display; molecule axes move with the structure. Rotation keys, mouse drag, continuous spin and full-turn exports use the chosen frame. The status bar shows rotation:screen/molecule. Switching frames does not change the current pose.");
    c.text("Adding species or showing the cell keeps the camera; fit explicitly when needed. Disable mouse capture to select terminal text.");

    c.heading("Continuous rotation");
    for (a, t) in [
        ("auto_rotate_x", "Forward X rotation"),
        ("auto_rotate_y", "Forward Y rotation"),
        ("auto_rotate_z", "Forward Z rotation"),
        ("reverse_rotate_x", "Reverse X rotation"),
        ("reverse_rotate_y", "Reverse Y rotation"),
        ("reverse_rotate_z", "Reverse Z rotation"),
        ("rotation_slower", "Slower rotation"),
        ("rotation_faster", "Faster rotation"),
        ("stop_rotation", "Stop all rotation, preserving this view"),
    ] {
        c.key(a, t);
    }
    c.text("Axes can be combined; rotation also works on a paused trajectory. For a seamless loop use V → Capture: One full turn.");

    c.heading("Appearance: representations and colours");
    for (a, t) in [
        (
            "representation",
            "Representation: Backbone / Tube / Cartoon / NewCartoon / Wireframe / Surface",
        ),
        (
            "render",
            "Text renderer: Braille / FineDots / Octant / Quadrant / shaded / ASCII",
        ),
        (
            "fullhd",
            "Pixel graphics: automatically detected Kitty, Sixel or iTerm2; otherwise text",
        ),
        (
            "appearance",
            "Colour picker: entity / background colours, RGB sliders, 2D HSV map, named swatches",
        ),
        (
            "colour",
            "Colour scheme: structure / element / chain / B-factor / sequence / pLDDT / hydrophobicity / residue type (VMD) / residue charge / potential",
        ),
        ("palette", "Cycle the native chain palette"),
        ("materials", "Materials / atom radius / bond width / glow"),
        (
            "layers",
            "Representation layers: combine styles for selected atoms",
        ),
        ("silhouette", "Borders / silhouettes around shapes"),
        ("flat_colours", "Unlit / flat colours without depth shading"),
        ("hydrogens", "Show/hide H atoms"),
        ("ligands", "Show/hide loaded ligands and ions"),
        ("box", "Show/hide the periodic cell box; preserve camera"),
    ] {
        c.key(a, t);
    }
    c.gap();
    c.text(
        "E → target → Enter/Right: Named colours first, then Hex, RGB sliders, Hue and the 2D map.",
    );
    c.text("In the picker, Up/Down selects fields; Left/Right adjusts RGB/hue; Shift uses larger steps. Click or drag a slider/map when mouse capture is enabled.");
    c.text("Enter/Right on 2D map enables four-arrow saturation/brightness editing; Enter finishes that edit; Esc undoes it.");
    c.text("Named colours and Matplotlib maps: fuzzy name search; exact names rank first. Ctrl+U clears the search.");
    c.text("E → Element colours: find any of 118 elements by name/symbol, edit with the colour picker; Ctrl+R resets one element. Applied colours save for future sessions and are included in views/backups.");
    c.text("E → Colour map → Enter/Right: search 182 Matplotlib maps, including reversed _r variants; Native colours resets the map.");
    c.text("Maps colour chain IDs, sequence position, B-factors (5–80 Å²) or pLDDT (0–100). Explicit colour overrides take precedence.");

    c.text("E → Colour scheme → Residue type (VMD): basic blue, acidic red, polar green, nonpolar white. This categorical scheme combines charge class and polarity; it is separate from the continuous hydrophobicity gradient. HIS is basic, HSD/HSE polar, GLY polar and CYS nonpolar, matching VMD. Unknown molecules are grey; explicit entity colours take precedence.");
    c.text("E → Colour scheme: hydrophobicity uses Kyte–Doolittle values, Teal (hydrophilic) through White to Ochre (hydrophobic).");
    c.text("Residue charge uses red (negative), white (neutral), blue (positive). Potential calculates a Coulombic field, with the same colours at -10/0/+10 kcal/(mol e).");
    c.text("Potential uses topology partial charges when complete; otherwise the status explicitly says formal approximation. See docs/PROPERTIES.md for charge assumptions and limits.");

    c.heading("DNA, RNA and atom-level views");
    c.key("nucleotides", "Nucleotide styles: Plain / Filled / Slab / Tube-Slab / Ellipsoid / Muffler / Ladder / Stubs; type to find a style, Enter applies, Esc cancels.");
    c.text("E → Nucleotide colours: A orange, T/U sky blue, G bluish green, C reddish purple. In L choose a Nucleotides representation for an individual group or chain.");
    c.text("L also offers Ball and stick and Spheres for DNA/RNA, small ligands or any atom selection. Radius and bond controls change appearance only; J controls hydrogen visibility.");
    c.text("Ladder pairs compatible bases by heavy-atom geometry; it is a depiction, not a hydrogen-bond analysis. See docs/NUCLEOTIDES.md.");

    c.heading("Materials, sizes and neon glow");
    c.text("M opens Materials by group, with General settings first, then molecule-type defaults and group/layer assignments. Up/Down selects a row; Enter opens its editor. Right also opens General and molecule defaults; Left/Right assigns a preset on group/layer rows. Ctrl+R restores inheritance.");
    c.text("Group assignments set materials on the base representation. Later assignments take precedence on overlaps; explicit layer materials are independent. Saved views store these assignments.");
    c.text("M → General contains whole-view brightness and base bond width. Protein/Ligand/Ion/Surface defaults below it contain each type’s material and size controls. Custom presets are shared with L.");
    c.key(
        "materials",
        "Materials: General, molecule defaults and group/layer assignments",
    );
    c.text("Ctrl+F finds a material preset. Up/Down selects a slider; Left/Right adjusts it, Shift uses larger steps. Click or drag sliders when mouse capture is enabled; Enter types an exact value.");
    c.text("Choose Neon for a bright core and coloured halo, or adjust Glow strength on any material. Zero disables glow.");
    c.text("Pixel view / PNG / GIF use a soft bloom; text views approximate the halo with coloured samples. Colour and geometry remain independent.");
    c.gap();
    c.text("Ion/atom radius, bond width, tube radius and cartoon widths change visual sizes, not coordinates or analysis distances.");
    c.text("Ctrl+N creates a named Matte material; Ctrl+D copies the current material. c/v copies/pastes between targets.");
    c.text("Ctrl+S saves choices and custom materials across sessions on the viewer host. Use --materials FILE to select a shared library.");
    c.text("M Left/Right includes Inherit for both groups and layers; Ctrl+R also restores it. Inherited layers use matching group assignments or the global protein/surface material.");

    c.heading("Groups and selection expressions");
    c.key(
        "selection",
        "Species / atom selection: visible groups and per-frame recompute",
    );
    c.text("Ctrl+F finds groups by name or expression. Ctrl+N creates a group; Enter edits its selection; Ctrl+D duplicates it.");
    c.text("Space shows/hides a group. The Recompute column [x] updates a custom selection each frame; [ ] freezes membership (default).");
    c.text("u toggles Recompute on a custom group; built-in groups have fixed membership. L creates a representation layer from the chosen group.");
    c.gap();
    for line in crate::completion::REFERENCE {
        c.text(*line);
    }
    c.gap();
    c.text(
        "Examples: protein and not name H* | resname ZN2 | water and within 0.5 nm of (protein)",
    );
    c.text("Distances default to Å and use the current periodic cell; explicit nm is accepted. Tab completes expressions only.");

    c.heading("Representation layers");
    c.key(
        "layers",
        "Open layers; Space toggles the base view or a selected layer",
    );
    c.text("Ctrl+F: fuzzy-find a layer, or a representation/material in its editor. Ctrl+N: new layer. Enter: edit. Ctrl+D: duplicate and modify its expression. Delete: remove a layer.");
    c.text("One layer selection can combine several styles. On Representation press Enter: Space adds/removes a style; Enter selects its independent appearance controls. Esc undoes style-list changes.");
    c.text("Surface draws only the surface; add NewCartoon explicitly to combine them. Each style retains its own colour, material, opacity and sizes.");
    c.text("Enter on Colour opens the shared picker; apply returns to the size field, then Enter applies the layer.");
    c.text("Layer expressions select atoms already loaded. Use G first to load more species. Layers share the camera and depth buffer in the viewer and exports.");
    c.text("Sugars: SNFG symbols and Filled rings; Lipids: Heads and tails. Load Sugars/Lipids from G, then create the matching L style. Recognition covers bundled common residue names; unrecognised molecules retain atomic styles. Symbols are 3D shape/colour adaptations, not linkage/stereochemistry annotations.");

    c.heading("Playback and trajectory frames");
    for (a, t) in [
        ("play_pause", "Play/pause"),
        ("play_forward", "Play forward"),
        ("reverse", "Reverse playback"),
        ("loop", "Loop/once"),
        ("previous_frame", "Previous frame"),
        ("next_frame", "Next frame"),
        ("back_ten", "Back 10 frames"),
        ("forward_ten", "Forward 10 frames"),
        ("first_frame", "First frame"),
        ("last_frame", "Last frame"),
        ("seek", "Go to a displayed frame (1-based)"),
        ("slower", "Slower playback"),
        ("faster", "Faster playback"),
        ("stop_playback", "Speed 0 (stop)"),
        ("set_stride", "Set frame stride"),
        ("stride_down", "Halve stride"),
        ("stride_up", "Double stride"),
        ("alignment", "Toggle alignment when configured"),
    ] {
        c.key(a, t);
    }
    c.gap();
    c.text("Speed is 0–10; playback stride skips available frames. CLI --load-stride N or Ctrl+O → Load every Nth frame selects source frames 1, 1+N, ... per file. Appends can use their own sampling. Continuous PBC still tracks intermediate source frames when needed.");
    c.text("PBC at startup: --pbc continuous (default), whole or none. Alignment example: --align 'protein and name CA'.");

    c.heading("Chains and contacts");
    c.text("Esc closes contacts or cancels a pending calculation; inside a nested menu Esc closes that menu first.");
    for (a, t) in [
        ("previous_chain", "Previous chain"),
        ("next_chain", "Next chain"),
        ("interface", "Analyse/toggle the selected chain's interface"),
        ("interactions", "Interaction lines"),
    ] {
        c.key(a, t);
    }
    c.text("Contact analysis uses the current periodic cell when available. Interaction classifications are distance/element heuristics, not measured affinity.");

    c.heading("Save, load and recover a session");
    c.key("views", "Saved visualization versions");
    c.text("S → Ctrl+N: save camera/orientation, exact frame, representations, colours, groups, materials and input paths in one compressed view file.");
    c.text("Ctrl+F finds saved versions. Ctrl+O: load view in this session. On Save new, Ctrl+O accepts a file path. a applies settings to the current files/frame.");
    c.text("Shift+O reopens the recorded topology/trajectory. Ctrl+D copies a saved version; Ctrl+S offers to overwrite the selected version.");
    c.text("p chooses relative/absolute input paths. State files reference trajectories; they do not embed the trajectory.");
    c.gap();
    c.text("D → Automatic backup: enable a rolling backup (default off); initial interval 5 minutes. Back up now writes immediately.");
    c.text("Restore the latest backup: trajcli --backup --local, or S → Latest automatic backup → Ctrl+O: load view.");

    c.heading("Molecular coordinates, PNG images and GIF / MP4");
    c.text("H → Ctrl+Y: export a PDB/GRO frame or XTC/TRR/DCD trajectory. Choose displayed groups or a selection, first/last frame and stride.");
    c.text("Coordinate exports preserve source coordinates and freeze atom membership. A mapping sidecar records original atom indices and times; XTC/TRR/DCD also get a GRO topology.");
    c.key(
        "screenshot",
        "High-resolution PNG: path, resolution, mesh quality, appearance and transparency",
    );
    c.key(
        "record",
        "Recording options; press again to stop a live recording",
    );
    c.key("record_style", "Choose the next recording appearance");
    c.text("Terminal view exports the viewport's dots/blocks/pixels. Smooth render uses molecular pixels; mesh quality and pixel dimensions are separate.");
    c.gap();
    c.text("Seamless rotation: V → Capture: One full turn → axis / frame count / frame rate → Enter → save .gif or .mp4.");
    c.text("One full turn freezes the current geometry, includes no duplicate end frame, and preserves the live camera. Esc cancels rendering or discards an unsaved clip.");
    c.text("GIF works without external software; MP4 requires optional FFmpeg. Files are saved on the machine running trajcli.");

    c.heading("Open local files and trajectories");
    c.text("Ctrl+O: open a local molecule, fetch an RCSB/AlphaFold model, or append trajectories without leaving the viewer.");
    c.text("Start empty with trajcli --local, or load a topology alone. Ctrl+O reviews the exact file order before loading; Esc goes back. Replacement offers Save latest backup / Discard / Cancel. Save or load failures preserve the current session.");
    c.text("Append trajectories keeps the current topology, view, groups and layers. Frames are prepared in the background with a progress bar, then appended as one transaction.");
    c.text("Wildcards work here and in the shell: traj?.xtc, *.xtc, **/*.xtc (quote patterns on the command line). Each pattern is naturally sorted; argument order is preserved and duplicate paths are removed.");
    c.text("The header shows each frame's source file and local frame number. Coordinate-only XTC files cannot prove atom identity/order; supply the matching full topology.");
    c.gap();
    c.text("Open a file: trajcli structure.pdb --local");
    c.text("Open a trajectory: trajcli topology.tpr trajectory.xtc --local");
    c.text("Start in Braille; a valid periodic cell is shown automatically. Files stay on the host running trajcli.");
    c.gap();
    c.key(
        "help",
        "Open this guide from any window; Esc returns to that window",
    );
    c.text("Ctrl+F: find a feature, shortcut or command (for example alphafold, glow, backup or colours)");
    c.text("Guide: Up/Down chooses a topic; Enter/Right opens details; Esc returns to topics. Ctrl+F searches everything.");
    c.text("Ctrl+T opens/closes the beginner tutorial. At startup it introduces the main workflows using your active bindings. Space toggles Don't show again and remembers the choice on this host. --tutorial forces it open; --no-tutorial skips only this launch.");

    c.heading("Download AlphaFold / RCSB structures");
    c.text("AlphaFold DB — UniProt accession: trajcli --fetch P69905 --local");
    c.text("AlphaFold DB — exact fragment/model ID: trajcli --fetch AF-P69905-F1 --local");
    c.text("Bare UniProt accessions select the canonical sequence; isoforms: P78369-2 or AF-P78369-2-F1. Available AlphaFold DB models only.");
    c.text("RCSB PDB — four-character PDB ID: trajcli --fetch 1UBQ --local");
    c.gap();
    c.text("In the viewer: Ctrl+O → Topology / ID → enter 1UBQ or P69905 → Enter → review → Enter to load. Keep Operation on Replace system.");
    c.text("AlphaFold models start coloured by pLDDT confidence; RCSB models start coloured by chain. --color overrides this.");
    c.text("For a local predicted model: trajcli model.cif --color plddt --local");
    c.text("pLDDT is confidence (0–100), not a measured B-factor or evidence of binding.");
    c.text("Downloaded structures are cached on the viewer host; saved views reference that cached file.");

    c.text("Colour maps keep the selected property: hydrophobicity maps -4.5…+4.5, residue charge -1…+1, potential -10…+10 kcal/(mol e). Each property remembers its own map within the view. E → Colour map → Ctrl+R restores the built-in palette; E Ctrl+S explicitly saves the current property's map as your personal default. Selecting a map alone never changes defaults.");
    c.heading("Mouse selection and hover");
    c.text("p cycles mouse selection from Chain to Residue to Side chain to Atom; the bottom bar shows the active mode, and Esc returns to rotation. Ctrl+E opens/closes Mouse selection. Choose Chain, Residue, Side chain or Atom with arrows or the mouse. Click an entity to select/deselect it. With the menu closed, Tab/Shift+Tab move focus and Enter toggles selection; cyan diamonds show focus, yellow filled dots show picks. The identity and picked atom count confirm membership. Colours and Representation open a visual layer editor; Save picks opens a named custom group editor. Enter commits, Esc cancels.");
    c.text("Hover identity is optional. Its black label shows chain, residue number/insertion code and atom name at the chosen granularity. It also works after returning to normal drag navigation. Turning it off restores drag-only reporting; hover events are limited to 20 per second before entering the UI queue.");
    c.text("Picking uses rendered depth, nearest atom anchors and a nearest-source-atom fallback on cartoon/surface geometry. Surface pixels represent an interpolated surface; their nearest atom is an identity anchor, not a separate physical atom at that pixel. Hidden groups are excluded. Camera/frame changes invalidate the screen index; original topology indices define groups and visual layers.");
    c.heading("Commands and scripting");
    c.text("Mac launcher: open Applications/TrajCLI.command or run trajcli without arguments to choose local files or SSH. trajcli --remote HOST PATH opens remote inputs with local drawing and Ollama. The full trajectory stays remote. Terminal fonts switch per session and restore on exit; no login font monitor is needed. See docs/MAC.md.");
    c.text("Launcher prompts: Enter accepts the bracketed default. Up recalls the suggested value or earlier input; Down moves forward through session history. Left/Right moves the cursor and Backspace deletes text. These controls apply to host, path and initial-group prompts before the viewer opens.");
    c.key("command_bar", "Open the bottom command bar. Enter runs a command; Esc returns to the molecule. Up/Down recalls session history; Tab completes command names; PgUp/PgDn scroll results.");
    c.text("Type help for every command name, help zoom (etc.) for syntax, or help all for the full reference. Long output shows its position: PgUp/PgDn scroll it (Mac: Fn+Up/Down); the mouse wheel scrolls over the command bar. Examples: color nucleotide; rotate y 30; select 'chainID B'; layer add site spheres 'resid 42'. Enter each command on its own line.");
    c.text("Natural language: enter ask and the request on the same line, e.g. ask highlight all ions within 5 Å of chain B, or ask hide the periodic box. Requires local Ollama and an installed model; default qwen3:4b. Proposed commands appear as plain text and in the bar for review: edit, then Enter to run or Esc to discard. Box visibility uses box on/off; pbc controls coordinate reconstruction. ask confirm off enables direct execution; ask confirm on restores review. ask mode on keeps input in natural language with an Ask > prompt until Esc or ask mode off. Reviewed commands remain literal. Ctrl+R in the command bar or ask retry requests another interpretation, always for review. Retry preserves applied changes; use undo or close the bar and press Ctrl+Z to revert them. ask cancel stops translation. See docs/NATURAL_LANGUAGE.md for setup and SSH forwarding.");
    c.text("Use --script PATH at launch or source PATH in the bar to run a command file. Files stop on the first error and wait for selections, frame changes and exports to finish. Earlier successful commands remain applied.");
    c.text("The command bar covers the commands listed by help; other launch options and menu controls are listed in docs/SCRIPTING.md under Coverage. Python scripts can control the running viewer through --control-socket PATH in a private directory. Install the Python client from python/ and see docs/SCRIPTING.md for its API. Paths are interpreted on the viewer's host.");
    c.heading("Shared menu controls");
    c.text("Right opens rows that lead to a submenu. Left/Right adjusts choices and sliders or moves the caret in text fields. Enter applies values and confirms actions. Esc returns one menu level.");
    c.text(crate::shortcuts::FORM_HINT);
    c.text("Lists: Ctrl+F fuzzy find; Ctrl+N new; Enter edit; Ctrl+D duplicate; Delete removes a layer");
    c.text("Ctrl+S save library/selected view; Ctrl+O open saved view; Ctrl+R reset");
    c.text("Ctrl+Q mesh Quality everywhere; Low/Medium/High appears in the status bar, independently of pixel resolution");
    c.text("Text: Left/Right caret; Ctrl+arrows words; Home/End start/end; Backspace/Delete erase; Ctrl+Backspace word; Shift+Backspace/Delete or Ctrl+U clear the whole field. Word deletion stops at punctuation and path separators (/ or backslash).");
    c.text("Tab completes expressions at the underlined caret. Up/Down changes fields; lists wrap. Numeric arrows adjust values until typing starts.");
    c.gap();
    c.text("Esc cancels an edit or closes its window. Ctrl+C asks Save latest backup and quit / Quit without saving / Cancel. Ctrl+X exits immediately without asking.");
    c.text("Ctrl+G opens this guide without losing the current editor. In the guide, Ctrl+F searches all sections.");

    c.heading("Viewer settings and export downloads");
    c.key("settings","Viewer settings: export folder, mouse, keyboard, silhouettes, flat colours, automatic backup and axis-widget position");
    c.text("D → Download folder requests setup from the local companion on your computer. For structures, use Ctrl+O with an RCSB/AlphaFold identifier.");
    c.text("The optional companion downloads completed exports and switches the terminal font temporarily. Configure it on the computer displaying the terminal.");
    c.text("Keyboard layout: English or Swiss German, remembered across sessions. This guide displays the active bindings, including --bind overrides.");
    c.gap();
    c.key(
        "close_help",
        "Close the guide (Esc in search clears the search first)",
    );
    c.key("quit", "Quit viewer from any window");
    c.text("Repository documentation: github.com/cyril-schroeder-ox/TrajCLI — README and docs/README.md");
    c.heading("All keyboard shortcuts");
    c.text("Complete reference. Viewport keys below follow the active layout and custom bindings. Shared menu/text controls retain their standard meanings. Uppercase means Shift+letter. D → Keyboard bindings edits/imports the viewport map.");
    for section in &crate::guide_reference::catalogue().shortcuts {
        c.gap();
        c.lines.push(Line::styled(
            section.title.clone(),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::UNDERLINED),
        ));
        c.gap();
        for entry in &section.entries {
            c.text(format!(
                "{}: {}",
                entry.binding(bindings),
                entry.description
            ));
        }
    }
    c.heading("All functionalities");
    c.text("Complete feature index. For step-by-step instructions choose a task topic from the guide overview; Ctrl+F searches both references and those topics.");
    for section in &crate::guide_reference::catalogue().features {
        c.gap();
        c.lines.push(Line::styled(
            section.title.clone(),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::UNDERLINED),
        ));
        c.gap();
        for entry in &section.entries {
            c.text(format!("{}: {}", entry.name, entry.description));
        }
    }
    c.lines
}
