//! Shared RGB/HSV editor for entity and representation colours.
use crate::{
    appearance::{hex, parse_hex},
    colours::{Browser, Choice, Kind},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
#[derive(Debug, PartialEq)]
pub enum Action {
    Apply([u8; 3]),
    Cancel,
    Reset,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Field {
    Hex,
    Red,
    Green,
    Blue,
    Hue,
    Map,
    Palette,
}
impl Field {
    const ALL: [Self; 7] = [
        Self::Palette,
        Self::Hex,
        Self::Red,
        Self::Green,
        Self::Blue,
        Self::Hue,
        Self::Map,
    ];
    fn cycle(self, d: isize) -> Self {
        Self::ALL
            [crate::ui::cycle_selection(Self::ALL.iter().position(|&f| f == self).unwrap(), 7, d)]
    }
}
pub struct Picker {
    rgb: [u8; 3],
    hsv: [f64; 3],
    field: Field,
    text: String,
    cursor: crate::text_input::Cursor,
    replace: bool,
    map_start: Option<([u8; 3], [f64; 3])>,
    palette: Option<Browser>,
    drag: Option<Field>,
}
fn rgb_color(rgb: [u8; 3]) -> Color {
    Color::Rgb(rgb[0], rgb[1], rgb[2])
}
fn contrast(rgb: [u8; 3]) -> Color {
    if u32::from(rgb[0]) * 299 + u32::from(rgb[1]) * 587 + u32::from(rgb[2]) * 114 > 140000 {
        Color::Black
    } else {
        Color::White
    }
}
pub fn hsv_rgb([h, s, v]: [f64; 3]) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v.clamp(0., 1.) * s.clamp(0., 1.);
    let x = c * (1. - (h % 2. - 1.).abs());
    let m = v.clamp(0., 1.) - c;
    let [r, g, b] = match h as u8 {
        0 => [c, x, 0.],
        1 => [x, c, 0.],
        2 => [0., c, x],
        3 => [0., x, c],
        4 => [x, 0., c],
        _ => [c, 0., x],
    };
    [r, g, b].map(|a| ((a + m) * 255.).round() as u8)
}
fn rgb_hsv(rgb: [u8; 3], old_hue: f64) -> [f64; 3] {
    let [r, g, b] = rgb.map(|x| f64::from(x) / 255.);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let hue = if d == 0. {
        old_hue
    } else if max == r {
        60. * ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    [hue, if max == 0. { 0. } else { d / max }, max]
}
struct Layout {
    area: Rect,
    inner: Rect,
    rows: [Option<u16>; 7],
    plane: Rect,
    compact: bool,
}
impl Layout {
    fn new(whole: Rect, field: Field) -> Self {
        let width = whole.width.min(76);
        let height = whole.height.min(29);
        let area = crate::ui::layout::right_panel(whole, width, height);
        let inner = Rect::new(
            area.x + 1,
            area.y + 1,
            width.saturating_sub(2),
            height.saturating_sub(2),
        );
        let compact = inner.height < 18;
        let mut rows = [None; 7];
        let plane = if compact {
            rows[field as usize] = Some(inner.y + 2);
            Rect::new(
                inner.x + 1,
                inner.y + 3,
                inner.width.saturating_sub(2),
                inner.height.saturating_sub(6),
            )
        } else {
            for (f, y) in [
                (Field::Palette, 2),
                (Field::Hex, 4),
                (Field::Red, 6),
                (Field::Green, 7),
                (Field::Blue, 8),
                (Field::Hue, 10),
                (Field::Map, 12),
            ] {
                rows[f as usize] = Some(inner.y + y);
            }
            Rect::new(
                inner.x + 1,
                inner.y + 13,
                inner.width.saturating_sub(2),
                inner.height.saturating_sub(17),
            )
        };
        Self {
            area,
            inner,
            rows,
            plane,
            compact,
        }
    }
    fn slider(&self, f: Field) -> Rect {
        Rect::new(
            self.inner.x + 15,
            self.rows[f as usize].unwrap_or(self.inner.y),
            self.inner.width.saturating_sub(23),
            1,
        )
    }
}
impl Picker {
    pub fn new(rgb: [u8; 3]) -> Self {
        Self {
            rgb,
            hsv: rgb_hsv(rgb, 0.),
            field: Field::Palette,
            text: String::new(),
            cursor: Default::default(),
            replace: true,
            map_start: None,
            palette: None,
            drag: None,
        }
    }
    pub fn rgb(&self) -> [u8; 3] {
        self.rgb
    }
    fn select(&mut self, field: Field) {
        self.cursor.reset();
        self.field = field;
        self.drag = None;
        self.text = match field {
            Field::Hex => hex(self.rgb)[1..].into(),
            Field::Red | Field::Green | Field::Blue => self.rgb[field as usize - 1].to_string(),
            Field::Hue => (self.hsv[0].round() as u16 % 360).to_string(),
            _ => String::new(),
        };
        self.replace = true;
    }
    fn set_rgb(&mut self, rgb: [u8; 3]) {
        self.hsv = rgb_hsv(rgb, self.hsv[0]);
        self.rgb = rgb;
    }
    fn set_hsv(&mut self) {
        self.rgb = hsv_rgb(self.hsv);
    }
    fn valid(&self) -> bool {
        match self.field {
            Field::Hex => parse_hex(&self.text).is_some(),
            Field::Red | Field::Green | Field::Blue => self.text.parse::<u8>().is_ok(),
            Field::Hue => self.text.parse::<u16>().is_ok_and(|n| n < 360),
            _ => true,
        }
    }
    fn typed(&mut self) {
        match self.field {
            Field::Hex => {
                if let Some(rgb) = parse_hex(&self.text) {
                    self.set_rgb(rgb);
                }
            }
            Field::Red | Field::Green | Field::Blue => {
                if let Ok(v) = self.text.parse::<u8>() {
                    let mut rgb = self.rgb;
                    rgb[self.field as usize - 1] = v;
                    self.set_rgb(rgb);
                }
            }
            Field::Hue => {
                if let Ok(v) = self.text.parse::<u16>()
                    && v < 360
                {
                    self.hsv[0] = f64::from(v);
                    self.set_hsv();
                }
            }
            _ => {}
        }
    }
    fn palette_choice(&mut self, choice: Option<Choice>) {
        if let Some(c) = choice {
            if let Choice::Colour(rgb) = c {
                self.set_rgb(rgb);
                self.select(Field::Hex);
            }
            self.palette = None;
        }
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<Action> {
        if self.palette.is_some() && crate::shortcuts::ctrl(key, 'f') {
            self.palette = None;
            return None;
        }
        if let Some(palette) = &mut self.palette {
            let choice = palette.handle(key);
            self.palette_choice(choice);
            return None;
        }
        if crate::shortcuts::ctrl(key, 'r') {
            return Some(Action::Reset);
        }
        if crate::shortcuts::ctrl(key, 'u') {
            if matches!(
                self.field,
                Field::Hex | Field::Red | Field::Green | Field::Blue | Field::Hue
            ) {
                self.text.clear();
                self.cursor.reset();
                self.replace = false;
            }
            return None;
        }
        if crate::shortcuts::ctrl(key, 'f') && self.map_start.is_none() {
            self.palette = Some(Browser::new(Kind::Named, None));
            return None;
        }
        if self.map_start.is_none()
            && matches!(
                self.field,
                Field::Hex | Field::Red | Field::Green | Field::Blue | Field::Hue
            )
        {
            let arrows =
                matches!(key.code, KeyCode::Left | KeyCode::Right) && crate::shortcuts::plain(key);
            if !arrows || self.field == Field::Hex || self.cursor.editing() {
                let typing = matches!(key.code,KeyCode::Char(c) if crate::shortcuts::plain(key)&&((self.field==Field::Hex&&c.is_ascii_hexdigit())||c.is_ascii_digit()))
                    || matches!(key.code, KeyCode::Backspace | KeyCode::Delete);
                if typing && self.replace {
                    self.text.clear();
                    self.cursor.reset();
                }
                let hex = self.field == Field::Hex;
                let mut input = key;
                if hex && let KeyCode::Char(c) = input.code {
                    input.code = KeyCode::Char(c.to_ascii_uppercase());
                }
                if let Some(changed) =
                    self.cursor
                        .handle(&mut self.text, input, if hex { 6 } else { 3 }, |c| {
                            if hex {
                                c.is_ascii_hexdigit()
                            } else {
                                c.is_ascii_digit()
                            }
                        })
                {
                    self.replace = false;
                    if changed {
                        self.typed();
                    }
                    return None;
                }
            }
        }
        if !crate::shortcuts::plain(key) {
            return None;
        }
        if self.map_start.is_some() {
            let step = if key.modifiers.contains(KeyModifiers::SHIFT) {
                0.1
            } else {
                0.01
            };
            match key.code {
                KeyCode::Esc => {
                    let (rgb, hsv) = self.map_start.take().unwrap();
                    self.rgb = rgb;
                    self.hsv = hsv;
                }
                KeyCode::Enter => self.map_start = None,
                KeyCode::Left => self.hsv[1] = (self.hsv[1] - step).max(0.),
                KeyCode::Right => self.hsv[1] = (self.hsv[1] + step).min(1.),
                KeyCode::Up => self.hsv[2] = (self.hsv[2] + step).min(1.),
                KeyCode::Down => self.hsv[2] = (self.hsv[2] - step).max(0.),
                _ => {}
            }
            if self.map_start.is_some() {
                self.set_hsv();
            }
            return None;
        }
        match key.code {
            KeyCode::Esc => return Some(Action::Cancel),
            KeyCode::Enter | KeyCode::Right if self.field == Field::Palette => {
                self.palette = Some(Browser::new(Kind::Named, None))
            }
            KeyCode::Enter | KeyCode::Right if self.field == Field::Map => {
                self.map_start = Some((self.rgb, self.hsv))
            }
            KeyCode::Enter if self.valid() => return Some(Action::Apply(self.rgb)),
            KeyCode::Up => self.select(self.field.cycle(-1)),
            KeyCode::Down => self.select(self.field.cycle(1)),
            KeyCode::Left | KeyCode::Right
                if matches!(
                    self.field,
                    Field::Red | Field::Green | Field::Blue | Field::Hue
                ) =>
            {
                let step = if key.modifiers.contains(KeyModifiers::SHIFT) {
                    10.
                } else {
                    1.
                } * if key.code == KeyCode::Left { -1. } else { 1. };
                if self.field == Field::Hue {
                    self.hsv[0] = (self.hsv[0] + step).rem_euclid(360.);
                    self.set_hsv();
                } else {
                    let i = self.field as usize - 1;
                    let mut rgb = self.rgb;
                    rgb[i] = (f64::from(rgb[i]) + step).clamp(0., 255.) as u8;
                    self.set_rgb(rgb);
                }
                self.select(self.field);
            }
            KeyCode::Backspace => {
                if self.replace {
                    self.text.clear();
                } else {
                    self.text.pop();
                }
                self.replace = false;
                self.typed();
            }
            KeyCode::Char('#') if self.field == Field::Hex => {
                if self.replace {
                    self.text.clear();
                }
                self.replace = false;
            }
            KeyCode::Char(c)
                if (self.field == Field::Hex && c.is_ascii_hexdigit())
                    || (matches!(
                        self.field,
                        Field::Red | Field::Green | Field::Blue | Field::Hue
                    ) && c.is_ascii_digit()) =>
            {
                if self.replace {
                    self.text.clear();
                    self.replace = false;
                }
                let limit = if self.field == Field::Hex { 6 } else { 3 };
                if self.text.len() < limit {
                    self.text.push(c.to_ascii_uppercase());
                    self.typed();
                }
            }
            _ => {}
        }
        None
    }
    pub fn mouse(&mut self, event: MouseEvent, whole: Rect) {
        if let Some(palette) = &mut self.palette {
            let choice = palette.mouse(event, whole);
            self.palette_choice(choice);
            return;
        }
        if matches!(event.kind, MouseEventKind::Up(_)) {
            self.drag = None;
            return;
        }
        let layout = Layout::new(whole, self.field);
        let down = matches!(event.kind, MouseEventKind::Down(MouseButton::Left));
        if !down && !matches!(event.kind, MouseEventKind::Drag(MouseButton::Left)) {
            return;
        }
        if down {
            if (!layout.compact || self.field == Field::Map)
                && layout.plane.contains((event.column, event.row).into())
            {
                self.select(Field::Map);
                self.drag = Some(Field::Map);
                self.map_start = None;
            } else if let Some(f) = Field::ALL.into_iter().find(|f| {
                layout.rows[*f as usize] == Some(event.row)
                    && layout.inner.contains((event.column, event.row).into())
            }) {
                self.select(f);
                self.map_start = None;
                if f == Field::Palette {
                    self.palette = Some(Browser::new(Kind::Named, None));
                    return;
                }
                if matches!(f, Field::Red | Field::Green | Field::Blue | Field::Hue)
                    && layout.slider(f).contains((event.column, event.row).into())
                {
                    self.drag = Some(f);
                }
            }
        }
        if let Some(f) = self.drag {
            if f == Field::Map {
                if layout.plane.width < 2 || layout.plane.height < 2 {
                    return;
                }
                self.hsv[1] = f64::from(event.column.saturating_sub(layout.plane.x))
                    / f64::from(layout.plane.width - 1);
                self.hsv[2] = 1.
                    - f64::from(event.row.saturating_sub(layout.plane.y))
                        / f64::from(layout.plane.height - 1);
                self.hsv[1] = self.hsv[1].clamp(0., 1.);
                self.hsv[2] = self.hsv[2].clamp(0., 1.);
                self.set_hsv();
            } else {
                let bar = layout.slider(f);
                if bar.width < 2 {
                    return;
                }
                let t = (f64::from(event.column.saturating_sub(bar.x)) / f64::from(bar.width - 1))
                    .clamp(0., 1.);
                if f == Field::Hue {
                    self.hsv[0] = t * 359.;
                    self.set_hsv();
                } else {
                    let mut rgb = self.rgb;
                    rgb[f as usize - 1] = (t * 255.).round() as u8;
                    self.set_rgb(rgb);
                }
                let drag = self.drag;
                self.select(f);
                self.drag = drag;
            }
        }
    }
    pub fn render(&self, frame: &mut Frame) {
        let l = Layout::new(frame.area(), self.field);
        if l.inner.width < 16 || l.inner.height < 5 {
            return;
        }
        frame.render_widget(Clear, l.area);
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .title(" Colour picker · live preview ")
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32))),
            l.area,
        );
        let sample = Rect::new(l.inner.x, l.inner.y, 8.min(l.inner.width), 1);
        frame.render_widget(
            Paragraph::new("        ").style(Style::default().bg(rgb_color(self.rgb))),
            sample,
        );
        frame.render_widget(
            Paragraph::new(format!(
                " {}  RGB {}, {}, {}",
                hex(self.rgb),
                self.rgb[0],
                self.rgb[1],
                self.rgb[2]
            )),
            Rect::new(
                sample.right(),
                l.inner.y,
                l.inner.width.saturating_sub(sample.width),
                1,
            ),
        );
        for f in Field::ALL {
            let Some(y) = l.rows[f as usize] else {
                continue;
            };
            let label = match f {
                Field::Hex => format!(
                    "Hex: #{}{}",
                    if self.field == f {
                        self.text.clone()
                    } else {
                        hex(self.rgb)[1..].into()
                    },
                    if self.field == f { "_" } else { "" }
                ),
                Field::Red => format!(
                    "Red: {}",
                    if self.field == f {
                        self.text.clone()
                    } else {
                        self.rgb[0].to_string()
                    }
                ),
                Field::Green => format!(
                    "Green: {}",
                    if self.field == f {
                        self.text.clone()
                    } else {
                        self.rgb[1].to_string()
                    }
                ),
                Field::Blue => format!(
                    "Blue: {}",
                    if self.field == f {
                        self.text.clone()
                    } else {
                        self.rgb[2].to_string()
                    }
                ),
                Field::Hue => format!(
                    "Hue: {}°",
                    if self.field == f {
                        self.text.clone()
                    } else {
                        format!("{:.0}", self.hsv[0])
                    }
                ),
                Field::Map => "2D map: saturation → / brightness ↑".into(),
                Field::Palette => "Named colours / standard palette: Enter/Right to choose".into(),
            };
            let style = Style::default().fg(if self.field == f {
                Color::Cyan
            } else {
                Color::White
            });
            let raw = format!("{} {label}", if self.field == f { ">" } else { " " });
            let prefix = match f {
                Field::Hex => Some("Hex: #"),
                Field::Red => Some("Red: "),
                Field::Green => Some("Green: "),
                Field::Blue => Some("Blue: "),
                Field::Hue => Some("Hue: "),
                _ => None,
            };
            let label = if self.field == f
                && let Some(prefix) = prefix
            {
                self.cursor
                    .decorate(&raw, prefix, &self.text, l.inner.width)
            } else {
                ratatui::text::Text::raw(raw)
            };
            frame.render_widget(
                Paragraph::new(label).style(style),
                Rect::new(l.inner.x, y, l.inner.width, 1),
            );
            if matches!(f, Field::Red | Field::Green | Field::Blue | Field::Hue) {
                let bar = l.slider(f);
                let n = bar.width.saturating_sub(1).max(1);
                let current = if f == Field::Hue {
                    self.hsv[0] / 359.
                } else {
                    f64::from(self.rgb[f as usize - 1]) / 255.
                };
                let cursor = (current * f64::from(n)).round() as u16;
                for x in 0..bar.width {
                    let rgb = if f == Field::Hue {
                        hsv_rgb([f64::from(x) / f64::from(n) * 359., 1., 1.])
                    } else {
                        let mut rgb = self.rgb;
                        rgb[f as usize - 1] = (f64::from(x) / f64::from(n) * 255.).round() as u8;
                        rgb
                    };
                    let symbol = if x == cursor { "│" } else { " " };
                    frame.buffer_mut()[(bar.x + x, bar.y)]
                        .set_symbol(symbol)
                        .set_bg(rgb_color(rgb))
                        .set_fg(contrast(rgb));
                }
            }
        }
        if !l.compact || self.field == Field::Map {
            let p = l.plane;
            let w = p.width.saturating_sub(1).max(1);
            let h = (p.height * 2).saturating_sub(1).max(1);
            for y in 0..p.height {
                for x in 0..p.width {
                    let s = f64::from(x) / f64::from(w);
                    let a = hsv_rgb([self.hsv[0], s, 1. - f64::from(y * 2) / f64::from(h)]);
                    let b = hsv_rgb([self.hsv[0], s, 1. - f64::from(y * 2 + 1) / f64::from(h)]);
                    frame.buffer_mut()[(p.x + x, p.y + y)]
                        .set_symbol("▀")
                        .set_fg(rgb_color(a))
                        .set_bg(rgb_color(b));
                }
            }
            if p.width > 0 && p.height > 0 {
                let x = (self.hsv[1] * f64::from(w)).round() as u16;
                let y = ((1. - self.hsv[2]) * f64::from(p.height - 1)).round() as u16;
                frame.buffer_mut()[(p.x + x, p.y + y)]
                    .set_symbol("+")
                    .set_fg(contrast(self.rgb));
            }
        }
        let help = if self.map_start.is_some() {
            "Arrows: saturation / brightness · Shift: larger steps\nEnter: done with map · Esc: undo map"
        } else if !self.valid() {
            "Enter a valid hex colour / channel (0–255) / hue (0–359)\nUp/Down: field · Ctrl+U: clear · Esc: undo"
        } else {
            "Up/Down: field · Left/Right: slider · Shift: steps of 10\nEnter: apply/open · Right: open palette/map · Ctrl+R: reset · Esc: undo"
        };
        frame.render_widget(
            Paragraph::new(help.lines().map(Line::raw).collect::<Vec<_>>()),
            Rect::new(
                l.inner.x,
                l.inner.bottom().saturating_sub(2),
                l.inner.width,
                2,
            ),
        );
        if let Some(palette) = &self.palette {
            palette.render(frame);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgb_hsv_roundtrip_and_achromatic_hue_are_stable() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    assert_eq!(hsv_rgb(rgb_hsv([r, g, b], 0.)), [r, g, b]);
                }
            }
        }
        assert_eq!(rgb_hsv([0, 0, 0], 245.)[0], 245.);
    }
    #[test]
    fn keyboard_sliders_names_and_nested_cancel() {
        let mut p = Picker::new([128, 20, 30]);
        p.handle(KeyEvent::from(KeyCode::Down));
        p.handle(KeyEvent::from(KeyCode::Down));
        p.handle(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));
        assert_eq!(p.rgb(), [138, 20, 30]);
        p.select(Field::Map);
        p.handle(KeyEvent::from(KeyCode::Enter));
        p.handle(KeyEvent::from(KeyCode::Down));
        assert_ne!(p.rgb(), [138, 20, 30]);
        assert_eq!(p.handle(KeyEvent::from(KeyCode::Esc)), None);
        assert_eq!(p.rgb(), [138, 20, 30]);
        assert_eq!(p.handle(KeyEvent::from(KeyCode::Esc)), Some(Action::Cancel));
        p.select(Field::Palette);
        p.handle(KeyEvent::from(KeyCode::Enter));
        for c in "rebeccapurple".chars() {
            p.handle(KeyEvent::from(KeyCode::Char(c)));
        }
        p.handle(KeyEvent::from(KeyCode::Enter));
        assert_eq!(p.rgb(), [102, 51, 153]);
        assert_eq!(p.handle(KeyEvent::from(KeyCode::Up)), None);
        assert_eq!(p.handle(KeyEvent::from(KeyCode::Up)), None);
    }
    #[test]
    fn mouse_slider_and_plane_clamp_and_small_screen_does_not_panic() {
        let mut p = Picker::new([50, 60, 70]);
        let whole = Rect::new(0, 0, 100, 35);
        let l = Layout::new(whole, Field::Hex);
        let bar = l.slider(Field::Red);
        p.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: bar.right() - 1,
                row: bar.y,
                modifiers: KeyModifiers::NONE,
            },
            whole,
        );
        assert_eq!(p.rgb()[0], 255);
        p.mouse(
            MouseEvent {
                kind: MouseEventKind::Drag(MouseButton::Left),
                column: 0,
                row: bar.y,
                modifiers: KeyModifiers::NONE,
            },
            whole,
        );
        assert_eq!(p.rgb()[0], 0);
        p.mouse(
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: l.plane.right() - 1,
                row: l.plane.y,
                modifiers: KeyModifiers::NONE,
            },
            whole,
        );
        assert_eq!(p.hsv[1..], [1., 1.]);
        for (w, h) in [(50, 8), (20, 5), (1, 1), (76, 29)] {
            let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            t.draw(|f| p.render(f)).unwrap();
        }
    }
}
