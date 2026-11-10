//! Screen-anchored orientation widget; directions are the rotated system axes.
use super::{camera::Camera, framebuffer::Framebuffer};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Color,
    symbols::Marker,
    text::Span,
    widgets::{
        Widget,
        canvas::{Canvas, Line},
    },
};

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
pub enum Position {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    #[default]
    BottomRight,
}
impl Position {
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::Top => "Top",
            Self::TopRight => "Top right",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::BottomLeft => "Bottom left",
            Self::Bottom => "Bottom",
            Self::BottomRight => "Bottom right",
        }
    }
    pub fn step(self, direction: isize) -> Self {
        Self::ALL[crate::ui::cycle_selection(
            Self::ALL.iter().position(|p| *p == self).unwrap(),
            8,
            direction,
        )]
    }
    fn origin(self, w: usize, h: usize, size: [usize; 2], margin: usize) -> [usize; 2] {
        let [bw, bh] = size;
        let left = margin.min(w.saturating_sub(bw));
        let right = w.saturating_sub(bw + margin);
        let center = w.saturating_sub(bw) / 2;
        let top = margin.min(h.saturating_sub(bh));
        let bottom = h.saturating_sub(bh + margin);
        let middle = h.saturating_sub(bh) / 2;
        match self {
            Self::TopLeft => [left, top],
            Self::Top => [center, top],
            Self::TopRight => [right, top],
            Self::Left => [left, middle],
            Self::Right => [right, middle],
            Self::BottomLeft => [left, bottom],
            Self::Bottom => [center, bottom],
            Self::BottomRight => [right, bottom],
        }
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Axes {
    pub visible: bool,
    pub position: Position,
}
const COLOURS: [[u8; 3]; 3] = [[239, 73, 73], [255, 215, 0], [66, 160, 255]];
const LABELS: [&str; 3] = ["X", "Y", "Z"];
fn directions(camera: &Camera) -> [[f64; 3]; 3] {
    let c = camera.projection_cache();
    [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|[x, y, z]| {
        let [x, y, z] = c.rotate_normal(x, y, z);
        [-x, y, z]
    })
}
fn segments(end: [f64; 2]) -> Vec<([f64; 2], [f64; 2])> {
    let mut out = vec![([0., 0.], end)];
    let length = end[0].hypot(end[1]);
    if length > 0.15 {
        let [x, y] = [end[0] / length, end[1] / length];
        for side in [-1., 1.] {
            out.push((
                end,
                [
                    end[0] - 0.2 * x + side * 0.09 * y,
                    end[1] - 0.2 * y - side * 0.09 * x,
                ],
            ));
        }
    }
    out
}
pub fn text(buffer: &mut Buffer, camera: &Camera, axes: Axes) {
    let area = buffer.area;
    text_at(buffer, area, camera, axes);
}
pub fn text_at(buffer: &mut Buffer, area: Rect, camera: &Camera, axes: Axes) {
    if !axes.visible || area.width < 22 || area.height < 12 {
        return;
    }
    let [x, y] = axes
        .position
        .origin(area.width as usize, area.height as usize, [17, 9], 1);
    let rect = Rect::new(area.x + x as u16, area.y + y as u16, 17, 9);
    let directions = directions(camera);
    Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-1.4, 1.4])
        .y_bounds([-1.4, 1.4])
        .paint(|p| {
            let mut order = [0, 1, 2];
            order.sort_by(|a, b| directions[*b][2].total_cmp(&directions[*a][2]));
            for i in order {
                let [x, y, _] = directions[i];
                let [r, g, b] = COLOURS[i];
                let color = Color::Rgb(r, g, b);
                for (a, b) in segments([x, y]) {
                    p.draw(&Line {
                        x1: a[0],
                        y1: a[1],
                        x2: b[0],
                        y2: b[1],
                        color,
                    });
                }
                let length = x.hypot(y);
                let [dx, dy] = if length > 0.15 {
                    [x / length * 0.18, y / length * 0.18]
                } else {
                    [0.15, 0.15]
                };
                p.print(x + dx, y + dy, Span::styled(LABELS[i], color));
            }
        })
        .render(rect, buffer);
}
fn pixel(fb: &mut Framebuffer, x: isize, y: isize, z: f32, rgb: [u8; 3]) {
    if x >= 0 && y >= 0 && (x as usize) < fb.width && (y as usize) < fb.height {
        fb.set_pixel(x as usize, y as usize, z, rgb);
    }
}
fn line(fb: &mut Framebuffer, a: [f64; 2], b: [f64; 2], z: f32, rgb: [u8; 3], thick: isize) {
    let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil() as usize;
    for i in 0..=steps {
        let t = i as f64 / steps.max(1) as f64;
        let x = (a[0] + t * (b[0] - a[0])).round() as isize;
        let y = (a[1] + t * (b[1] - a[1])).round() as isize;
        for dx in -thick..=thick {
            for dy in -thick..=thick {
                pixel(fb, x + dx, y + dy, z, rgb);
            }
        }
    }
}
pub fn pixels(fb: &mut Framebuffer, camera: &Camera, axes: Axes) {
    if !axes.visible || fb.width < 80 || fb.height < 60 {
        return;
    }
    let size = (fb.width.min(fb.height) / 6).clamp(48, 128);
    let [ox, oy] = axes
        .position
        .origin(fb.width, fb.height, [size, size], (size / 10).max(4));
    let center = [(ox + size / 2) as f64, (oy + size / 2) as f64];
    let length = size as f64 * 0.32;
    let point = |[x, y]: [f64; 2]| [center[0] + x * length, center[1] - y * length];
    let glyphs = [
        [17, 17, 10, 4, 10, 17, 17],
        [17, 17, 10, 4, 4, 4, 4],
        [31, 1, 2, 4, 8, 16, 31],
    ];
    let directions = directions(camera);
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| directions[*b][2].total_cmp(&directions[*a][2]));
    for (rank, i) in order.into_iter().enumerate() {
        let [x, y, _] = directions[i];
        let z = -1e20 - (rank as f32) * 1e18;
        for (a, b) in segments([x, y]) {
            line(fb, point(a), point(b), z, COLOURS[i], (size / 100) as isize);
        }
        let norm = x.hypot(y);
        let [dx, dy] = if norm > 0.15 {
            [x / norm * 0.2, y / norm * 0.2]
        } else {
            [0.2, 0.2]
        };
        let [lx, ly] = point([x + dx, y + dy]);
        let scale = (size / 64).max(1) as isize;
        for (row, bits) in glyphs[i].iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            pixel(
                                fb,
                                lx.round() as isize - 2 * scale + col * scale + sx,
                                ly.round() as isize - 3 * scale + row as isize * scale + sy,
                                z,
                                COLOURS[i],
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widget_positions_labels_colours_rotation_and_transparency() {
        let mut camera = Camera::default();
        camera.rot_x = 0.4;
        camera.rot_y = 0.8;
        camera.rot_z = -0.3;
        for position in Position::ALL {
            let axes = Axes {
                visible: true,
                position,
            };
            let mut fb = Framebuffer::new(400, 300);
            pixels(&mut fb, &camera, axes);
            let [ox, oy] = position.origin(400, 300, [50, 50], 5);
            let image = fb.to_rgba_image();
            let mut count = [0; 3];
            for (x, y, p) in image.enumerate_pixels() {
                if p[3] > 0 {
                    assert!((ox as u32..(ox + 50) as u32).contains(&x));
                    assert!((oy as u32..(oy + 50) as u32).contains(&y));
                    for i in 0..3 {
                        if p.0[..3] == COLOURS[i] {
                            count[i] += 1;
                        }
                    }
                }
            }
            assert!(count.iter().all(|n| *n > 0));
            let mut buffer = Buffer::empty(Rect::new(0, 0, 80, 30));
            text(&mut buffer, &camera, axes);
            for label in LABELS {
                assert!(buffer.content.iter().any(|c| c.symbol() == label));
            }
        }
        let mut fb = Framebuffer::new(400, 300);
        pixels(&mut fb, &camera, Axes::default());
        assert!(fb.depth.iter().all(|z| z.is_infinite()));
        let mut small = Buffer::empty(Rect::new(0, 0, 10, 4));
        text(
            &mut small,
            &camera,
            Axes {
                visible: true,
                ..Default::default()
            },
        );
    }
}
