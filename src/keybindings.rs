//! User-editable action bindings. Parsing never executes shell commands.
use anyhow::{Context, Result, bail, ensure};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    clap::ValueEnum,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardLayout {
    #[default]
    English,
    Swiss,
}

impl KeyboardLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Swiss => "Swiss German",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::English => Self::Swiss,
            Self::Swiss => Self::English,
        }
    }

    fn preference_path() -> Option<PathBuf> {
        KeyBindings::default_path().map(|p| p.with_file_name("keyboard.json"))
    }

    pub fn preferred() -> Result<Self> {
        let Some(path) = Self::preference_path().filter(|p| p.exists()) else {
            return Ok(Self::default());
        };
        Self::read_preference(&path)
    }

    fn read_preference(path: &Path) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)
            .with_context(|| format!("Read {}", path.display()))?;
        serde_json::from_value(
            value
                .get("layout")
                .cloned()
                .context("Missing keyboard layout")?,
        )
        .context("Keyboard layout must be english or swiss")
    }

    pub fn remember(self) -> Result<()> {
        let path = Self::preference_path().context("Cannot locate keyboard preferences folder")?;
        self.write_preference(&path)
    }

    fn write_preference(self, path: &Path) -> Result<()> {
        use std::io::Write;
        let parent = path.parent().context("Invalid keyboard preferences path")?;
        std::fs::create_dir_all(parent)?;
        let mut value = if path.exists() {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(path)?)?
        } else {
            serde_json::json!({})
        };
        value
            .as_object_mut()
            .context("Keyboard preferences must be a JSON object")?
            .insert("layout".into(), serde_json::to_value(self)?);
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec_pretty(&value)?)?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

pub struct KeyBindings {
    keys: HashMap<(KeyCode, KeyModifiers), KeyCode>,
    labels: BTreeMap<String, String>,
}

fn defaults(layout: KeyboardLayout) -> Vec<(&'static str, &'static str, KeyCode)> {
    use KeyCode::*;
    let swiss = layout == KeyboardLayout::Swiss;
    vec![
        ("quit", "Ctrl+C", Char('q')),
        ("zoom_in", if swiss { "y" } else { "+" }, Char('y')),
        ("zoom_out", if swiss { "x" } else { "-" }, Char('x')),
        ("projection", "o", Char('o')),
        ("render", "m", Char('m')),
        ("representation", "v", Char('v')),
        ("fullhd", "Ctrl+P", Char('M')),
        ("palette", "C", Char('C')),
        ("colour", "c", Char('c')),
        ("silhouette", "b", Char('e')),
        ("flat_colours", "U", Char('N')),
        ("play_pause", "space", Char(' ')),
        ("reverse", "R", Char('R')),
        ("play_forward", "F", Char('F')),
        ("loop", "Ctrl+L", Char('L')),
        ("previous_frame", "comma", Char('b')),
        ("next_frame", ".", Char('n')),
        ("seek", "t", Char('t')),
        ("slower", "1", Char('1')),
        ("faster", "2", Char('2')),
        ("stop_playback", "0", Char('0')),
        ("set_stride", "Ctrl+T", Char('S')),
        ("stride_down", "3", Char('3')),
        ("stride_up", "4", Char('4')),
        ("alignment", "A", Char('A')),
        ("rotate_left", "left", Left),
        ("rotate_right", "right", Right),
        ("rotate_up", "up", Up),
        ("rotate_down", "down", Down),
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
        ("materials", "M", Char('K')),
        ("views", "S", Char('U')),
        ("settings", "D", Char('D')),
        ("selection", "G", Char('G')),
        ("layers", "L", Char('T')),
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
        ("reset", "Ctrl+R", Char('r')),
        ("previous_chain", if swiss { "j" } else { "[" }, Char('[')),
        ("next_chain", if swiss { "k" } else { "]" }, Char(']')),
        ("ligands", "g", Char('g')),
        ("interface", "f", Char('f')),
        ("interactions", "I", Char('I')),
        ("help", "Ctrl+G", Char('?')),
        ("close_help", "escape", Esc),
        ("back_ten", "pageup", PageUp),
        ("forward_ten", "pagedown", PageDown),
        ("first_frame", "home", Home),
        ("last_frame", "end", End),
    ]
}

