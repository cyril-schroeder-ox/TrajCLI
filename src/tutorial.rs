//! Startup walkthrough. Its opt-out is host-local and independent of view files.
use crate::{keybindings::KeyBindings, shortcuts};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::path::{Path, PathBuf};

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Preference {
    #[serde(default)]
    dont_show_again: bool,
}
fn path() -> Option<PathBuf> {
    KeyBindings::default_path().map(|p| p.with_file_name("tutorial.json"))
}
fn read(path: &Path) -> anyhow::Result<Preference> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}
fn write(path: &Path, preference: &Preference) -> anyhow::Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Cannot locate tutorial preferences folder"))?;
    std::fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(&serde_json::to_vec_pretty(preference)?)?;
    file.write_all(b"\n")?;
    file.flush()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}
pub fn should_show() -> bool {
    path()
        .and_then(|p| read(&p).ok())
        .is_none_or(|p| !p.dont_show_again)
}
#[derive(Default)]
pub struct Tutorial {
    page: usize,
    scroll: u16,
    dont_show_again: bool,
    notice: String,
}
pub enum Action {
    Stay,
    Close,
    Guide,
}
impl Tutorial {
    pub fn new() -> Self {
        Self {
            dont_show_again: !should_show(),
            ..Default::default()
        }
    }
    pub fn handle(&mut self, key: KeyEvent) -> Action {
        if !shortcuts::plain(key) {
            return Action::Stay;
        }
        match key.code {
            KeyCode::Esc => return Action::Close,
            KeyCode::Char('g') | KeyCode::Char('G') => return Action::Guide,
            KeyCode::Char(' ') => {
                let next = Preference {
                    dont_show_again: !self.dont_show_again,
                };
                match path()
                    .ok_or_else(|| anyhow::anyhow!("Cannot locate tutorial preferences folder"))
                    .and_then(|p| write(&p, &next))
                {
                    Ok(()) => {
                        self.dont_show_again = next.dont_show_again;
                        self.notice = "Preference saved".into();
                    }
                    Err(error) => self.notice = format!("Could not remember this choice: {error}"),
                }
            }
            KeyCode::Enter if self.page + 1 == PAGES => return Action::Close,
            KeyCode::Enter | KeyCode::Right => {
                self.page = (self.page + 1).min(PAGES - 1);
                self.scroll = 0;
            }
            KeyCode::Left => {
                self.page = self.page.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Down => self.scroll = self.scroll.saturating_add(1),
            KeyCode::Up => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(5),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(5),
            KeyCode::Home => {
                self.page = 0;
                self.scroll = 0;
            }
            KeyCode::End => {
                self.page = PAGES - 1;
                self.scroll = 0;
            }
            _ => {}
        }
        Action::Stay
    }
    pub fn render(&mut self, frame: &mut Frame, bindings: &KeyBindings) {
        let area = frame.area();
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(
                " Welcome to TrajCLI — {}/{} ",
                self.page + 1,
                PAGES
            ))
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let footer_height = inner.height.min(5);
        let body = Rect::new(inner.x, inner.y, inner.width, inner.height - footer_height);
        let (title, lines) = page(self.page, bindings);
        let mut content = vec![
            Line::styled(title, Style::default().fg(Color::Cyan)),
            Line::raw(""),
        ];
        content.extend(lines.into_iter().map(Line::raw));
        let mut rows = Vec::new();
        if self.page == 0 {
            let logo = include_str!("../assets/header.txt");
            let width = logo.lines().map(|s| s.chars().count()).max().unwrap_or(0);
            let large = usize::from(body.width) >= width * 2;
            if usize::from(body.width) >= width && body.height >= 17 {
                for line in logo.lines() {
                    // Keep spaces intact: wrapping prose would collapse the lettering.
                    let line = format!("{line:<width$}");
                    let line = if large {
                        line.chars().flat_map(|c| [c, c]).collect::<String>()
                    } else {
                        line.to_string()
                    };
                    rows.push(Line::styled(line, Style::default().fg(Color::White)).centered());
                }
            } else {
                rows.push(Line::styled("TrajCLI", Style::default().fg(Color::White)).centered());
            }
            rows.push(Line::raw(""));
        }
        for line in content {
            let style = line.style;
            let mut row = String::new();
            for word in line.to_string().split_whitespace() {
                if !row.is_empty()
                    && Line::raw(format!("{row} {word}")).width() > usize::from(body.width)
                {
                    rows.push(Line::styled(std::mem::take(&mut row), style));
                }
                if !row.is_empty() {
                    row.push(' ');
                }
                for ch in word.chars() {
                    if !row.is_empty()
                        && Line::raw(format!("{row}{ch}")).width() > usize::from(body.width)
                    {
                        rows.push(Line::styled(std::mem::take(&mut row), style));
                    }
                    row.push(ch);
                }
            }
            rows.push(Line::styled(row, style));
        }
        let count = rows.len().saturating_sub(usize::from(body.height));
        self.scroll = self.scroll.min(count.min(u16::MAX as usize) as u16);
        frame.render_widget(Paragraph::new(rows).scroll((self.scroll, 0)), body);
        frame.render_widget(
            Paragraph::new(vec![
                Line::raw(format!(
                    "[{}] Don't show again (Space toggles and remembers)",
                    if self.dont_show_again { "x" } else { " " }
                )),
                Line::raw("Enter / Right: next · Left: back · Up/Down: scroll"),
                Line::raw("Esc: start viewing · G: full guide · Ctrl+T: reopen tutorial"),
                Line::raw(self.notice.clone()),
            ])
            .wrap(Wrap { trim: false }),
            Rect::new(inner.x, body.bottom(), inner.width, footer_height),
        );
    }
}
const PAGES: usize = 9;
fn page(index: usize, b: &KeyBindings) -> (&'static str, Vec<String>) {
    let key = |action: &str, description: &str| format!("{}: {description}", b.label(action));
    match index {
        0 => ("A quick tour",vec![
            "Use Enter to explore nine short pages, or Esc to start immediately. These shortcuts reflect your active keyboard layout and any custom bindings.".into(),
            "On Mac, run trajcli to choose Files on this Mac or Files over SSH. SSH mode draws locally while selected atoms and requested frames come from the remote trajectory; the full trajectory stays remote.".into(),
            "Launcher prompts: Enter accepts the bracketed default. Up recalls that value or earlier input; Down moves forward through history. Left/Right and Backspace edit the input.".into(),
            "Ctrl+O opens structures, trajectories and saved views. Supported inputs include PDB, mmCIF, GRO and simulation topologies with XTC, TRR or DCD trajectories.".into(),
            key("help","open the searchable guide from any window; Ctrl+F searches its shortcuts and features"),
            "You can choose Don't show again on any page. Reopen this tour with Ctrl+T from any window.".into()]),
        1 => ("Move around your molecule",vec![
            format!("{} / {}: rotate left / right", b.label("rotate_left"), b.label("rotate_right")),
            format!("{} / {}: rotate up / down", b.label("rotate_up"), b.label("rotate_down")),
            format!("{} / {}: roll left / right",b.label("roll_left"),b.label("roll_right")),
            format!("{} / {}: zoom in / out",b.label("zoom_in"),b.label("zoom_out")),
            format!("{}/{}/{}/{}: pan",b.label("pan_left"),b.label("pan_right"),b.label("pan_up"),b.label("pan_down")),
            key("center_fit","centre and fit all visible geometry"),key("reset","reset and fit the view"),
            key("mouse","mouse capture: left drag rotates, right/middle drag pans, wheel zooms; toggle off to select terminal text"),
            key("rotation_frame","choose screen or molecule rotation axes"),key("axes","show the XYZ orientation widget")]),
        2 => ("Choose a representation and colour",vec![
            key("representation","cycle Backbone, Tube, Cartoon, NewCartoon, Wireframe and Surface"),
            key("colour","cycle molecular colour properties"),key("appearance","pick chain, residue, element and property colours"),
            key("materials","choose or edit materials, opacity, glow and geometry sizes"),key("nucleotides","choose among eight DNA/RNA styles"),
            key("hydrogens","show/hide supplied hydrogens"),
            key("layers","combine styles: sugar SNFG symbols, filled sugar rings, lipid heads/tails, atomic views and surfaces; each style can have its own appearance"),
            format!("{}: flat colours · {}: silhouettes · Ctrl+Q: Low/Medium/High geometry quality",b.label("flat_colours"),b.label("silhouette"))]),
        3 => ("Select groups and combine styles",vec![
            key("selection","load/show/hide groups, create a named MDAnalysis selection, or add more species"),
            key("pick_mode","start selecting at the size shown; press again to cycle Chain → Residue → Side chain → Atom; bottom bar shows the mode"),
            key("pick","select atoms, side chains, residues or chains by mouse; set hover labels, colour picks, change their representation or save a group"),
            "Click / Enter: select or deselect an entity · Tab / Shift+Tab: next / previous entity while selecting. Yellow markers show selected atoms; cyan marks keyboard focus.".into(),
            key("pick_lock","keep accumulated picks and return to rotation; press again to resume adding picks at the same selection size"),
            "Esc: close the current menu first; in the main view, clear all picks and return to rotation. Saved groups and applied styles remain.".into(),
            "Try protein, nucleic or resname POPC. Sugars and Lipids presets appear when recognised residues are present. Tab completes expressions.".into(),
            key("layers","add a representation for a group or selection; Enter on Representation combines several styles"),
            "A visual layer styles already loaded atoms. Use the group menu to load additional atoms first. Loading a large solvent/lipid selection can take time.".into(),
            "Selections retain original topology identities. Recompute each frame is optional for spatial groups; frozen groups keep their membership.".into(),
            "Up/Down: navigate · Right: open submenus · Left/Right: change choices and checkboxes · Enter: apply · Ctrl+F: toggle search · Esc or the opening shortcut: return one level; letters remain text in input fields.".into()]),
        4 => ("Explore a trajectory",vec![
            key("play_pause","play or pause"),format!("{} / {}: previous / next frame",b.label("previous_frame"),b.label("next_frame")),
            key("seek","go to a one-based frame number"),format!("{} / {}: first / last frame",b.label("first_frame"),b.label("last_frame")),
            format!("{} / {}: slower / faster playback",b.label("slower"),b.label("faster")),
            format!("{} / {}: reverse / forward · {}: loop / once",b.label("reverse"),b.label("play_forward"),b.label("loop")),
            key("set_stride","choose the saved-frame playback stride"),key("alignment","toggle rigid alignment"),key("box","show/hide the periodic cell"),
            "Ctrl+O can append compatible trajectories in a reviewed order. Loading stride and playback stride are separate; PBC history includes skipped saved frames.".into()]),
        5 => ("Inspect contacts and animate",vec![
            key("interface","open interface/contact analysis"),key("interactions","show interaction categories"),
            "Distances use the valid periodic cell independently of whether the box is visible. Calculated contacts describe the current frame.".into(),
            format!("{}/{}/{}: continuous X/Y/Z spin · {}: stop",b.label("auto_rotate_x"),b.label("auto_rotate_y"),b.label("auto_rotate_z"),b.label("stop_rotation")),
            format!("{}/{}/{}: reverse spin · {}/{}: slower / faster",b.label("reverse_rotate_x"),b.label("reverse_rotate_y"),b.label("reverse_rotate_z"),b.label("rotation_slower"),b.label("rotation_faster")),
            "Spin also works on a paused trajectory. A full-turn recording makes a rotation loop.".into()]),
        6 => ("Save images, movies and coordinates",vec![
            key("screenshot","export a PNG at independent image dimensions, with optional transparency"),
            key("record","record a GIF, trajectory segment or full turn; MP4 needs optional FFmpeg"),
            "In the image-export window, Ctrl+Y opens coordinate export: PDB/GRO for one frame or XTC/TRR/DCD for a range and stride.".into(),
            "Export displayed-group membership or a custom selection in original topology order. Coordinates, box and time come from the source, before view alignment. Mapping sidecars preserve provenance.".into(),
            "Existing output files are protected. Exports run on the viewer host; a configured local companion can transfer completed files.".into()]),
        7 => ("Keep your work and personal settings",vec![
            key("views","save/load a complete view or apply its settings to the current data"),
            key("settings","configure keyboard layout/bindings, mouse, axes, backup and local download setup"),
            "Rolling autosave keeps one latest backup at your chosen interval. Saved views refer to original files; they do not contain the trajectory.".into(),
            key("quit","save/discard/cancel before quitting"),key("quit_immediate","exit immediately"),
            "The Mac launcher switches the Terminal tab font for the session and restores it on exit. Other terminal apps use their configured font. This tutorial does not install software or change settings.".into()]),
        _ => ("Ready to explore",vec![
            "Start with a structure, centre/fit it, choose a representation, then add groups or a trajectory as needed.".into(),
            key("command_bar","enter ordinary commands, or ask followed by a natural-language request on the same line, such as ask hide the periodic box; local Ollama is required for ask"),
            "Language requests show proposed commands for review. Edit them, then Enter applies them; Esc discards them. ask mode on keeps later input in natural language until Esc or ask mode off. Ctrl+R in the command bar retries the request. Enter undo, or close the bar and press Ctrl+Z, to revert an applied request.".into(),
            key("render","cycle text renderers; Braille is the SSH-safe default"),key("fullhd","use native pixel graphics when your terminal supports them"),
            "FineDots and Octant fonts are bundled with the tool. The optional terminal-font setup installs them on your local computer, including when viewing over SSH. Braille needs no extra font.".into(),
            key("help","return to the guide at any time; Ctrl+F finds shortcuts and complete feature references"),
            "Press Enter or Esc to start. The checkbox below controls whether this walkthrough appears next time.".into()]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_page_wordmark_is_white_aligned_and_absent_on_other_pages() {
        let logo = include_str!("../assets/header.txt");
        let width = logo.lines().map(|s| s.chars().count()).max().unwrap();
        let bindings = KeyBindings::for_layout(Default::default(), None, &[]).unwrap();
        for (columns, scale) in [(100, 2), (80, 1)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(columns, 30)).unwrap();
            let mut tour = Tutorial::default();
            terminal.draw(|f| tour.render(f, &bindings)).unwrap();
            // Ratatui centres odd-width text by subtracting the two half-widths.
            let left = 1 + (usize::from(columns) - 2) / 2 - width * scale / 2;
            for (y, line) in logo.lines().enumerate() {
                for (x, ch) in line.chars().enumerate() {
                    for offset in 0..scale {
                        let cell = &terminal.backend().buffer()
                            [((left + x * scale + offset) as u16, (y + 1) as u16)];
                        assert_eq!(
                            cell.symbol(),
                            ch.to_string(),
                            "columns={columns} scale={scale} x={x} y={y} offset={offset}"
                        );
                        if ch == '█' {
                            assert_eq!(cell.fg, Color::White);
                        }
                    }
                }
            }
            tour.page = 1;
            terminal.draw(|f| tour.render(f, &bindings)).unwrap();
            assert!(
                terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .all(|c| c.symbol() != "█")
            );
        }
    }
    #[test]
    fn opt_out_is_atomic_separate_and_reversible() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("tutorial.json");
        let keyboard = root.path().join("keyboard.json");
        std::fs::write(&keyboard, "original").unwrap();
        write(
            &file,
            &Preference {
                dont_show_again: true,
            },
        )
        .unwrap();
        assert!(read(&file).unwrap().dont_show_again);
        write(&file, &Preference::default()).unwrap();
        assert!(!read(&file).unwrap().dont_show_again);
        assert_eq!(std::fs::read_to_string(keyboard).unwrap(), "original");
    }
    #[test]
    fn tour_uses_active_bindings_and_visits_all_pages_without_touching_scene() {
        let b = KeyBindings::for_layout(
            crate::keybindings::KeyboardLayout::Swiss,
            None,
            &["zoom_in=F2".into()],
        )
        .unwrap();
        assert!(page(1, &b).1.join(" ").contains("F2"));
        assert!(page(1, &b).1.join(" ").contains("rotate left / right"));
        assert!(page(4, &b).1.join(" ").contains("comma / period"));
        let selection = page(3, &b).1.join(" ");
        assert!(selection.contains("Tab / Shift+Tab: next / previous"));
        assert!(selection.contains("clear all picks and return to rotation"));
        assert!(selection.contains("Saved groups and applied styles remain"));
        assert!(page(8, &b).1.join(" ").contains("bundled"));
        let mut tour = Tutorial::default();
        for i in 0..PAGES {
            assert_eq!(tour.page, i);
            assert!(!page(i, &b).1.is_empty());
            let action = tour.handle(KeyEvent::from(KeyCode::Enter));
            assert_eq!(matches!(action, Action::Close), i == PAGES - 1);
        }
    }
    #[test]
    fn tiny_and_large_terminals_render_without_panicking() {
        for (w, h) in [(1, 1), (20, 6), (80, 24), (160, 50)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            let bindings = KeyBindings::for_layout(Default::default(), None, &[]).unwrap();
            let mut tour = Tutorial::default();
            for i in 0..PAGES {
                tour.page = i;
                tour.scroll = u16::MAX;
                terminal.draw(|f| tour.render(f, &bindings)).unwrap();
            }
        }
    }
}
