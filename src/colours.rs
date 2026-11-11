//! Compact, dependency-free Matplotlib tables and standard named colours.
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
#[path = "colours_data.rs"]
mod data;
struct Entry {
    name: &'static str,
    offset: usize,
    len: usize,
    qualitative: bool,
    reversed: bool,
}
pub struct Named {
    pub name: &'static str,
    pub rgb: [u8; 3],
}
pub use data::NAMED;
const RGB: &[u8] = include_bytes!("../assets/colours/matplotlib.rgb");
const COMMON: &[&str] = &[
    "black", "white", "gray", "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink",
    "brown", "teal", "navy", "gold", "silver",
];

/// Validated table identity; saved as a name so registry ordering may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Map(usize);
impl Map {
    pub fn find(name: &str) -> Option<Self> {
        data::MAPS
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name))
            .map(Self)
    }
    pub fn name(self) -> &'static str {
        data::MAPS[self.0].name
    }
    pub fn key(self) -> u64 {
        self.0 as u64 + 1
    }
    pub fn sample(self, value: f64) -> [u8; 3] {
        let e = &data::MAPS[self.0];
        self.at(((value.clamp(0.0, 1.0) * e.len as f64) as usize).min(e.len - 1))
    }
    fn at(self, index: usize) -> [u8; 3] {
        let e = &data::MAPS[self.0];
        let i = if e.reversed { e.len - 1 - index } else { index };
        let start = e.offset + i * 3;
        [RGB[start], RGB[start + 1], RGB[start + 2]]
    }
    pub fn category(self, index: usize, palette: usize) -> [u8; 3] {
        let e = &data::MAPS[self.0];
        if e.qualitative {
            self.at((index % e.len + palette % e.len) % e.len)
        } else {
            self.sample(((index % 7 + palette % 7) % 7) as f64 / 6.0)
        }
    }
}
impl Serialize for Map {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}
impl<'de> Deserialize<'de> for Map {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Self::find(&name).ok_or_else(|| serde::de::Error::custom("Unknown Matplotlib colour map"))
    }
}
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn named(name: &str) -> Option<[u8; 3]> {
    let n = normalized(name);
    NAMED
        .iter()
        .find(|c| normalized(c.name) == n)
        .map(|c| c.rgb)
}
fn colour(rgb: [u8; 3]) -> Color {
    Color::Rgb(rgb[0], rgb[1], rgb[2])
}

