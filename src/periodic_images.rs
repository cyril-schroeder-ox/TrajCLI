//! Display-only lattice instances: shared molecular meshes and original indices.
use crate::periodic::BoxCorners;
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Images {
    pub counts: [u8; 3],
    pub symmetric: bool,
    #[serde(skip)]
    pub vectors: Option<[[f64; 3]; 3]>,
}
impl Default for Images {
    fn default() -> Self {
        Self {
            counts: [0; 3],
            symmetric: true,
            vectors: None,
        }
    }
}
impl Images {
    pub fn count(&self) -> usize {
        self.counts
            .iter()
            .map(|&n| usize::from(n) * (if self.symmetric { 2 } else { 1 }) + 1)
            .product()
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.counts.iter().all(|&n| n <= 26) && self.count() <= 27,
            "At most 27 displayed cells; reduce another direction first"
        );
        Ok(())
    }
    pub fn set_cell(&mut self, corners: Option<BoxCorners>) {
        self.vectors =
            corners.map(|c| [4, 2, 1].map(|i| std::array::from_fn(|j| c[i][j] - c[0][j])));
    }
    pub fn offsets(&self) -> impl Iterator<Item = [f64; 3]> + Clone {
        let counts = if self.vectors.is_some() && self.validate().is_ok() {
            self.counts
        } else {
            [0; 3]
        };
        let low = counts.map(|n| if self.symmetric { -i32::from(n) } else { 0 });
        let width = std::array::from_fn::<_, 3, _>(|i| {
            usize::from(counts[i]) * (if self.symmetric { 2 } else { 1 }) + 1
        });
        let vectors = self.vectors.unwrap_or([[0.; 3]; 3]);
        (0..width.iter().product::<usize>()).map(move |n| {
            let xyz = [
                n / (width[1] * width[2]),
                (n / width[2]) % width[1],
                n % width[2],
            ];
            std::array::from_fn(|j| {
                (0..3)
                    .map(|i| f64::from(xyz[i] as i32 + low[i]) * vectors[i][j])
                    .sum()
            })
        })
    }
    pub fn key(&self) -> [u64; 13] {
        let mut key = [0; 13];
        key[..3].copy_from_slice(&self.counts.map(u64::from));
        key[3] = u64::from(self.symmetric);
        if let Some(v) = self.vectors {
            for (i, x) in v.iter().flatten().enumerate() {
                key[4 + i] = x.to_bits();
            }
        }
        key
    }
    pub fn draw_boxes(
        &self,
        fb: &mut crate::render::framebuffer::Framebuffer,
        camera: &crate::render::camera::Camera,
        cell: &BoxCorners,
    ) {
        for offset in self.offsets() {
            crate::periodic::draw(
                fb,
                camera,
                &cell.map(|p| std::array::from_fn(|i| p[i] + offset[i])),
                [150, 170, 190],
            );
        }
    }
}
#[derive(Default)]
pub struct Menu {
    pub open: bool,
    row: usize,
    notice: String,
}
impl Menu {
    pub fn key(&mut self, key: crossterm::event::KeyEvent, app: &mut crate::app::App) {
        use crossterm::event::KeyCode::*;
        let old = app.render_options.periodic_images;
        match key.code {
            Esc => self.open = false,
            Up => self.row = crate::ui::cycle_selection(self.row, 4, -1),
            Down => self.row = crate::ui::cycle_selection(self.row, 4, 1),
            Left | Right | Char(' ') => {
                if app.box_geometry.is_none() {
                    self.notice = "No valid unit cell; periodic copies are unavailable".into();
                    return;
                }
                let mut next = old;
                if self.row == 3 {
                    next.symmetric = !next.symmetric;
                } else {
                    next.counts[self.row] = if key.code == Left {
                        next.counts[self.row].saturating_sub(1)
                    } else {
                        next.counts[self.row].saturating_add(1)
                    };
                }
                match next.validate() {
                    Ok(()) => {
                        app.render_options.periodic_images = next;
                        self.notice.clear();
                    }
                    Err(e) => self.notice = e.to_string(),
                }
            }
            _ => {}
        }
    }
    pub fn render(&self, frame: &mut ratatui::Frame, app: &crate::app::App) {
        use ratatui::{
            style::{Color, Style},
            text::Line,
            widgets::{Block, Borders, Clear, Paragraph},
        };
        if !self.open {
            return;
        }
        let images = app.render_options.periodic_images;
        let mut lines = vec![Line::raw("")];
        for (i, label) in ["X / a", "Y / b", "Z / c"].into_iter().enumerate() {
            lines.push(Line::raw(format!(
                "{} Copies along {label}: {}",
                if self.row == i { ">" } else { " " },
                images.counts[i]
            )));
        }
        lines.extend([
            Line::raw(format!(
                "{} Both directions: {}",
                if self.row == 3 { ">" } else { " " },
                if images.symmetric { "yes" } else { "no" }
            )),
            Line::raw(format!(
                "{} cells including the original (maximum 27)",
                images.count()
            )),
            Line::raw(""),
            Line::raw("Up/Down: field · Left/Right: change · Esc: close"),
            Line::raw("Copies use the cell vectors; atom identities stay shared."),
            Line::raw("Coordinate exports contain the original system."),
            Line::raw("O: refocus the original cell after closing this menu"),
            Line::raw(if app.box_geometry.is_none() {
                "No valid unit cell available"
            } else {
                self.notice.as_str()
            }),
        ]);
        let area = crate::ui::layout::right_panel(frame.area(), 66, 16);
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(lines)
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" Periodic images "),
                ),
            area,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn triclinic_offsets_are_exact_bounded_and_leave_input_unchanged() {
        let cell = crate::periodic::from_dimensions([10., 20., 30., 90., 90., 60.]).unwrap();
        let original = cell;
        let mut images = Images {
            counts: [1, 1, 0],
            ..Default::default()
        };
        images.set_cell(Some(cell));
        let offsets: Vec<_> = images.offsets().collect();
        assert_eq!(offsets.len(), 9);
        let v = images.vectors.unwrap();
        assert!(offsets.contains(&std::array::from_fn(|i| v[0][i] + v[1][i])));
        assert_eq!(cell, original);
        images.counts = [2, 2, 2];
        assert!(images.validate().is_err());
        images.counts = [1, 1, 1];
        assert_eq!(images.count(), 27);
        assert!(images.validate().is_ok());
        images.vectors = None;
        assert_eq!(images.offsets().collect::<Vec<_>>(), [[0.; 3]]);
    }
}
