//! User-editable action bindings. Parsing never executes shell commands.
use anyhow::{Context, Result, bail, ensure};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub struct KeyBindings {
    keys: HashMap<KeyCode, KeyCode>,
    labels: BTreeMap<String, String>,
}

fn defaults() -> Vec<(&'static str, &'static str, KeyCode)> {
    use KeyCode::*;
    vec![
        ("quit", "q", Char('q')),
        ("zoom_in", "y,+,=", Char('y')),
        ("zoom_out", "x,-", Char('x')),
        ("projection", "o", Char('o')),
        ("render", "m", Char('m')),
        ("representation", "v", Char('v')),
        ("fullhd", "M", Char('M')),
        ("palette", "C", Char('C')),
        ("colour", "c", Char('c')),
        ("play_pause", "p,space", Char(' ')),
        ("reverse", "R", Char('R')),
        ("play_forward", "F", Char('F')),
        ("loop", "L", Char('L')),
        ("previous_frame", "b,comma", Char('b')),
        ("next_frame", "n,.", Char('n')),
        ("seek", "t,:", Char('t')),
        ("slower", "1,<", Char('1')),
        ("faster", "2,>", Char('2')),
        ("stop_playback", "0", Char('0')),
        ("set_stride", "S", Char('S')),
        ("stride_down", "3", Char('3')),
        ("stride_up", "4", Char('4')),
        ("alignment", "A", Char('A')),
        ("rotate_left", "h,left", Left),
        ("rotate_right", "l,right", Right),
        ("rotate_up", "k,up", Up),
        ("rotate_down", "j,down", Down),
        ("roll_left", "u", Char('u')),
        ("roll_right", "i", Char('i')),
        ("auto_rotate_x", "X", Char('X')),
        ("auto_rotate_y", "Y", Char('Y')),
        ("auto_rotate_z", "Z", Char('Z')),
        ("stop_rotation", "z", Char('z')),
        ("reverse_rotate_x", "7", Char('7')),
        ("reverse_rotate_y", "8", Char('8')),
        ("reverse_rotate_z", "9", Char('9')),
        ("rotation_slower", "5", Char('5')),
        ("rotation_faster", "6", Char('6')),
        ("appearance", "E", Char('E')),
        ("materials", "K", Char('K')),
        ("views", "U", Char('U')),
        ("settings", "D", Char('D')),
        ("selection", "G", Char('G')),
        ("layers", "T", Char('T')),
        ("mouse", "Q", Char('Q')),
        ("record", "V", Char('V')),
        ("record_style", "W", Char('W')),
        ("hydrogens", "J", Char('J')),
        ("screenshot", "H", Char('H')),
        ("box", "B", Char('B')),
        ("center_fit", "O", Char('O')),
        ("follow_center", "P", Char('P')),
        ("pan_up", "w", Char('w')),
        ("pan_down", "s", Char('s')),
        ("pan_left", "a", Char('a')),
        ("pan_right", "d", Char('d')),
        ("reset", "r", Char('r')),
        ("previous_chain", "[", Char('[')),
        ("next_chain", "]", Char(']')),
        ("ligands", "g", Char('g')),
        ("interface", "f", Char('f')),
        ("interactions", "I", Char('I')),
        ("help", "?", Char('?')),
        ("close_help", "escape", Esc),
        ("back_ten", "pageup", PageUp),
        ("forward_ten", "pagedown", PageDown),
        ("first_frame", "home", Home),
        ("last_frame", "end", End),
    ]
}

fn parse_key(name: &str) -> Result<KeyCode> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Ok(KeyCode::Char(c));
    }
    Ok(match name.to_ascii_lowercase().as_str() {
        "space" => KeyCode::Char(' '),
        "comma" => KeyCode::Char(','),
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "escape" => KeyCode::Esc,
        _ => bail!(
            "Unknown key {name:?}; use a character or a named arrow/space/pageup/pagedown/home/end/escape"
        ),
    })
}

