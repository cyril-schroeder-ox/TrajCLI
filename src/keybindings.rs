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

#[derive(Clone)]
pub struct KeyBindings {
    keys: HashMap<(KeyCode, KeyModifiers), KeyCode>,
    labels: BTreeMap<String, String>,
}

pub struct Hints {
    pub full: String,
    pub medium: String,
    pub record: String,
    pub tiny: String,
    pub compact: String,
}

fn defaults(layout: KeyboardLayout) -> Vec<(&'static str, &'static str, KeyCode)> {
    use KeyCode::*;
    let swiss = layout == KeyboardLayout::Swiss;
    vec![
        ("quit", "Ctrl+C", Char('q')),
        ("command_bar", "/", Char('/')),
        ("undo", "Ctrl+Z", Char('↶')),
        ("redo", "Ctrl+Y", Char('↷')),
        ("quit_immediate", "Ctrl+X", Char('!')),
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
        ("next_frame", "period", Char('n')),
        ("seek", "t", Char('t')),
        ("slower", "1", Char('1')),
        ("faster", "2", Char('2')),
        ("stop_playback", "0", Char('0')),
        ("set_stride", "Ctrl+K", Char('S')),
        ("stride_down", "3", Char('3')),
        ("stride_up", "4", Char('4')),
        ("alignment", "A", Char('A')),
        ("rotate_left", "left", Left),
        ("rotate_right", "right", Right),
        ("rotate_up", "up", Up),
        ("rotate_down", "down", Down),
        ("roll_left", "Shift+Left", Char('u')),
        ("roll_right", "Shift+Right", Char('i')),
        ("axes", "Ctrl+A", Char('@')),
        ("hide_text", "h", Char('h')),
        ("rotation_frame", "Ctrl+B", Char('§')),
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
        ("nucleotides", "N", Char('~')),
        ("views", "S", Char('U')),
        ("settings", "D", Char('D')),
        ("selection", "G", Char('G')),
        ("layers", "L", Char('T')),
        ("mouse", "Q", Char('Q')),
        ("pick", "Ctrl+E", Char('‡')),
        ("pick_mode", "p", Char('¶')),
        ("pick_lock", "k", Char('κ')),
        ("record", "V", Char('V')),
        ("record_style", "W", Char('W')),
        ("hydrogens", "J", Char('J')),
        ("screenshot", "H", Char('H')),
        ("box", "B", Char('B')),
        ("periodic_images", "Ctrl+W", Char('¤')),
        ("center_fit", "O", Char('O')),
        ("follow_center", "P", Char('P')),
        ("pan_up", "w", Char('w')),
        ("pan_down", "s", Char('s')),
        ("pan_left", "a", Char('a')),
        ("pan_right", "d", Char('d')),
        ("reset", "Ctrl+R", Char('r')),
        (
            "previous_chain",
            if swiss { "Ctrl+Left" } else { "[" },
            Char('['),
        ),
        (
            "next_chain",
            if swiss { "Ctrl+Right" } else { "]" },
            Char(']'),
        ),
        ("ligands", "g", Char('g')),
        ("interface", "f", Char('f')),
        ("interactions", "I", Char('I')),
        ("help", "Ctrl+G", Char('?')),
        ("tutorial", "Ctrl+T", Char('†')),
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
    } else if name
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("shift+"))
    {
        (&name[6..], KeyModifiers::SHIFT)
    } else {
        (name, KeyModifiers::NONE)
    };
    let code = match parse_code(name)? {
        KeyCode::Char(c) if modifiers == KeyModifiers::CONTROL => {
            KeyCode::Char(c.to_ascii_lowercase())
        }
        other => other,
    };
    ensure!(
        modifiers != KeyModifiers::SHIFT || !matches!(code, KeyCode::Char(_)),
        "Use uppercase for Shift+letter; Shift+navigation keys use the Shift+ prefix"
    );
    // Ctrl+I/M/H are indistinguishable from Tab/Enter/Backspace on SSH terminals.
    ensure!(
        !(modifiers == KeyModifiers::CONTROL
            && matches!(code, KeyCode::Char('i' | 'm' | 'h' | 'j' | 'q'))),
        "Ctrl+I/M/H/J are terminal aliases; Ctrl+Q is reserved for mesh quality"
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
        "period" => KeyCode::Char('.'),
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
        (std::env::var_os("XDG_CONFIG_HOME").is_some() || std::env::var_os("HOME").is_some())
            .then(|| crate::branding::directory("XDG_CONFIG_HOME", ".config").join("keys.json"))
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
            Self::read_map(path)?
        } else {
            BTreeMap::new()
        };
        for item in overrides {
            let (action, keys) = item.split_once('=').context("Use --bind action=key")?;
            config.insert(action.into(), keys.into());
        }
        Self::from_map(layout, config)
    }
    pub fn from_map(layout: KeyboardLayout, mut config: BTreeMap<String, String>) -> Result<Self> {
        // Older files had a second pitch pair. Migrate it to the single pitch
        // action; a complete old default map retains its existing arrow pair.
        for (old, new, default) in [
            ("roll_forward", "rotate_up", "j"),
            ("roll_backward", "rotate_down", "k"),
        ] {
            if let Some(binding) = config.remove(old) {
                ensure!(
                    !config.contains_key(new) || binding == default,
                    "Both {old} and {new} are customised; keep only {new}"
                );
                config.entry(new.into()).or_insert(binding);
            }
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
        let mut owners = HashMap::new();
        for (action, default, canonical) in defaults {
            let binding = config.get(action).map(String::as_str).unwrap_or(default);
            ensure!(
                !Self::shared(action) || parse_key(binding).ok() == parse_key(default).ok(),
                "{action} is a shared control and stays {default}"
            );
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
                    !matches!(
                        code,
                        (
                            KeyCode::Char('f' | 'o' | 'n' | 'd' | 's' | 'u' | 'y'),
                            KeyModifiers::CONTROL
                        )
                    ) || action == "redo",
                    "Ctrl+F/O/N/D/S/U/Y are reserved for shared menu and text commands"
                );
                if let Some(previous) = owners.insert(code, action) {
                    bail!(
                        "Key {name:?} is already assigned to {previous}; unbind that action first"
                    );
                }
                keys.insert(code, canonical);
            }
        }
        Ok(Self { keys, labels })
    }

    pub fn shared(action: &str) -> bool {
        matches!(
            action,
            "quit" | "quit_immediate" | "help" | "tutorial" | "close_help" | "undo" | "redo"
        )
    }
    pub fn read_map(path: &Path) -> Result<BTreeMap<String, String>> {
        use std::io::Read;
        let file = std::fs::File::open(path).with_context(|| format!("Read {}", path.display()))?;
        let mut bytes = Vec::new();
        file.take(65537).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 65536, "Bindings file exceeds 64 KiB");
        let mut map: BTreeMap<String, String> = serde_json::from_slice(&bytes)
            .context("Keys file must be a JSON object of action: key")?;
        // Complete maps exported before 0.8.24 used Ctrl+T for stride. Preserve
        // their defaults on import, without rewriting the user's source file.
        if !map.contains_key("tutorial")
            && map
                .get("set_stride")
                .is_some_and(|s| s.eq_ignore_ascii_case("Ctrl+T"))
        {
            ensure!(
                !map.iter()
                    .any(|(a, k)| a != "set_stride" && k.eq_ignore_ascii_case("Ctrl+K")),
                "Legacy stride shortcut conflicts with customised Ctrl+K; choose another stride key"
            );
            map.insert("set_stride".into(), "Ctrl+K".into());
        }
        Ok(map)
    }
    pub fn overrides(&self, layout: KeyboardLayout) -> BTreeMap<String, String> {
        defaults(layout)
            .into_iter()
            .filter_map(|(a, k, _)| {
                let actual = self.label(a);
                (actual != k).then(|| (a.to_owned(), actual.to_owned()))
            })
            .collect()
    }
    pub fn write_map(
        &self,
        path: &Path,
        layout: KeyboardLayout,
        complete: bool,
        replace: bool,
    ) -> Result<()> {
        let data = if complete {
            self.labels.clone()
        } else {
            self.overrides(layout)
        };
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)?;
        let file = tempfile::NamedTempFile::new_in(parent)?;
        std::fs::write(file.path(), serde_json::to_vec_pretty(&data)?)?;
        file.as_file().sync_all()?;
        if replace {
            file.persist(path)
        } else {
            file.persist_noclobber(path)
        }
        .map_err(|e| e.error)
        .context("Save key bindings")?;
        Ok(())
    }
    pub fn mapping(&self) -> &BTreeMap<String, String> {
        &self.labels
    }
    pub fn action_names() -> Vec<&'static str> {
        defaults(KeyboardLayout::English)
            .into_iter()
            .map(|(name, _, _)| name)
            .collect()
    }
    pub fn history_label(&self, key: KeyEvent) -> String {
        self.translate(key)
            .and_then(|k| {
                defaults(KeyboardLayout::English)
                    .into_iter()
                    .find(|(_, _, code)| *code == k.code)
            })
            .map_or_else(
                || "menu setting".into(),
                |(name, _, _)| name.replace('_', " "),
            )
    }
    pub fn hints(&self) -> Hints {
        let control_hints = format!(
            "Ctrl+O:open {}/{}/{}:spin {}/{}/{}:reverse {}:stop {}:colours {}:borders {}:flat {}:select {}:layers {}:materials {}:views {}:PNG {}:record {}:settings {}:box {}:fit {}:centre {}:play {}:seek {}:stride {}:mouse {}:hide text {}:commands {}:help {}:quit",
            self.label("auto_rotate_x"),
            self.label("auto_rotate_y"),
            self.label("auto_rotate_z"),
            self.label("reverse_rotate_x"),
            self.label("reverse_rotate_y"),
            self.label("reverse_rotate_z"),
            self.label("stop_rotation"),
            self.label("appearance"),
            self.label("silhouette"),
            self.label("flat_colours"),
            self.label("selection"),
            self.label("layers"),
            self.label("materials"),
            self.label("views"),
            self.label("screenshot"),
            self.label("record"),
            self.label("settings"),
            self.label("box"),
            self.label("center_fit"),
            self.label("follow_center"),
            self.label("play_pause"),
            self.label("seek"),
            self.label("set_stride"),
            self.label("mouse"),
            self.label("hide_text"),
            self.label("command_bar"),
            self.label("help"),
            self.label("quit")
        );
        let medium_hints = format!(
            "Ctrl+O:open {}:select {}:layers {}:materials {}:rotation {}:views {}:PNG {}:record {}:borders {}:flat {}:mouse {}:hide text {}:commands {}:help {}:quit",
            self.label("selection"),
            self.label("layers"),
            self.label("materials"),
            self.label("rotation_frame"),
            self.label("views"),
            self.label("screenshot"),
            self.label("record"),
            self.label("silhouette"),
            self.label("flat_colours"),
            self.label("mouse"),
            self.label("hide_text"),
            self.label("command_bar"),
            self.label("help"),
            self.label("quit")
        );
        let record_hints = format!(
            "{}: record/stop  Esc: discard/close  {}: colours  {}: help",
            self.label("record"),
            self.label("appearance"),
            self.label("help")
        );

        let tiny_hints = format!(
            "{}:quit Ctrl+O:open {}:help",
            self.label("quit"),
            self.label("help")
        );
        let compact_hints = format!(
            "Ctrl+O:open {}:play  {}:exports  {}:hide text  {}:commands  {}:help  {}:quit",
            self.label("play_pause"),
            self.label("settings"),
            self.label("hide_text"),
            self.label("command_bar"),
            self.label("help"),
            self.label("quit")
        );
        Hints {
            full: control_hints,
            medium: medium_hints,
            record: record_hints,
            tiny: tiny_hints,
            compact: compact_hints,
        }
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
        let modifiers = key.modifiers
            & if matches!(code, KeyCode::Char(_)) {
                KeyModifiers::CONTROL
            } else {
                KeyModifiers::CONTROL | KeyModifiers::SHIFT
            };
        key.code = *self.keys.get(&(code, modifiers))?;
        key.modifiers = KeyModifiers::NONE;
        Some(key)
    }

    pub fn help_groups(&self, width: u16) -> Vec<ratatui::text::Line<'static>> {
        crate::guide_content::lines(self, width)
    }

    pub fn label(&self, action: &str) -> &str {
        self.labels.get(action).map(String::as_str).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_import_export_roundtrips_and_conflicts_are_rejected_without_writing() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("keys.json");
        let mut map = BTreeMap::new();
        map.insert("zoom_in".into(), "e".into());
        let bindings = KeyBindings::from_map(KeyboardLayout::Swiss, map).unwrap();
        bindings
            .write_map(&path, KeyboardLayout::Swiss, true, false)
            .unwrap();
        let data = std::fs::read(&path).unwrap();
        assert!(
            bindings
                .write_map(&path, KeyboardLayout::Swiss, true, false)
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), data);
        let read = KeyBindings::read_map(&path).unwrap();
        assert_eq!(
            KeyBindings::from_map(KeyboardLayout::English, read)
                .unwrap()
                .label("zoom_in"),
            "e"
        );
        for (action, key) in [
            ("zoom_in", "x"),
            ("help", "F1"),
            ("zoom_in", "Ctrl+O"),
            ("zoom_in", "Ctrl+F"),
            ("quit", ""),
        ] {
            let mut map = bindings.overrides(KeyboardLayout::Swiss);
            map.insert(action.into(), key.into());
            assert!(KeyBindings::from_map(KeyboardLayout::Swiss, map).is_err());
        }
        assert_eq!(std::fs::read(&path).unwrap(), data);
        std::fs::write(&path, vec![b' '; 65537]).unwrap();
        assert!(KeyBindings::read_map(&path).is_err());
    }
    #[test]
    fn complete_shortcut_reference_covers_every_action_and_both_default_layouts() {
        let entries = crate::guide_reference::catalogue()
            .shortcuts
            .iter()
            .flat_map(|s| &s.entries)
            .filter(|e| e.action.is_some())
            .collect::<Vec<_>>();
        for layout in [KeyboardLayout::English, KeyboardLayout::Swiss] {
            let expected = defaults(layout)
                .into_iter()
                .map(|(a, k, _)| (a, k))
                .collect::<BTreeMap<_, _>>();
            let listed = entries
                .iter()
                .map(|e| {
                    (
                        e.action.as_deref().unwrap(),
                        if layout == KeyboardLayout::Swiss {
                            e.swiss.as_deref().unwrap_or(&e.key)
                        } else {
                            &e.key
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>();
            assert_eq!(entries.len(), listed.len());
            assert_eq!(listed, expected);
        }
    }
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
            let (zoom_in, zoom_out, removed) = match layout {
                KeyboardLayout::English => ('+', '-', "yx"),
                KeyboardLayout::Swiss => ('y', 'x', "[]+-"),
            };
            for (actual, expected) in [
                ('b', 'e'),
                ('U', 'N'),
                (',', 'b'),
                ('S', 'U'),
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
            for (physical, canonical) in [(KeyCode::Left, 'u'), (KeyCode::Right, 'i')] {
                assert_eq!(
                    bindings
                        .translate(KeyEvent::new(physical, KeyModifiers::SHIFT))
                        .unwrap()
                        .code,
                    KeyCode::Char(canonical)
                );
            }
            for old in ['u', 'i', 'j'] {
                assert!(
                    bindings
                        .translate(KeyEvent::new(KeyCode::Char(old), KeyModifiers::NONE))
                        .is_none()
                );
            }
            assert_eq!(
                bindings
                    .translate(KeyEvent::from(KeyCode::Char('k')))
                    .unwrap()
                    .code,
                KeyCode::Char('κ')
            );
            let (previous, next, modifiers) = if layout == KeyboardLayout::Swiss {
                (KeyCode::Left, KeyCode::Right, KeyModifiers::CONTROL)
            } else {
                (KeyCode::Char('['), KeyCode::Char(']'), KeyModifiers::NONE)
            };
            for (code, canonical) in [(previous, '['), (next, ']')] {
                assert_eq!(
                    bindings
                        .translate(KeyEvent::new(code, modifiers))
                        .unwrap()
                        .code,
                    KeyCode::Char(canonical)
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
    fn legacy_stride_map_migrates_without_stealing_tutorial_or_shared_controls() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), r#"{"set_stride":"Ctrl+T"}"#).unwrap();
        let map = KeyBindings::read_map(file.path()).unwrap();
        let b = KeyBindings::from_map(KeyboardLayout::English, map).unwrap();
        assert_eq!(b.label("tutorial"), "Ctrl+T");
        assert_eq!(b.label("set_stride"), "Ctrl+K");
        assert_eq!(
            std::fs::read_to_string(file.path()).unwrap(),
            r#"{"set_stride":"Ctrl+T"}"#
        );
        for key in [
            "Ctrl+F", "Ctrl+O", "Ctrl+N", "Ctrl+D", "Ctrl+S", "Ctrl+U", "Ctrl+Y", "Ctrl+J",
        ] {
            assert!(
                KeyBindings::for_layout(KeyboardLayout::English, None, &[format!("zoom_in={key}")])
                    .is_err(),
                "{key}"
            );
        }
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
            ('p', KeyModifiers::NONE, '¶'),
            ('k', KeyModifiers::NONE, 'κ'),
            ('L', KeyModifiers::NONE, 'T'),
            ('S', KeyModifiers::NONE, 'U'),
            ('l', KeyModifiers::CONTROL, 'L'),
            ('k', KeyModifiers::CONTROL, 'S'),
            ('t', KeyModifiers::CONTROL, '†'),
            ('r', KeyModifiers::CONTROL, 'r'),
            ('h', KeyModifiers::NONE, 'h'),
        ] {
            assert_eq!(
                bindings
                    .translate(KeyEvent::new(KeyCode::Char(actual), modifiers))
                    .unwrap()
                    .code,
                KeyCode::Char(canonical)
            );
        }
        for removed in "KT?n:yxlr".chars() {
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
