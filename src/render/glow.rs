//! Selective screen-space bloom. No HDR dependency; scratch exists only when used.
use super::framebuffer::Framebuffer;
#[derive(Default)]
pub(super) struct Scratch {
    a: Vec<[f32; 4]>,
    b: Vec<[f32; 4]>,
}
fn blur(src: &[[f32; 4]], dst: &mut [[f32; 4]], w: usize, h: usize, r: usize, horizontal: bool) {
    let (rows, cols) = if horizontal { (h, w) } else { (w, h) };
    for row in 0..rows {
        let at = |col: usize| {
            if horizontal {
                row * w + col
            } else {
                col * w + row
            }
        };
        let mut sum = [0.; 4];
        for col in 0..=r.min(cols - 1) {
            for (c, s) in sum.iter_mut().enumerate() {
                *s += src[at(col)][c];
            }
        }
        for col in 0..cols {
            let count = (col + r + 1).min(cols) - col.saturating_sub(r);
            dst[at(col)] = sum.map(|v| v / count as f32);
            if col >= r {
                for (c, s) in sum.iter_mut().enumerate() {
                    *s -= src[at(col - r)][c];
                }
            }
            if col + r + 1 < cols {
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += src[at(col + r + 1)][c];
                }
            }
        }
    }
}
pub fn apply(fb: &mut Framebuffer) {
    if fb.glow.is_empty() || !fb.glow.iter().any(|&v| v > 0) {
        return;
    }
    // Bound both passes at <= 640 samples along the longest axis.
    let scale = fb.width.max(fb.height).div_ceil(640).max(1);
    let w = fb.width.div_ceil(scale);
    let h = fb.height.div_ceil(scale);
    let n = w * h;
    let mut scratch = fb.glow_scratch.take().unwrap_or_default();
    scratch.a.resize(n, [0.; 4]);
    scratch.a.fill([0.; 4]);
    scratch.b.resize(n, [0.; 4]);
    for y in 0..fb.height {
        for x in 0..fb.width {
            let i = y * fb.width + x;
            let strength = f32::from(fb.glow[i]) / 255.;
            if strength == 0. {
                continue;
            }
            let source = &mut scratch.a[(y / scale) * w + x / scale];
            for (c, value) in fb.color[i].iter().enumerate() {
                source[c] = source[c].max(f32::from(*value) * strength);
            }
            source[3] = source[3].max(255. * strength);
        }
    }
    // Two separable box convolutions approximate a soft Gaussian halo.
    let r = ((w.min(h) as f64 / 90.).round() as usize).clamp(2, 8);
    for radius in [r, r * 2] {
        blur(&scratch.a, &mut scratch.b, w, h, radius, true);
        blur(&scratch.b, &mut scratch.a, w, h, radius, false);
    }
    // Bilinear upsampling prevents rectangular blur cells at export resolution.
    for y in 0..fb.height {
        for x in 0..fb.width {
            let fx = ((x as f64 + 0.5) / scale as f64 - 0.5).clamp(0., (w - 1) as f64);
            let fy = ((y as f64 + 0.5) / scale as f64 - 0.5).clamp(0., (h - 1) as f64);
            let x0 = fx.floor() as usize;
            let y0 = fy.floor() as usize;
            let tx = (fx - x0 as f64) as f32;
            let ty = (fy - y0 as f64) as f32;
            let sample = |c| {
                let top = scratch.a[y0 * w + x0][c] * (1. - tx)
                    + scratch.a[y0 * w + (x0 + 1).min(w - 1)][c] * tx;
                let bottom = scratch.a[(y0 + 1).min(h - 1) * w + x0][c] * (1. - tx)
                    + scratch.a[(y0 + 1).min(h - 1) * w + (x0 + 1).min(w - 1)][c] * tx;
                top * (1. - ty) + bottom * ty
            };
            let i = y * fb.width + x;
            let base = f32::from(fb.coverage(i)) / 255.;
            let gain = 1.7;
            let alpha = (sample(3) * gain).clamp(0., 255.);
            fb.glow[i] = alpha.round() as u8;
            for c in 0..3 {
                let halo = (sample(c) * gain).clamp(0., alpha);
                fb.color[i][c] = (f32::from(fb.color[i][c]) + halo * (1. - base))
                    .clamp(0., 255.)
                    .round() as u8;
            }
        }
    }
    fb.glow_resolved = true;
    fb.glow_scratch = Some(scratch);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_renderers_show_halos_outside_geometric_coverage() {
        use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
        let mut fb = Framebuffer::new(64, 48);
        fb.enable_glow(true);
        fb.drawing_glow = 255;
        for y in 20..28 {
            for x in 28..36 {
                fb.set_pixel(x, y, 2., [255, 30, 180]);
            }
        }
        let area = Rect::new(0, 0, 32, 12);
        let mut before = Buffer::empty(area);
        super::super::framebuffer::framebuffer_to_braille_widget(&fb, 10.)
            .render(area, &mut before);
        apply(&mut fb);
        let mut after = Buffer::empty(area);
        super::super::framebuffer::framebuffer_to_braille_widget(&fb, 10.).render(area, &mut after);
        let count = |b: &Buffer| b.content.iter().filter(|c| c.symbol() != " ").count();
        assert!(count(&after) > count(&before));
    }

    #[test]
    fn halo_is_selective_soft_transparent_and_does_not_change_depth() {
        let mut fb = Framebuffer::new(64, 48);
        fb.enable_glow(true);
        fb.drawing_glow = 220;
        for y in 20..28 {
            for x in 28..36 {
                fb.set_pixel(x, y, 3., [3, 237, 249]);
            }
        }
        let depth = fb.depth.clone();
        apply(&mut fb);
        assert_eq!(fb.depth, depth);
        let rgba = fb.to_rgba_image();
        assert_eq!(rgba[(30, 24)].0[3], 255);
        assert!(rgba[(25, 24)].0[3] > 0 && rgba[(25, 24)].0[3] < 255);
        assert!(rgba[(25, 24)].0[1] > rgba[(25, 24)].0[0]);
        assert_eq!(rgba[(0, 0)].0[3], 0);
        assert!(fb.sample_depth(24 * 64 + 25).is_finite());
        fb.clear();
        fb.enable_glow(false);
        apply(&mut fb);
        assert!(fb.glow.is_empty());
    }
    #[test]
    fn foreground_occlusion_removes_a_hidden_emitter() {
        let mut fb = Framebuffer::new(8, 8);
        fb.enable_glow(true);
        fb.drawing_glow = 255;
        fb.set_pixel(4, 4, 3., [0, 255, 255]);
        fb.drawing_glow = 0;
        fb.set_pixel(4, 4, 2., [100, 100, 100]);
        apply(&mut fb);
        assert!(fb.glow.iter().all(|&v| v == 0));
    }
}