#[derive(Clone, Copy)]
pub enum Kind {
    Named,
    Maps,
}
pub enum Choice {
    Colour([u8; 3]),
    Map(Option<Map>),
    Cancel,
}
pub struct Browser {
    kind: Kind,
    cursor: crate::text_input::Cursor,
    query: String,
    selected: usize,
    matches: Vec<usize>,
}
impl Browser {
    pub fn new(kind: Kind, current: Option<Map>) -> Self {
        let mut this = Self {
            kind,
            cursor: Default::default(),
            query: String::new(),
            selected: 0,
            matches: Vec::new(),
        };
        this.filter();
        if let Some(m) = current {
            this.selected = this.matches.iter().position(|&i| i == m.0 + 1).unwrap_or(0);
        }
        this
    }
    fn label(&self, i: usize) -> &'static str {
        match self.kind {
            Kind::Named => NAMED[i].name,
            Kind::Maps if i == 0 => "Native colours",
            Kind::Maps => data::MAPS[i - 1].name,
        }
    }
    fn filter(&mut self) {
        let total = match self.kind {
            Kind::Named => NAMED.len(),
            Kind::Maps => data::MAPS.len() + 1,
        };
        let wildcard = crate::fuzzy::wildcards() && self.query.contains(['*', '?']);
        let q = if wildcard {
            self.query.clone()
        } else {
            normalized(&self.query)
        };
        let mut ranked = (0..total)
            .filter_map(|i| {
                let rank = if wildcard {
                    crate::fuzzy::score(self.label(i), &q)
                } else {
                    crate::fuzzy::score(&normalized(self.label(i)), &q)
                };
                rank.map(|rank| (rank, i))
            })
            .collect::<Vec<_>>();
        ranked.sort_by_key(|&(rank, i)| (rank, i));
        self.matches = ranked.into_iter().map(|(_, i)| i).collect();
        if matches!(self.kind, Kind::Named) && self.query.is_empty() {
            self.matches.sort_by_key(|&i| {
                (
                    COMMON
                        .iter()
                        .position(|&n| n == NAMED[i].name)
                        .unwrap_or(COMMON.len()),
                    i,
                )
            });
        }
        if !q.is_empty() {
            let kind = self.kind;
            self.matches.sort_by_key(|&i| {
                normalized(match kind {
                    Kind::Named => NAMED[i].name,
                    Kind::Maps if i == 0 => "Native colours",
                    Kind::Maps => data::MAPS[i - 1].name,
                }) != q
            });
        }
        self.selected = 0;
    }
    fn choice(&self) -> Option<Choice> {
        let &i = self.matches.get(self.selected)?;
        Some(match self.kind {
            Kind::Named => Choice::Colour(named(NAMED[i].name).unwrap()),
            Kind::Maps => Choice::Map(i.checked_sub(1).map(Map)),
        })
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<Choice> {
        if let Some(changed) = self.cursor.handle(&mut self.query, key, 128, |_| true) {
            if changed {
                self.filter();
            }
            return None;
        }
        if !crate::shortcuts::plain(key) {
            return None;
        }
        match key.code {
            KeyCode::Esc => return Some(Choice::Cancel),
            KeyCode::Enter => return self.choice(),
            KeyCode::Up => {
                self.selected = crate::ui::cycle_selection(self.selected, self.matches.len(), -1)
            }
            KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(self.selected, self.matches.len(), 1)
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.matches.len().saturating_sub(1),
            KeyCode::Backspace => {
                self.query.pop();
                self.filter();
            }
            KeyCode::Char(c) if !c.is_control() && self.query.len() < 80 => {
                self.query.push(c);
                self.filter();
            }
            _ => {}
        }
        None
    }
    fn layout(&self, whole: Rect) -> (Rect, Rect, usize) {
        let area = crate::ui::layout::content_panel(whole, 76, self.matches.len() + 7);
        let inner = Rect::new(
            area.x + 1,
            area.y + 1,
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        );
        (area, inner, inner.height.saturating_sub(5) as usize)
    }
    pub fn mouse(&mut self, event: MouseEvent, whole: Rect) -> Option<Choice> {
        let (_, inner, rows) = self.layout(whole);
        if !inner.contains((event.column, event.row).into()) {
            return None;
        }
        match event.kind {
            MouseEventKind::ScrollUp => {
                self.selected = crate::ui::cycle_selection(self.selected, self.matches.len(), -1)
            }
            MouseEventKind::ScrollDown => {
                self.selected = crate::ui::cycle_selection(self.selected, self.matches.len(), 1)
            }
            MouseEventKind::Down(MouseButton::Left)
                if event.row >= inner.y + 2 && event.row < inner.y + 2 + rows as u16 =>
            {
                let start = self.selected.saturating_sub(rows.saturating_sub(1));
                let i = start + usize::from(event.row - inner.y - 2);
                if i < self.matches.len() {
                    self.selected = i;
                    return self.choice();
                }
            }
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame) {
        let (area, inner, rows) = self.layout(frame.area());
        if inner.width < 12 || inner.height < 4 {
            return;
        }
        frame.render_widget(Clear, area);
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .title(match self.kind {
                    Kind::Named => " Named colours · standard palette ",
                    Kind::Maps => " Matplotlib colour maps ",
                })
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32))),
            area,
        );
        let mut lines = vec![
            self.cursor.line(
                "Find by name: ",
                &self.query,
                &format!(" ({})", crate::fuzzy::search_label()),
                inner.width,
            ),
            Line::raw(""),
        ];
        let start = self.selected.saturating_sub(rows.saturating_sub(1));
        for (row, &i) in self.matches.iter().enumerate().skip(start).take(rows) {
            let mut spans = vec![Span::raw(format!(
                "{} {:<24} ",
                if row == self.selected { ">" } else { " " },
                self.label(i)
            ))];
            match self.kind {
                Kind::Named => {
                    let rgb = NAMED[i].rgb;
                    spans.push(Span::styled("      ", Style::default().bg(colour(rgb))));
                    spans.push(Span::raw(format!("  {}", crate::appearance::hex(rgb))));
                }
                Kind::Maps if i > 0 => {
                    for x in 0..24 {
                        spans.push(Span::styled(
                            " ",
                            Style::default().bg(colour(Map(i - 1).sample(f64::from(x) / 23.0))),
                        ));
                    }
                }
                Kind::Maps => spans.push(Span::raw("Use the scheme's original colours")),
            }
            lines.push(
                Line::from(spans).style(Style::default().fg(if row == self.selected {
                    Color::Cyan
                } else {
                    Color::White
                })),
            );
        }
        if self.matches.is_empty() {
            lines.push(Line::raw("No matching names"));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        frame.render_widget(Paragraph::new(format!("{} matches · Up/Down: choose · Enter: apply\nType: find · Ctrl+U: clear · Esc: cancel",self.matches.len())),Rect::new(inner.x,inner.bottom().saturating_sub(2),inner.width,2));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_and_reverses_match_upstream_manifest() {
        let source: serde_json::Value =
            serde_json::from_str(include_str!("../assets/colours/manifest.json")).unwrap();
        assert_eq!(data::MAPS.len(), 182);
        for e in data::MAPS {
            let m = Map::find(e.name).unwrap();
            let refdata = &source["maps"][e.name];
            assert_eq!(e.len, refdata["size"].as_u64().unwrap() as usize);
            for (v, end) in [(0., "first"), (1., "last")] {
                assert_eq!(
                    m.sample(v),
                    std::array::from_fn(|i| refdata[end][i].as_u64().unwrap() as u8),
                    "{} {end}",
                    e.name
                );
            }
            assert_eq!(
                serde_json::from_str::<Map>(&serde_json::to_string(&m).unwrap()).unwrap(),
                m
            );
        }
        assert!(serde_json::from_str::<Map>("\"unknown\"").is_err());
    }
    #[test]
    fn names_and_search_are_forgiving_and_navigation_wraps() {
        assert_eq!(named("Light Sky Blue"), Some([135, 206, 250]));
        assert_eq!(named("rebecca-purple"), Some([102, 51, 153]));
        assert_eq!(named("TAB:Blue"), Some([31, 119, 180]));
        let mut browser = Browser::new(Kind::Named, None);
        browser.handle(KeyEvent::from(KeyCode::Up));
        assert_eq!(browser.selected, 157);
        for c in "darkslate".chars() {
            browser.handle(KeyEvent::from(KeyCode::Char(c)));
        }
        assert_eq!(browser.matches.len(), 3);
        for c in "nonsense".chars() {
            browser.handle(KeyEvent::from(KeyCode::Char(c)));
        }
        assert!(browser.handle(KeyEvent::from(KeyCode::Enter)).is_none());
        assert!(matches!(
            browser.handle(KeyEvent::from(KeyCode::Esc)),
            Some(Choice::Cancel)
        ));
    }
}
