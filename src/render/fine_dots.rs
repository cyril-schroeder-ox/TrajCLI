//! A denser, optional 3x5 dotted alphabet. The matching client font is required.
//! One character still occupies one terminal cell; menus retain their metrics.
use super::framebuffer::Framebuffer;
use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
pub const START: u32 = 0xF0000;
const MASKS: &[u8; 240] = include_bytes!("../../assets/fonts/fine-dot-masks.bin");

pub fn pattern(glyph: char) -> Option<u16> {
    let value = (glyph as u32).checked_sub(START)?;
    (value < 1 << 15).then_some(value as u16)
}

/// Reuse fifteen tiny dot masks rather than storing 32,768 recording glyphs.
pub fn bitmap(glyph: char) -> Option<[u8; 16]> {
    let mut mask = pattern(glyph)?;
    let mut rows = [0u8; 16];
    while mask != 0 {
        let dot = mask.trailing_zeros() as usize;
        for (y, row) in rows.iter_mut().enumerate() {
            *row |= MASKS[dot * 16 + y];
        }
        mask &= mask - 1;
    }
    Some(rows)
}

pub struct FineDots<'a> {
    pub framebuffer: &'a Framebuffer,
    pub depth_window: f32,
    pub truecolor: bool,
}
impl Widget for FineDots<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let fb = self.framebuffer;
        let clipped = area.intersection(buffer.area);
        for y in clipped.y..clipped.bottom() {
            let py = usize::from(y - area.y) * 6;
            for x in clipped.x..clipped.right() {
                let px = usize::from(x - area.x) * 3;
                let cell = &mut buffer[(x, y)];
                cell.reset();
                let mut nearest = f32::INFINITY;
                let mut nearest_body = f32::INFINITY;
                for dy in 0..6 {
                    for dx in 0..3 {
                        if px + dx < fb.width && py + dy < fb.height {
                            let i = (py + dy) * fb.width + px + dx;
                            nearest = nearest.min(fb.sample_depth(i));
                            if !fb.is_outline(i) && !fb.is_context(i) {
                                nearest_body = nearest_body.min(fb.sample_depth(i));
                            }
                        }
                    }
                }
                if !nearest.is_finite() {
                    continue;
                }
                let body = nearest_body.is_finite();
                let far = if body { nearest_body } else { nearest } + self.depth_window.max(0.001);
                let mut mask = 0u32;
                let mut sum = [0u32; 3];
                let mut count = 0u32;
                for dy in 0usize..5 {
                    for dx in 0..3 {
                        // Integrate six square raster rows into five physical
                        // dot rows. Cover every source row, including thin lines,
                        // while keeping the camera aspect and framing unchanged.
                        let mut sample = None;
                        let (start, end) = [(0, 1), (1, 2), (2, 4), (4, 5), (5, 6)][dy];
                        for sy in start..end {
                            if px + dx < fb.width && py + sy < fb.height {
                                let i = (py + sy) * fb.width + px + dx;
                                if fb.sample_depth(i).is_finite()
                                    && (!body || !fb.is_outline(i))
                                    && sample.is_none_or(|j| {
                                        (body && fb.is_context(j) && !fb.is_context(i))
                                            || ((!body || fb.is_context(j) == fb.is_context(i))
                                                && fb.sample_depth(i) < fb.sample_depth(j))
                                    })
                                {
                                    sample = Some(i);
                                }
                            }
                        }
                        if let Some(i) = sample {
                            // The z-buffer already resolves occlusion at each
                            // pixel. A cell-wide depth cutoff must affect only
                            // colour, or slopes lose entire rows of visible dots.
                            mask |= 1 << (dy * 3 + dx);
                            if fb.sample_depth(i) <= far && (!body || !fb.is_context(i)) {
                                for (c, total) in sum.iter_mut().enumerate() {
                                    *total += u32::from(fb.color[i][c]);
                                }
                                count += 1;
                            }
                        }
                    }
                }
                if count != 0 {
                    let [r, g, b] = sum.map(|c| (c / count) as u8);
                    let color = Color::Rgb(r, g, b);
                    cell.set_char(char::from_u32(START + mask).unwrap()).set_fg(
                        if self.truecolor {
                            color
                        } else {
                            crate::ui::palette::ansi256(color)
                        },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sloping_opaque_surface_does_not_lose_dot_rows_at_cell_boundaries() {
        let area = Rect::new(0, 0, 4, 4);
        let mut buffer = Buffer::empty(area);
        let mut fb = Framebuffer::new(12, 24);
        fb.color.fill([230, 150, 20]);
        for y in 0..fb.height {
            for x in 0..fb.width {
                fb.depth[y * fb.width + x] = (x + y * 2) as f32;
            }
        }
        FineDots {
            framebuffer: &fb,
            depth_window: 0.1,
            truecolor: true,
        }
        .render(area, &mut buffer);
        for cell in &buffer.content {
            assert_eq!(pattern(cell.symbol().chars().next().unwrap()), Some(0x7fff));
            assert_eq!(cell.fg, Color::Rgb(230, 150, 20));
        }
    }

    #[test]
    fn mixed_outline_cell_keeps_body_colour_and_uses_gaps_for_the_outline() {
        let mut fb = Framebuffer::new(3, 6);
        fb.depth.fill(1.0);
        fb.color.fill([200, 120, 20]);
        fb.outline = vec![false; 18];
        fb.outline[0] = true;
        fb.color[0] = [0, 0, 0];
        let area = Rect::new(0, 0, 1, 1);
        let mut buffer = Buffer::empty(area);
        FineDots {
            framebuffer: &fb,
            depth_window: 1.0,
            truecolor: true,
        }
        .render(area, &mut buffer);
        assert_eq!(
            pattern(buffer[(0, 0)].symbol().chars().next().unwrap()),
            Some(0x7ffe)
        );
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(200, 120, 20));
        fb.outline.fill(true);
        fb.color.fill([0, 0, 0]);
        FineDots {
            framebuffer: &fb,
            depth_window: 1.0,
            truecolor: true,
        }
        .render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(0, 0, 0));
    }

    #[test]
    fn all_fifteen_positions_encode_independently_and_empty_is_space() {
        let area = Rect::new(0, 0, 1, 1);
        let mut buffer = Buffer::empty(area);
        let mut fb = Framebuffer::new(3, 6);
        for mask in 0u32..1 << 15 {
            fb.clear();
            for y in 0..5 {
                for x in 0..3 {
                    if mask & (1 << (y * 3 + x)) != 0 {
                        let i = [0, 1, 2, 4, 5][y] * 3 + x;
                        fb.depth[i] = 1.0;
                        fb.color[i] = [10, 100, 200];
                    }
                }
            }
            FineDots {
                framebuffer: &fb,
                depth_window: 1.0,
                truecolor: true,
            }
            .render(area, &mut buffer);
            let symbol = buffer[(0, 0)].symbol().chars().next().unwrap();
            assert_eq!(
                if mask == 0 {
                    ' '
                } else {
                    char::from_u32(START + mask).unwrap()
                },
                symbol
            );
            if mask != 0 {
                assert_eq!(buffer[(0, 0)].fg, Color::Rgb(10, 100, 200));
            }
        }
    }

    #[test]
    fn thin_lines_clipping_and_depth_filtering_keep_front_colours() {
        let mut fb = Framebuffer::new(3, 6);
        let area = Rect::new(4, 7, 1, 1);
        let mut buffer = Buffer::empty(area);
        for y in 0..6 {
            fb.clear();
            fb.depth[y * 3] = 1.0;
            fb.color[y * 3] = [255, 0, 0];
            FineDots {
                framebuffer: &fb,
                depth_window: 0.1,
                truecolor: true,
            }
            .render(area, &mut buffer);
            assert!(pattern(buffer[(4, 7)].symbol().chars().next().unwrap()).unwrap() != 0);
        }
        fb.clear();
        fb.depth[0] = 1.0;
        fb.color[0] = [255, 0, 0];
        fb.depth[17] = 10.0;
        fb.color[17] = [0, 0, 255];
        FineDots {
            framebuffer: &fb,
            depth_window: 0.1,
            truecolor: true,
        }
        .render(area, &mut buffer);
        assert_eq!(buffer[(4, 7)].fg, Color::Rgb(255, 0, 0));
        assert_eq!(
            pattern(buffer[(4, 7)].symbol().chars().next().unwrap()),
            Some(0x4001)
        );
    }

    #[test]
    fn bitmap_combines_fifteen_tiny_masks_and_does_not_change_other_text() {
        assert!(bitmap('A').is_none());
        assert!(pattern('⣿').is_none());
        let mut total = [0u8; 16];
        for bit in 0..15 {
            let dot = bitmap(char::from_u32(START + (1 << bit)).unwrap()).unwrap();
            assert!(dot.iter().any(|v| *v != 0));
            for y in 0..16 {
                total[y] |= dot[y];
            }
        }
        assert_eq!(Some(total), bitmap(char::from_u32(START + 0x7fff).unwrap()));
    }
}