impl KeyBindings {
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .map(|p| p.join("proteinview/keys.json"))
    }

    pub fn load(path: Option<&Path>, overrides: &[String]) -> Result<Self> {
        let implicit = Self::default_path();
        let path = path.or_else(|| implicit.as_deref().filter(|p| p.is_file()));
        let mut config: BTreeMap<String, String> = if let Some(path) = path {
            serde_json::from_slice(
                &std::fs::read(path).with_context(|| format!("Read {}", path.display()))?,
            )
            .context("Keys file must be a JSON object of action: comma-separated keys")?
        } else {
            BTreeMap::new()
        };
        for item in overrides {
            let (action, keys) = item
                .split_once('=')
                .context("Use --bind action=key[,alias]")?;
            config.insert(action.into(), keys.into());
        }
        let defaults = defaults();
        for action in config.keys() {
            ensure!(
                defaults.iter().any(|(name, _, _)| name == action),
                "Unknown key action {action:?}"
            );
        }
        let mut keys = HashMap::new();
        let mut labels = BTreeMap::new();
        for (action, default, canonical) in defaults {
            let binding = config.get(action).map(String::as_str).unwrap_or(default);
            labels.insert(action.into(), binding.into());
            for name in binding.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let code = parse_key(name)?;
                ensure!(
                    keys.insert(code, canonical).is_none(),
                    "Key {name:?} is assigned twice; unbind its other action with an empty string"
                );
            }
        }
        Ok(Self { keys, labels })
    }

    pub fn translate(&self, mut key: KeyEvent) -> Option<KeyEvent> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Some(key);
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
        {
            return None;
        }
        // Terminals may report Shift as either an uppercase character or a modifier.
        let code = match key.code {
            KeyCode::Char(c)
                if key.modifiers.contains(KeyModifiers::SHIFT) && c.is_ascii_lowercase() =>
            {
                KeyCode::Char(c.to_ascii_uppercase())
            }
            other => other,
        };
        key.code = *self.keys.get(&code)?;
        key.modifiers = KeyModifiers::NONE;
        Some(key)
    }

    pub fn help_groups(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        use ratatui::{
            style::{Color, Modifier, Style},
            text::{Line, Span},
        };
        let groups: &[(&str, &[(&str, &str)])] = &[
            (
                "Playback",
                &[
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
                    ("seek", "Go to frame"),
                ],
            ),
            (
                "Trajectory speed and alignment",
                &[
                    ("slower", "Slower playback"),
                    ("faster", "Faster playback"),
                    ("stop_playback", "Speed 0 (stop)"),
                    ("set_stride", "Set frame stride"),
                    ("stride_down", "Halve stride"),
                    ("stride_up", "Double stride"),
                    ("alignment", "Toggle alignment"),
                ],
            ),
            (
                "Continuous rotation",
                &[
                    ("auto_rotate_x", "Forward X"),
                    ("auto_rotate_y", "Forward Y"),
                    ("auto_rotate_z", "Forward Z"),
                    ("reverse_rotate_x", "Reverse X"),
                    ("reverse_rotate_y", "Reverse Y"),
                    ("reverse_rotate_z", "Reverse Z"),
                    ("rotation_slower", "Slower rotation"),
                    ("rotation_faster", "Faster rotation"),
                    ("stop_rotation", "Stop all rotation"),
                ],
            ),
            (
                "Camera framing and orientation",
                &[
                    ("center_fit", "Centre + fit scene"),
                    ("follow_center", "Track geometry centre"),
                    (
                        "mouse",
                        "Mouse: left drag rotate, right drag pan, wheel zoom",
                    ),
                    ("reset", "Reset + fit view"),
                    ("zoom_in", "Zoom in"),
                    ("zoom_out", "Zoom out"),
                    ("projection", "Ortho/perspective"),
                    ("rotate_left", "Rotate left"),
                    ("rotate_right", "Rotate right"),
                    ("rotate_up", "Rotate up"),
                    ("rotate_down", "Rotate down"),
                    ("roll_left", "Roll left"),
                    ("roll_right", "Roll right"),
                    ("pan_left", "Pan left"),
                    ("pan_right", "Pan right"),
                    ("pan_up", "Pan up"),
                    ("pan_down", "Pan down"),
                ],
            ),
            (
                "Appearance",
                &[
                    ("appearance", "Colour picker"),
                    ("materials", "Materials"),
                    ("views", "Saved visualization versions"),
                    ("layers", "Representation layers"),
                    ("selection", "Species / atom selection"),
                    ("colour", "Colour scheme"),
                    ("palette", "Chain palette"),
                    ("representation", "Representation"),
                    ("hydrogens", "Show/hide H atoms"),
                    ("render", "Text renderer"),
                    ("fullhd", "FullHD graphics"),
                    ("ligands", "Ligands/ions"),
                    ("box", "Periodic cell box"),
                ],
            ),
            (
                "Chains and contacts",
                &[
                    ("previous_chain", "Previous chain"),
                    ("next_chain", "Next chain"),
                    ("interface", "Interface"),
                    ("interactions", "Interaction lines"),
                ],
            ),
            (
                "Recording and navigation",
                &[
                    ("record", "Start/stop recording"),
                    ("record_style", "Recording appearance"),
                    ("screenshot", "High-resolution PNG"),
                    ("settings", "Export/download settings"),
                    ("help", "Open/close help"),
                    ("close_help", "Close help"),
                    ("quit", "Quit viewer"),
                ],
            ),
        ];
        let columns = if width >= 120 {
            3
        } else if width >= 78 {
            2
        } else {
            1
        };
        let column_width = usize::from(width) / columns;
        let mut lines = Vec::new();
        for (heading, actions) in groups {
            if !lines.is_empty() {
                lines.push(Line::raw(""));
            }
            lines.push(Line::from(Span::styled(
                *heading,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )));
            for row in actions.chunks(columns) {
                let mut text = String::new();
                for (i, (action, title)) in row.iter().enumerate() {
                    let item = format!("{}: {}", self.label(action), title);
                    if i + 1 < row.len() {
                        text.push_str(&format!("{item:<column_width$}"));
                    } else {
                        text.push_str(&item);
                    }
                }
                lines.push(Line::raw(text));
            }
        }
        lines
    }

    pub fn label(&self, action: &str) -> &str {
        self.labels.get(action).map(String::as_str).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axis_rotation_bindings_accept_shift_and_custom_keys() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "{}").unwrap();
        let bindings = KeyBindings::load(Some(file.path()), &[]).unwrap();
        for (lower, upper) in [('x', 'X'), ('y', 'Y'), ('z', 'Z')] {
            for key in [
                KeyEvent::new(KeyCode::Char(lower), KeyModifiers::SHIFT),
                KeyEvent::new(KeyCode::Char(upper), KeyModifiers::NONE),
            ] {
                assert_eq!(bindings.translate(key).unwrap().code, KeyCode::Char(upper));
            }
        }
        let custom = KeyBindings::load(Some(file.path()), &["auto_rotate_x=e".into()]).unwrap();
        assert_eq!(
            custom
                .translate(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE))
                .unwrap()
                .code,
            KeyCode::Char('X')
        );
    }
    #[test]
    fn swiss_zoom_and_custom_bindings() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "{}").unwrap();
        let b = KeyBindings::load(Some(file.path()), &["zoom_in=e".into()]).unwrap();
        assert!(
            b.translate(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE))
                .is_none()
        );
        assert_eq!(
            b.translate(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE))
                .unwrap()
                .code,
            KeyCode::Char('y')
        );
        assert_eq!(
            b.translate(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::SHIFT))
                .unwrap()
                .code,
            KeyCode::Char('C')
        );
        assert!(KeyBindings::load(Some(file.path()), &["zoom_in=x".into()]).is_err());
        assert!(KeyBindings::load(Some(file.path()), &["typo=e".into()]).is_err());
    }
}