fn parse_key(name: &str) -> Result<(KeyCode, KeyModifiers)> {
    let (name, modifiers) = if name
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ctrl+"))
    {
        (&name[5..], KeyModifiers::CONTROL)
    } else {
        (name, KeyModifiers::NONE)
    };
    let code = match parse_code(name)? {
        KeyCode::Char(c) if modifiers == KeyModifiers::CONTROL => {
            KeyCode::Char(c.to_ascii_lowercase())
        }
        other => other,
    };
    // Ctrl+I/M/H are indistinguishable from Tab/Enter/Backspace on SSH terminals.
    ensure!(
        !(modifiers == KeyModifiers::CONTROL
            && matches!(code, KeyCode::Char('i' | 'm' | 'h' | 'q'))),
        "Ctrl+I/M/H are terminal aliases; Ctrl+Q is reserved for mesh quality"
    );
    Ok((code, modifiers))
}

fn parse_code(name: &str) -> Result<KeyCode> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Ok(KeyCode::Char(c));
    }
    if let Some(number) = name.strip_prefix('F').or_else(|| name.strip_prefix('f'))
        && let Ok(number) = number.parse::<u8>()
        && (1..=12).contains(&number)
    {
        return Ok(KeyCode::F(number));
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
            "Unknown key {name:?}; use a character, Ctrl+letter, F1-F12, or a named navigation key"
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

    #[cfg(test)]
    pub fn load(path: Option<&Path>, overrides: &[String]) -> Result<Self> {
        Self::for_layout(KeyboardLayout::English, path, overrides)
    }

    pub fn for_layout(
        layout: KeyboardLayout,
        path: Option<&Path>,
        overrides: &[String],
    ) -> Result<Self> {
        let implicit = Self::default_path();
        let path = path.or_else(|| implicit.as_deref().filter(|p| p.is_file()));
        let mut config: BTreeMap<String, String> = if let Some(path) = path {
            serde_json::from_slice(
                &std::fs::read(path).with_context(|| format!("Read {}", path.display()))?,
            )
            .context("Keys file must be a JSON object of action: key")?
        } else {
            BTreeMap::new()
        };
        for item in overrides {
            let (action, keys) = item.split_once('=').context("Use --bind action=key")?;
            config.insert(action.into(), keys.into());
        }
        let defaults = defaults(layout);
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
            ensure!(
                binding.split(',').filter(|s| !s.trim().is_empty()).count() <= 1,
                "Action {action:?} accepts one key; use comma for the comma key"
            );
            labels.insert(action.into(), binding.into());
            for name in binding.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let code = parse_key(name)?;
                ensure!(
                    code != (KeyCode::Char('c'), KeyModifiers::CONTROL) || action == "quit",
                    "Ctrl+C is reserved for quitting"
                );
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
            .intersects(KeyModifiers::ALT | KeyModifiers::SUPER)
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
        let modifiers = key.modifiers & KeyModifiers::CONTROL;
        key.code = *self.keys.get(&(code, modifiers))?;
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
                    ("materials", "Materials / atom radius / bond width"),
                    ("views", "Saved visualization versions"),
                    ("layers", "Representation layers"),
                    ("selection", "Species / atom selection"),
                    ("colour", "Colour scheme"),
                    ("silhouette", "Borders / silhouettes"),
                    ("flat_colours", "Unlit / flat colours"),
                    ("palette", "Chain palette"),
                    (
                        "representation",
                        "Representation: Tube / Cartoon / NewCartoon",
                    ),
                    ("hydrogens", "Show/hide H atoms"),
                    ("render", "Text renderer: Braille / FineDots"),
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
                    ("record", "Recording / seamless full turn"),
                    ("record_style", "Recording appearance"),
                    ("screenshot", "High-resolution PNG"),
                    (
                        "settings",
                        "Settings: flat colours / silhouettes / backup / keyboard",
                    ),
                    ("help", "Open help"),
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
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            "Shared menu controls",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ));
        for hint in [
            crate::shortcuts::FORM_HINT,
            "Lists: Ctrl+N new; Enter edit; Ctrl+D duplicate",
            "Guide: Ctrl+F find (fuzzy); Enter browse results; Esc clear search",
            "Ctrl+S save library/selected view; Ctrl+O open saved view; Ctrl+R reset",
            "Ctrl+Q mesh Quality everywhere; Tab complete expressions; Ctrl+U clear text",
            "Space toggle visibility/check boxes; c/v copy/paste colour or material",
            "E colours: Enter opens RGB sliders / 2D HSV map / searchable named palette",
            "E Colour map: Enter browses Matplotlib maps; type to find; Enter applies",
            "Picker: arrows select/adjust; Shift larger steps; Enter on map edits S/V",
        ] {
            lines.push(Line::raw(hint));
        }
        lines.push(Line::raw(format!(
            "{} help; Esc back/close; Ctrl+C quit from any window",
            self.label("help")
        )));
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
    fn layouts_have_no_function_keys_or_aliases_and_keep_shared_chords() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "{}").unwrap();
        for layout in [KeyboardLayout::English, KeyboardLayout::Swiss] {
            let bindings = KeyBindings::for_layout(layout, Some(file.path()), &[]).unwrap();
            assert!(
                bindings
                    .keys
                    .keys()
                    .all(|(code, _)| !matches!(code, KeyCode::F(_)))
            );
            assert_eq!(bindings.keys.len(), defaults(layout).len());
            for (chord, canonical) in [('g', '?'), ('p', 'M')] {
                assert_eq!(
                    bindings
                        .translate(KeyEvent::new(KeyCode::Char(chord), KeyModifiers::CONTROL))
                        .unwrap()
                        .code,
                    KeyCode::Char(canonical)
                );
            }
            let (previous, next, zoom_in, zoom_out, removed) = match layout {
                KeyboardLayout::English => ('[', ']', '+', '-', "jkyx"),
                KeyboardLayout::Swiss => ('j', 'k', 'y', 'x', "[]+-"),
            };
            for (actual, expected) in [
                ('b', 'e'),
                ('U', 'N'),
                (',', 'b'),
                ('S', 'U'),
                (previous, '['),
                (next, ']'),
                (zoom_in, 'y'),
                (zoom_out, 'x'),
            ] {
                assert_eq!(
                    bindings
                        .translate(KeyEvent::new(KeyCode::Char(actual), KeyModifiers::NONE))
                        .unwrap()
                        .code,
                    KeyCode::Char(expected)
                );
            }
            for actual in removed.chars() {
                assert!(
                    bindings
                        .translate(KeyEvent::new(KeyCode::Char(actual), KeyModifiers::NONE))
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn keyboard_preference_roundtrips_and_keeps_unknown_settings() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences/keyboard.json");
        KeyboardLayout::Swiss.write_preference(&path).unwrap();
        assert_eq!(
            KeyboardLayout::read_preference(&path).unwrap(),
            KeyboardLayout::Swiss
        );
        std::fs::write(&path, r#"{"layout":"swiss","future_setting":42}"#).unwrap();
        KeyboardLayout::English.write_preference(&path).unwrap();
        assert_eq!(
            KeyboardLayout::read_preference(&path).unwrap(),
            KeyboardLayout::English
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).unwrap()["future_setting"],
            42
        );
        std::fs::write(&path, r#"{"layout":"typo"}"#).unwrap();
        assert!(KeyboardLayout::read_preference(&path).is_err());
    }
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
    fn defaults_have_one_key_per_action_and_distinguish_control_chords() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "{}").unwrap();
        let bindings = KeyBindings::load(Some(file.path()), &[]).unwrap();
        for (_, binding, _) in defaults(KeyboardLayout::English) {
            assert!(!binding.contains(','), "{binding}");
        }
        for (actual, modifiers, canonical) in [
            ('M', KeyModifiers::NONE, 'K'),
            ('L', KeyModifiers::NONE, 'T'),
            ('S', KeyModifiers::NONE, 'U'),
            ('l', KeyModifiers::CONTROL, 'L'),
            ('t', KeyModifiers::CONTROL, 'S'),
            ('r', KeyModifiers::CONTROL, 'r'),
        ] {
            assert_eq!(
                bindings
                    .translate(KeyEvent::new(KeyCode::Char(actual), modifiers))
                    .unwrap()
                    .code,
                KeyCode::Char(canonical)
            );
        }
        for removed in "KT?np:yxhjklr".chars() {
            assert!(
                bindings
                    .translate(KeyEvent::new(KeyCode::Char(removed), KeyModifiers::NONE))
                    .is_none(),
                "{removed}"
            );
        }
        for binding in ["zoom_in=Ctrl+Q", "zoom_in=Ctrl+M", "zoom_in=🎨🎨"] {
            assert!(KeyBindings::load(Some(file.path()), &[binding.into()]).is_err());
        }
    }
    #[test]
    fn custom_bindings_replace_defaults_and_reject_conflicts() {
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
        assert!(KeyBindings::load(Some(file.path()), &["zoom_in=-".into()]).is_err());
        assert!(KeyBindings::load(Some(file.path()), &["typo=e".into()]).is_err());
    }
}
