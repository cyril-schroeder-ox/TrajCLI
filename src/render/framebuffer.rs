use image::{RgbImage, RgbaImage};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
#[cfg(test)]
use ratatui::style::Style;
#[cfg(test)]
use ratatui::text::{Line, Span};
#[cfg(test)]
use ratatui::widgets::Paragraph;
use ratatui::widgets::Widget;

/// Weighted blended transparency scratch, allocated only for translucent pixels.
/// Reused between frames; bounded by the viewport, independent of fragment count.
pub(super) struct Transparency {
    pub accum: Vec<[f32; 4]>,
    pub reveal: Vec<f32>,
    pub nearest: Vec<f32>,
    coverage: Vec<u8>,
}
/// RGB pixel framebuffer with z-buffer for software rasterization.
///
/// Pixel coordinates: (0,0) is top-left, x increases right, y increases down.
/// The framebuffer dimensions are in *pixels*, not terminal cells.
/// For half-block rendering each terminal row maps to 2 pixel rows,
/// so `height` should typically be `terminal_rows * 2`.
pub struct Framebuffer {
    pub(super) raster: Option<Box<super::hd::RasterScratch>>,
    pub width: usize,
    pub height: usize,
    /// RGB color per pixel, row-major: index = y * width + x
    pub color: Vec<[u8; 3]>,
    /// Depth (z) per pixel for z-buffer tests. Smaller z = closer to viewer.
    /// Uses f32 to halve memory bandwidth for depth operations and improve
    /// cache utilization (~7 decimal digits is more than enough for screen-space z).
    pub depth: Vec<f32>,
    /// Reused only when silhouette outlines are enabled.
    pub outline: Vec<bool>,
    context: Vec<bool>,
    pub(crate) drawing_context: bool,
    /// Undithered fragment depths for silhouettes of translucent geometry.
    pub(super) geometry_depth: Vec<f32>,
    pub(super) transparency: Option<Transparency>,
    pub(super) accumulating: bool,
    resolved: bool,
    pub(super) dither: bool,
    pub(super) glow: Vec<u8>,
    pub(super) drawing_glow: u8,
    pub(super) glow_resolved: bool,
    pub(super) glow_scratch: Option<Box<super::glow::Scratch>>,
}

/// A triangle in screen space, ready for rasterization.
#[allow(dead_code)]
pub struct Triangle {
    /// Three vertices in screen-space [x, y, z].
    /// x,y are pixel coordinates; z is depth for z-buffering.
    pub verts: [[f64; 3]; 3],
    /// Base RGB color before shading is applied.
    pub color: [u8; 3],
    /// Unit face normal in world/view space for Lambert shading.
    pub normal: [f64; 3],
}

impl Framebuffer {
    /// Create a new framebuffer initialized to black with infinite depth.
    ///
    /// Width and height are clamped to at least 1 to avoid creating an empty
    /// framebuffer where any `set_pixel` call would panic with index-out-of-bounds.
    pub fn new(width: usize, height: usize) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let n = width * height;
        Self {
            raster: None,
            width,
            height,
            color: vec![[0, 0, 0]; n],
            depth: vec![f32::INFINITY; n],
            outline: Vec::new(),
            context: Vec::new(),
            drawing_context: false,
            geometry_depth: Vec::new(),
            transparency: None,
            accumulating: false,
            resolved: false,
            dither: false,
            glow: Vec::new(),
            drawing_glow: 0,
            glow_resolved: false,
            glow_scratch: None,
        }
    }

    /// Reset the framebuffer to black pixels and infinite depth.
    pub fn clear(&mut self) {
        self.resolved = false;
        self.accumulating = false;
        self.color.fill([0, 0, 0]);
        self.depth.fill(f32::INFINITY);
        self.outline.clear();
        self.context.clear();
        self.drawing_context = false;
        self.geometry_depth.fill(f32::INFINITY);
        self.glow.fill(0);
        self.drawing_glow = 0;
        self.glow_resolved = false;
    }

    /// Reuse allocated pixel/depth storage when the viewport dimensions change.
    pub fn resize_and_clear(&mut self, width: usize, height: usize) {
        self.width = width.max(1);
        self.height = height.max(1);
        self.color.resize(self.width * self.height, [0, 0, 0]);
        self.depth.resize(self.width * self.height, f32::INFINITY);
        self.clear();
    }

    pub(super) fn enable_geometry_depth(&mut self, enabled: bool) {
        if enabled {
            self.geometry_depth
                .resize(self.width * self.height, f32::INFINITY);
        } else {
            self.geometry_depth.clear();
        }
    }
    pub(super) fn enable_glow(&mut self, enabled: bool) {
        if enabled {
            self.glow.resize(self.width * self.height, 0);
        } else {
            self.glow.clear();
        }
    }
    pub fn sample_depth(&self, index: usize) -> f32 {
        let depth = self.depth[index];
        if depth.is_finite() {
            depth
        } else if self.glow_resolved && self.glow.get(index).is_some_and(|&v| v >= 3) {
            f32::MAX / 4.0
        } else {
            depth
        }
    }
    pub fn is_context(&self, index: usize) -> bool {
        self.context.get(index).copied().unwrap_or(false)
    }
    pub(crate) fn begin_context(&mut self) {
        self.context.resize(self.depth.len(), false);
        self.drawing_context = true;
    }
    pub fn is_outline(&self, index: usize) -> bool {
        self.outline.get(index).copied().unwrap_or(false)
    }

    /// Set a single pixel if it passes the z-buffer test.
    #[inline]
    pub(super) fn set_pixel(&mut self, x: usize, y: usize, z: f32, color: [u8; 3]) {
        let idx = y * self.width + x;
        if let Some(d) = self.geometry_depth.get_mut(idx) {
            *d = d.min(z);
        }
        if z < self.depth[idx] {
            self.depth[idx] = z;
            self.color[idx] = color;
            if let Some(context) = self.context.get_mut(idx) {
                *context = self.drawing_context;
            }
            if let Some(glow) = self.glow.get_mut(idx) {
                *glow = self.drawing_glow;
            }
            if self.resolved
                && let Some(t) = self.transparency.as_mut()
            {
                t.coverage[idx] = 255;
            }
        }
    }

    pub(super) fn begin_transparency(&mut self) {
        let count = self.width * self.height;
        let t = self.transparency.get_or_insert_with(|| Transparency {
            accum: Vec::new(),
            reveal: Vec::new(),
            nearest: Vec::new(),
            coverage: Vec::new(),
        });
        t.accum.resize(count, [0.0; 4]);
        t.accum.fill([0.0; 4]);
        t.reveal.resize(count, 1.0);
        t.reveal.fill(1.0);
        t.nearest.resize(count, f32::INFINITY);
        t.nearest.fill(f32::INFINITY);
        t.coverage.resize(count, 0);
        t.coverage.fill(0);
        self.accumulating = true;
    }
    #[inline]
    pub(super) fn blend_pixel(&mut self, x: usize, y: usize, z: f32, color: [u8; 3], opacity: f64) {
        if opacity <= 0.0 {
            return;
        }
        if opacity >= 1.0 {
            self.set_pixel(x, y, z, color);
            return;
        }
        let index = y * self.width + x;
        if let Some(d) = self.geometry_depth.get_mut(index) {
            *d = d.min(z);
        }
        if z >= self.depth[index] {
            return;
        }
        if self.dither {
            const BAYER: [[u8; 4]; 4] =
                [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
            if opacity * 16.0 > f64::from(BAYER[y % 4][x % 4]) + 0.5 {
                self.set_pixel(x, y, z, color);
            }
            return;
        }
        if let Some(glow) = self.glow.get_mut(index) {
            *glow = (*glow).max((f64::from(self.drawing_glow) * opacity).round() as u8);
        }
        let t = self
            .transparency
            .as_mut()
            .expect("transparent pass initialized");
        let alpha = opacity as f32;
        let weight = alpha / (1.0 + z.max(0.0) * 0.01);
        for (c, value) in color.iter().enumerate() {
            t.accum[index][c] += f32::from(*value) * weight;
        }
        t.accum[index][3] += weight;
        t.reveal[index] *= 1.0 - alpha;
        t.nearest[index] = t.nearest[index].min(z);
    }
    pub(super) fn finish_transparency(&mut self) {
        let Some(t) = self.transparency.as_mut() else {
            return;
        };
        for i in 0..self.depth.len() {
            let opaque = self.depth[i].is_finite();
            if t.accum[i][3] > 0.0 {
                let alpha = 1.0 - t.reveal[i];
                self.color[i] = std::array::from_fn(|c| {
                    ((t.accum[i][c] / t.accum[i][3]) * alpha
                        + f32::from(self.color[i][c]) * t.reveal[i])
                        .clamp(0.0, 255.0) as u8
                });
                t.coverage[i] = if opaque {
                    255
                } else {
                    (255.0 * alpha).round() as u8
                };
                self.depth[i] = self.depth[i].min(t.nearest[i]);
            } else {
                t.coverage[i] = if opaque { 255 } else { 0 };
            }
        }
        self.accumulating = false;
        self.resolved = true;
    }
    pub(super) fn coverage(&self, index: usize) -> u8 {
        let base = if self.resolved {
            self.transparency.as_ref().unwrap().coverage[index]
        } else if self.depth[index].is_finite() {
            255
        } else {
            0
        };
        if self.glow_resolved {
            let halo = self.glow.get(index).copied().unwrap_or(0);
            (u16::from(base) + u16::from(halo) * (255 - u16::from(base)) / 255).min(255) as u8
        } else {
            base
        }
    }

    /// Convenience wrapper around `rasterize_triangle_depth` for tests.
    /// See that method for shading details.
    #[cfg(test)]
    pub fn rasterize_triangle(&mut self, tri: &Triangle, light_dir: [f64; 3]) {
        self.rasterize_triangle_depth(tri, light_dir);
    }

    /// Rasterize a triangle with Lambert shading and z-buffering.
    ///
    /// `light_dir` should be a *unit* vector pointing toward the light source.
    /// The triangle's `normal` is expected to be a unit vector as well.
    ///
    /// Shading uses two-sided half-Lambert wrap lighting with an ambient term.
    /// Depth fog is handled separately via [`apply_depth_tint`] as a post-pass.
    #[allow(dead_code)]
    pub fn rasterize_triangle_depth(&mut self, tri: &Triangle, light_dir: [f64; 3]) {
        if !tri.verts.iter().flatten().all(|x| x.is_finite()) {
            return;
        }
        let shaded = crate::materials::Material::MATTE.shade(tri.color, tri.normal, true);
        let _ = light_dir;

        // --- Extract vertices ---
        let [v0, v1, v2] = tri.verts;

        // --- Bounding box (clamped to framebuffer) ---
        let min_x = v0[0].min(v1[0]).min(v2[0]).floor() as isize;
        let max_x = v0[0].max(v1[0]).max(v2[0]).ceil() as isize;
        let min_y = v0[1].min(v1[1]).min(v2[1]).floor() as isize;
        let max_y = v0[1].max(v1[1]).max(v2[1]).ceil() as isize;

        let min_x = min_x.max(0) as usize;
        let max_x = max_x.max(0).min(self.width as isize - 1) as usize;
        let min_y = min_y.max(0) as usize;
        let max_y = max_y.max(0).min(self.height as isize - 1) as usize;

        // Triangle entirely off-screen
        if min_x > max_x || min_y > max_y {
            return;
        }

        // --- Precompute barycentric denominator ---
        // For vertices A(v0), B(v1), C(v2), the signed area * 2:
        //   denom = (B.y - C.y)*(A.x - C.x) + (C.x - B.x)*(A.y - C.y)
        let denom = (v1[1] - v2[1]) * (v0[0] - v2[0]) + (v2[0] - v1[0]) * (v0[1] - v2[1]);
        if denom.abs() < 1e-12 {
            return; // degenerate triangle
        }
        let inv_denom = 1.0 / denom;

        // --- Precompute x-step and y-offset terms for barycentric coords ---
        // u = u_x_step * (pf_x - v2[0]) + u_y
        // v = v_x_step * (pf_x - v2[0]) + v_y
        // where u_y, v_y depend only on pf_y (constant per scanline).
        let u_x_step = (v1[1] - v2[1]) * inv_denom;
        let v_x_step = (v2[1] - v0[1]) * inv_denom;
        let u_y_coeff = (v2[0] - v1[0]) * inv_denom;
        let v_y_coeff = (v0[0] - v2[0]) * inv_denom;

        // --- Rasterize pixels in bounding box ---
        for py in min_y..=max_y {
            let pf_y = py as f64 + 0.5; // pixel center
            let dy = pf_y - v2[1];
            let u_y = u_y_coeff * dy;
            let v_y = v_y_coeff * dy;

            for px in min_x..=max_x {
                let pf_x = px as f64 + 0.5; // pixel center
                let dx = pf_x - v2[0];

                // Barycentric coordinates (hoisted: 3 muls + 3 adds vs 8 muls + 6 adds)
                let u = u_x_step * dx + u_y;
                let v = v_x_step * dx + v_y;
                let w = 1.0 - u - v;

                // Inside test (with a tiny epsilon for edge cases)
                if u >= -1e-6 && v >= -1e-6 && w >= -1e-6 {
                    // Interpolate z (computed in f64 for precision, stored as f32)
                    let z = u * v0[2] + v * v1[2] + w * v2[2];
                    self.set_pixel(px, py, z as f32, shaded);
                }
            }
        }
    }

    /// Apply a depth-based color tint to all rasterized pixels in the framebuffer.
    ///
    /// This is a post-pass that runs after all geometry has been rasterized.
    /// For each pixel with a valid depth (not `f32::INFINITY`), its color is
    /// lerped toward `fog_color` based on how far it is from the camera:
    ///
    /// - Nearest pixels (z == z_min) keep their original color
    /// - Farthest pixels (z == z_max) are blended most toward `fog_color`
    /// - The `fog_strength` parameter (0.0..=1.0) controls the maximum blend
    ///
    /// Background pixels (depth == INFINITY) remain unchanged (black).
    pub fn apply_depth_tint(&mut self, fog_color: [u8; 3], fog_strength: f64) {
        // Find z_min and z_max across all valid (non-background) pixels.
        let mut z_min = f32::INFINITY;
        let mut z_max = f32::NEG_INFINITY;
        for &d in &self.depth {
            if d < f32::INFINITY {
                if d < z_min {
                    z_min = d;
                }
                if d > z_max {
                    z_max = d;
                }
            }
        }

        // No valid pixels, or all at the same depth — nothing to tint.
        let z_range = z_max - z_min;
        if z_range.abs() < 1e-6 {
            return;
        }

        let inv_range = 1.0 / z_range;

        for i in 0..self.depth.len() {
            let d = self.depth[i];
            if d >= f32::INFINITY {
                continue; // background pixel — leave black
            }
            let t = ((d - z_min) * inv_range).clamp(0.0, 1.0);
            let blend = t as f64 * fog_strength;
            let coverage = f64::from(self.coverage(i)) / 255.0;
            let c = &mut self.color[i];
            c[0] = (c[0] as f64 + (fog_color[0] as f64 * coverage - c[0] as f64) * blend)
                .clamp(0.0, 255.0) as u8;
            c[1] = (c[1] as f64 + (fog_color[1] as f64 * coverage - c[1] as f64) * blend)
                .clamp(0.0, 255.0) as u8;
            c[2] = (c[2] as f64 + (fog_color[2] as f64 * coverage - c[2] as f64) * blend)
                .clamp(0.0, 255.0) as u8;
        }
    }

    /// Cohen-Sutherland line clipping against framebuffer bounds [0, width) x [0, height).
    ///
    /// Returns `Some((clipped_p1, clipped_p2))` with z interpolated at clipped
    /// endpoints, or `None` if the line is entirely outside the framebuffer.
    fn clip_line_3d(&self, p1: [f64; 3], p2: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
        // Outcode bit flags
        const INSIDE: u8 = 0b0000;
        const LEFT: u8 = 0b0001;
        const RIGHT: u8 = 0b0010;
        const BOTTOM: u8 = 0b0100;
        const TOP: u8 = 0b1000;

        let x_min = 0.0_f64;
        let y_min = 0.0_f64;
        let x_max = (self.width as f64) - 1.0;
        let y_max = (self.height as f64) - 1.0;

        let outcode = |x: f64, y: f64| -> u8 {
            let mut code = INSIDE;
            if x < x_min {
                code |= LEFT;
            } else if x > x_max {
                code |= RIGHT;
            }
            if y < y_min {
                code |= TOP;
            } else if y > y_max {
                code |= BOTTOM;
            }
            code
        };

        let mut x0 = p1[0];
        let mut y0 = p1[1];
        let mut z0 = p1[2];
        let mut x1 = p2[0];
        let mut y1 = p2[1];
        let mut z1 = p2[2];

        let mut code0 = outcode(x0, y0);
        let mut code1 = outcode(x1, y1);

        loop {
            if (code0 | code1) == INSIDE {
                // Both inside — accept
                return Some(([x0, y0, z0], [x1, y1, z1]));
            }
            if (code0 & code1) != INSIDE {
                // Both on same side — trivial reject
                return None;
            }

            // Pick the endpoint that is outside
            let code_out = if code0 != INSIDE { code0 } else { code1 };

            // Find intersection with clip boundary
            let dx = x1 - x0;
            let dy = y1 - y0;

            let (x, y, t);
            if (code_out & TOP) != 0 {
                // Clip against top edge (y_min)
                t = (y_min - y0) / dy;
                x = x0 + dx * t;
                y = y_min;
            } else if (code_out & BOTTOM) != 0 {
                // Clip against bottom edge (y_max)
                t = (y_max - y0) / dy;
                x = x0 + dx * t;
                y = y_max;
            } else if (code_out & RIGHT) != 0 {
                // Clip against right edge (x_max)
                t = (x_max - x0) / dx;
                x = x_max;
                y = y0 + dy * t;
            } else {
                // Clip against left edge (x_min)
                t = (x_min - x0) / dx;
                x = x_min;
                y = y0 + dy * t;
            }

            // Interpolate z at the clipped point
            let z = z0 + (z1 - z0) * t;

            if code_out == code0 {
                x0 = x;
                y0 = y;
                z0 = z;
                code0 = outcode(x0, y0);
            } else {
                x1 = x;
                y1 = y;
                z1 = z;
                code1 = outcode(x1, y1);
            }
        }
    }

    /// Draw a 3D line with Bresenham's algorithm and z-interpolation.
    ///
    /// Useful for wireframe and ball-and-stick rendering modes.
    /// `p1` and `p2` are `[x, y, z]` in screen/pixel space.
    /// Uses Cohen-Sutherland clipping to avoid long Bresenham walks for
    /// mostly off-screen lines.
    pub fn draw_line_3d(&mut self, p1: [f64; 3], p2: [f64; 3], color: [u8; 3]) {
        if !p1.iter().chain(p2.iter()).all(|x| x.is_finite()) {
            return;
        }
        // Clip the line to framebuffer bounds before rasterizing.
        let (cp1, cp2) = match self.clip_line_3d(p1, p2) {
            Some(clipped) => clipped,
            None => return,
        };

        let mut x0 = cp1[0].round() as isize;
        let mut y0 = cp1[1].round() as isize;
        let x1 = cp2[0].round() as isize;
        let y1 = cp2[1].round() as isize;

        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx: isize = if x0 < x1 { 1 } else { -1 };
        let sy: isize = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        // Total Manhattan-ish distance for z interpolation
        let total_steps = dx.max(-dy) as f64;

        loop {
            // Compute interpolation parameter t
            let t = if total_steps > 0.0 {
                let from_start_x = (x0 - cp1[0].round() as isize).unsigned_abs() as f64;
                let from_start_y = (y0 - cp1[1].round() as isize).unsigned_abs() as f64;
                from_start_x.max(from_start_y) / total_steps
            } else {
                0.0
            };
            let z = (cp1[2] * (1.0 - t) + cp2[2] * t) as f32;

            // After clipping, all pixels should be in bounds, but guard anyway
            if x0 >= 0 && y0 >= 0 && (x0 as usize) < self.width && (y0 as usize) < self.height {
                self.set_pixel(x0 as usize, y0 as usize, z, color);
            }

            if x0 == x1 && y0 == y1 {
                break;
            }

            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draw a 3D dashed line with z-interpolation.
    ///
    /// Like [`draw_line_3d`] but alternates between drawing (`dash_len` pixels)
    /// and skipping (`gap_len` pixels) based on accumulated pixel distance
    /// along the line.  Z-interpolation is maintained throughout so that the
    /// dashed segments interact correctly with the z-buffer.
    /// Uses Cohen-Sutherland clipping to avoid long Bresenham walks for
    /// mostly off-screen lines.
    pub fn draw_dashed_line_3d(
        &mut self,
        p1: [f64; 3],
        p2: [f64; 3],
        color: [u8; 3],
        dash_len: f64,
        gap_len: f64,
    ) {
        // Guard: if cycle is zero, non-finite, or either length is negative,
        // fall back to a solid line to avoid NaN from `accumulated % 0.0`.
        let cycle = dash_len + gap_len;
        if cycle <= 0.0 || !cycle.is_finite() || dash_len < 0.0 || gap_len < 0.0 {
            self.draw_line_3d(p1, p2, color);
            return;
        }

        // Clip the line to framebuffer bounds before rasterizing.
        let (cp1, cp2) = match self.clip_line_3d(p1, p2) {
            Some(clipped) => clipped,
            None => return,
        };

        let mut x0 = cp1[0].round() as isize;
        let mut y0 = cp1[1].round() as isize;
        let x1 = cp2[0].round() as isize;
        let y1 = cp2[1].round() as isize;

        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx: isize = if x0 < x1 { 1 } else { -1 };
        let sy: isize = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        // Total Manhattan-ish distance for z interpolation.
        let total_steps = dx.max(-dy) as f64;

        let mut accumulated: f64 = 0.0;
        let mut prev_x = x0;
        let mut prev_y = y0;

        loop {
            // Compute interpolation parameter t for z.
            let t = if total_steps > 0.0 {
                let from_start_x = (x0 - cp1[0].round() as isize).unsigned_abs() as f64;
                let from_start_y = (y0 - cp1[1].round() as isize).unsigned_abs() as f64;
                from_start_x.max(from_start_y) / total_steps
            } else {
                0.0
            };
            let z = (cp1[2] * (1.0 - t) + cp2[2] * t) as f32;

            // Accumulate Euclidean distance from previous pixel.
            let step_dx = (x0 - prev_x) as f64;
            let step_dy = (y0 - prev_y) as f64;
            accumulated += (step_dx * step_dx + step_dy * step_dy).sqrt();
            prev_x = x0;
            prev_y = y0;

            // Determine if we are in a dash or gap segment.
            let phase = accumulated % cycle;
            let drawing = phase < dash_len;

            // After clipping, all pixels should be in bounds, but guard anyway
            if drawing
                && x0 >= 0
                && y0 >= 0
                && (x0 as usize) < self.width
                && (y0 as usize) < self.height
            {
                self.set_pixel(x0 as usize, y0 as usize, z, color);
            }

            if x0 == x1 && y0 == y1 {
                break;
            }

            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draw a 3D line with the given pixel thickness.
    ///
    /// For each pixel along the main Bresenham line, a filled circle of the
    /// given radius (`thickness / 2`) is drawn perpendicular to the line so
    /// that the resulting stroke has the requested width.  For `thickness`
    /// values <= 1.0 this falls back to the regular single-pixel `draw_line_3d`.
    pub fn draw_thick_line_3d(
        &mut self,
        p1: [f64; 3],
        p2: [f64; 3],
        color: [u8; 3],
        thickness: f64,
    ) {
        if !p1.iter().chain(p2.iter()).all(|x| x.is_finite()) {
            return;
        }
        if thickness <= 1.0 {
            self.draw_line_3d(p1, p2, color);
            return;
        }

        let half = thickness / 2.0;

        // Direction vector in screen-space (xy only).
        let dx = p2[0] - p1[0];
        let dy = p2[1] - p1[1];
        let len = (dx * dx + dy * dy).sqrt();

        if len < 1e-6 {
            // Degenerate (zero-length) line – just draw a dot.
            self.draw_circle_z(p1[0], p1[1], p1[2], half, color);
            return;
        }

        // Perpendicular unit vector in screen-space.
        let px = -dy / len;
        let py = dx / len;

        // Draw the line at several perpendicular offsets to fill out the
        // thickness.  Step size of 0.5 gives smooth coverage.
        let steps = (half / 0.5).ceil() as isize;
        for i in -steps..=steps {
            let offset = i as f64 * 0.5;
            if offset * offset > half * half {
                continue;
            }
            let off_p1 = [p1[0] + px * offset, p1[1] + py * offset, p1[2]];
            let off_p2 = [p2[0] + px * offset, p2[1] + py * offset, p2[2]];
            self.draw_line_3d(off_p1, off_p2, color);
        }
    }

    /// Draw a filled circle at pixel coordinates `(cx, cy)` with the given radius and color.
    #[cfg(test)]
    pub fn draw_circle(&mut self, cx: f64, cy: f64, radius: f64, color: [u8; 3]) {
        self.draw_circle_z(cx, cy, 0.0, radius, color);
    }

    /// Convert this framebuffer's pixel data into an `image::RgbImage`.
    ///
    /// The resulting image has the same width and height as the framebuffer,
    /// with each pixel's RGB channels copied directly.  This is used by the
    /// ratatui-image integration to send the framebuffer to the terminal via
    /// Sixel, Kitty, or other graphics protocols.
    /// Display-only gain. Identity is free; one tiny LUT and no pixel allocation.
    /// Background zeroes and black outlines stay black; depth and alpha are untouched.
    pub fn apply_brightness(&mut self, gain: f64) {
        if gain == 1.0 || !gain.is_finite() {
            return;
        }
        let gain = gain.clamp(0.25, 3.0);
        let table: [u8; 256] = std::array::from_fn(|i| (i as f64 * gain).round().min(255.0) as u8);
        for pixel in &mut self.color {
            for channel in pixel {
                *channel = table[usize::from(*channel)];
            }
        }
    }

    pub fn to_rgb_image_with_background(&self, background: [u8; 3]) -> RgbImage {
        let mut image = self.to_rgb_image();
        for (i, pixel) in image.pixels_mut().enumerate() {
            let alpha = f64::from(self.coverage(i)) / 255.0;
            pixel.0 = std::array::from_fn(|c| {
                (f64::from(self.color[i][c]) + f64::from(background[c]) * (1.0 - alpha))
                    .clamp(0.0, 255.0) as u8
            });
        }
        image
    }

    pub fn to_rgb_image(&self) -> RgbImage {
        let mut img = RgbImage::new(self.width as u32, self.height as u32);
        for y in 0..self.height {
            for x in 0..self.width {
                let c = self.color[y * self.width + x];
                img.put_pixel(x as u32, y as u32, image::Rgb(c));
            }
        }
        img
    }

    /// Convert this framebuffer into an `image::RgbaImage` with transparency.
    ///
    /// Background pixels (depth == INFINITY, color == black) get alpha = 0 so
    /// the terminal background shows through.  Drawn pixels get alpha = 255.
    pub fn to_rgba_image(&self) -> RgbaImage {
        let mut img = RgbaImage::new(self.width as u32, self.height as u32);
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = y * self.width + x;
                let c = self.color[idx];
                let alpha = self.coverage(idx);
                let c = if alpha > 0 && alpha < 255 {
                    c.map(|value| (u32::from(value) * 255 / u32::from(alpha)).min(255) as u8)
                } else {
                    c
                };
                img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], alpha]));
            }
        }
        img
    }

    /// Draw a filled circle with a specific z-depth for z-buffer testing.
    ///
    /// Pixels at the center of the circle are written at `z`; pixels at the
    /// edge are also written at `z` (flat disk). For a sphere-like appearance,
    /// callers can submit multiple concentric circles with varying z.
    pub fn draw_circle_z(&mut self, cx: f64, cy: f64, z: f64, radius: f64, color: [u8; 3]) {
        if ![cx, cy, z, radius].iter().all(|x| x.is_finite()) {
            return;
        }
        let ix_min = ((cx - radius).floor() as isize).max(0) as usize;
        let ix_max = ((cx + radius).ceil() as isize)
            .max(0)
            .min(self.width as isize - 1) as usize;
        let iy_min = ((cy - radius).floor() as isize).max(0) as usize;
        let iy_max = ((cy + radius).ceil() as isize)
            .max(0)
            .min(self.height as isize - 1) as usize;

        // Circle entirely off-screen
        if ix_min > ix_max || iy_min > iy_max {
            return;
        }

        let r_sq = radius * radius;

        for py in iy_min..=iy_max {
            let dy = py as f64 + 0.5 - cy;
            let dy_sq = dy * dy;
            if dy_sq > r_sq {
                continue;
            }
            for px in ix_min..=ix_max {
                let dx = px as f64 + 0.5 - cx;
                if dx * dx + dy_sq <= r_sq {
                    self.set_pixel(px, py, z as f32, color);
                }
            }
        }
    }
}

/// Quantize a single color channel by rounding to the nearest multiple of
/// `step`.  This reduces the number of distinct RGB triples in the output so
/// that more adjacent cells share the same color and get merged into longer
/// runs, dramatically cutting the number of ANSI escape sequences emitted per
/// frame.
///
/// A `step` of 1 is a no-op (full precision).  A `step` of 8 reduces 256
/// levels to 32 distinct values -- visually almost imperceptible but can cut
/// the span count (and therefore terminal output size) by 3-5x.
#[inline]
#[cfg(test)]
fn quantize_channel(v: u8, step: u8) -> u8 {
    if step <= 1 {
        return v;
    }
    let half = step / 2;
    // Round to nearest multiple of `step`, clamped to 255.
    let q = ((v as u16 + half as u16) / step as u16) * step as u16;
    q.min(255) as u8
}

/// Quantize an RGB triple.  Black `[0,0,0]` is kept exactly black so that the
/// blank-cell optimisation still fires.
#[inline]
#[cfg(test)]
fn quantize_color(c: [u8; 3], step: u8) -> [u8; 3] {
    if c == [0, 0, 0] {
        return c;
    }
    let q = [
        quantize_channel(c[0], step),
        quantize_channel(c[1], step),
        quantize_channel(c[2], step),
    ];
    // Avoid rounding a near-black color *to* black, which would make it
    // invisible.  Clamp to at least `step` in the brightest channel.
    if q == [0, 0, 0] {
        [step, step, step]
    } else {
        q
    }
}

/// Convert a [`Framebuffer`] into a ratatui [`Paragraph`] widget using half-block characters.
///
/// Each terminal row maps to two pixel rows:
/// - Top pixel  -> foreground color
/// - Bottom pixel -> background color
/// - Character: `'▀'` (upper half block, U+2580)
///
/// Consecutive cells with identical (fg, bg) pairs are merged into a single
/// [`Span`] to reduce the number of styled segments ratatui needs to process.
///
/// Color quantization is available via `quant_step` but currently disabled
/// (`quant_step = 1`, a no-op).  Set it to e.g. 4 or 8 to reduce distinct
/// colors and increase run-length merging at the expense of color precision.
#[cfg(test)]
pub fn framebuffer_to_widget(fb: &Framebuffer) -> Paragraph<'static> {
    // Quantization step: 4 gives 64 levels per channel -- preserves smooth
    // shading gradients while still merging runs.  Use 1 (no quantization)
    // for tiny framebuffers where output is already small.
    let quant_step: u8 = 1;

    let term_rows = fb.height.div_ceil(2);
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(term_rows);

    for tr in 0..term_rows {
        let top_row = tr * 2;
        let bot_row = top_row + 1;

        let mut spans: Vec<Span<'static>> = Vec::new();

        // We classify each cell into one of 4 cases and track runs of same type
        // Case 0: blank (both black) → space, no styling (terminal bg shows through)
        // Case 1: both have color → '▀' with fg=top, bg=bottom
        // Case 2: top only → '▀' with fg=top, bg=Reset
        // Case 3: bottom only → '▄' with fg=bottom, bg=Reset
        #[derive(PartialEq, Clone, Copy)]
        enum CellKind {
            Blank,
            Both([u8; 3], [u8; 3]),
            TopOnly([u8; 3]),
            BotOnly([u8; 3]),
        }

        let mut run_text = String::new();
        let mut run_kind = CellKind::Blank;
        let mut run_started = false;

        let flush = |spans: &mut Vec<Span<'static>>, text: &str, kind: &CellKind| {
            if text.is_empty() {
                return;
            }
            let style = match kind {
                CellKind::Blank => Style::default(),
                CellKind::Both(top, bot) => Style::default()
                    .fg(Color::Rgb(top[0], top[1], top[2]))
                    .bg(Color::Rgb(bot[0], bot[1], bot[2])),
                CellKind::TopOnly(top) => Style::default().fg(Color::Rgb(top[0], top[1], top[2])),
                CellKind::BotOnly(bot) => Style::default().fg(Color::Rgb(bot[0], bot[1], bot[2])),
            };
            spans.push(Span::styled(text.to_string(), style));
        };

        for col in 0..fb.width {
            let top = quantize_color(fb.color[top_row * fb.width + col], quant_step);
            let bot = if bot_row < fb.height {
                quantize_color(fb.color[bot_row * fb.width + col], quant_step)
            } else {
                [0, 0, 0]
            };

            let top_black = top == [0, 0, 0];
            let bot_black = bot == [0, 0, 0];

            let kind = if top_black && bot_black {
                CellKind::Blank
            } else if !top_black && !bot_black {
                CellKind::Both(top, bot)
            } else if !top_black {
                CellKind::TopOnly(top)
            } else {
                CellKind::BotOnly(bot)
            };

            if run_started && kind == run_kind {
                match kind {
                    CellKind::Blank => run_text.push(' '),
                    CellKind::Both(..) | CellKind::TopOnly(_) => run_text.push('\u{2580}'),
                    CellKind::BotOnly(_) => run_text.push('\u{2584}'),
                }
            } else {
                if run_started {
                    flush(&mut spans, &run_text, &run_kind);
                }
                run_text.clear();
                match kind {
                    CellKind::Blank => run_text.push(' '),
                    CellKind::Both(..) | CellKind::TopOnly(_) => run_text.push('\u{2580}'),
                    CellKind::BotOnly(_) => run_text.push('\u{2584}'),
                }
                run_kind = kind;
                run_started = true;
            }
        }

        if run_started {
            flush(&mut spans, &run_text, &run_kind);
        }

        lines.push(Line::from(spans));
    }

    Paragraph::new(lines)
}

/// Convert a [`Framebuffer`] rendered at braille resolution into a ratatui
/// [`Paragraph`] widget using colored Unicode braille characters.
///
/// The framebuffer is expected to have dimensions `(cols * 2, rows * 4)` where
/// `cols` and `rows` are the target terminal cell dimensions.  Each terminal
/// cell maps to a 2x4 block of pixels.  Non-black pixels become "on" braille
/// dots; their average RGB color is used as the cell's foreground color.
///
/// This gives 4x the spatial resolution of half-block rendering at the cost of
/// per-cell (rather than per-pixel) coloring.
///
/// Writes directly to terminal cells, avoiding per-run strings and Paragraph
/// layout. Ratatui still diffs the complete buffer before writing to the terminal.
pub fn framebuffer_to_braille_widget(fb: &Framebuffer, depth_window: f32) -> TextWidget<'_> {
    TextWidget {
        fb,
        glyph: TextGlyph::Braille,
        depth_window,
        truecolor: true,
    }
}

/// ASCII molecular viewport. Geometry coverage chooses the density character;
/// shading/color come from the same software framebuffer as the Braille path.
pub fn framebuffer_to_ascii_widget(fb: &Framebuffer, depth_window: f32) -> TextWidget<'_> {
    TextWidget {
        fb,
        glyph: TextGlyph::Ascii,
        depth_window,
        truecolor: true,
    }
}

pub fn framebuffer_to_blocks_widget(fb: &Framebuffer, depth_window: f32) -> TextWidget<'_> {
    TextWidget {
        fb,
        glyph: TextGlyph::Blocks,
        depth_window,
        truecolor: true,
    }
}

pub fn framebuffer_to_octant_widget(fb: &Framebuffer, depth_window: f32) -> TextWidget<'_> {
    TextWidget {
        fb,
        glyph: TextGlyph::Octant,
        depth_window,
        truecolor: true,
    }
}

#[derive(Clone, Copy)]
enum TextGlyph {
    Braille,
    Octant,
    Ascii,
    Blocks,
}

pub struct TextWidget<'a> {
    fb: &'a Framebuffer,
    glyph: TextGlyph,
    depth_window: f32,
    pub truecolor: bool,
}

fn block_character(bits: u8) -> char {
    // Two raster rows per quadrant retain the same camera scale as Braille.
    const QUADRANTS: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];
    let mask = usize::from(bits & 0x03 != 0)
        | (usize::from(bits & 0x18 != 0) << 1)
        | (usize::from(bits & 0x44 != 0) << 2)
        | (usize::from(bits & 0xa0 != 0) << 3);
    QUADRANTS[mask]
}

impl Widget for TextWidget<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let fb = self.fb;
        let clipped = area.intersection(buffer.area);
        const BITS: [[u8; 2]; 4] = [[1, 8], [2, 16], [4, 32], [64, 128]];
        for y in clipped.y..clipped.bottom() {
            let py = usize::from(y - area.y) * 4;
            for x in clipped.x..clipped.right() {
                let px = usize::from(x - area.x) * 2;
                let cell = &mut buffer[(x, y)];
                cell.reset();
                if px >= fb.width || py >= fb.height {
                    continue;
                }
                let rows = 4.min(fb.height - py);
                let cols = 2.min(fb.width - px);
                let mut nearest = f32::INFINITY;
                let mut nearest_body = f32::INFINITY;
                for dy in 0..rows {
                    let start = (py + dy) * fb.width + px;
                    for dx in 0..cols {
                        let depth = fb.sample_depth(start + dx);
                        nearest = nearest.min(depth);
                        if !fb.is_outline(start + dx) && !fb.is_context(start + dx) {
                            nearest_body = nearest_body.min(depth);
                        }
                    }
                }
                if !nearest.is_finite() {
                    continue;
                }
                let body = nearest_body.is_finite();
                let far = if body { nearest_body } else { nearest } + self.depth_window.max(0.001);
                let mut bits = 0;
                let mut sum = [0u32; 3];
                let mut count = 0;
                let mut coverage = 0;
                for (dy, row_bits) in BITS.iter().enumerate().take(rows) {
                    let start = (py + dy) * fb.width + px;
                    for (dx, &bit) in row_bits.iter().enumerate().take(cols) {
                        let i = start + dx;
                        let rgb = fb.color[i];
                        if fb.sample_depth(i).is_finite() && (!body || !fb.is_outline(i)) {
                            // A mixed text cell has one foreground colour:
                            // reserve background gaps for the black silhouette.
                            // Pixel occlusion is already resolved. Restrict
                            // colour averaging to the nearest band, never
                            // geometry: slopes otherwise acquire striped holes.
                            // Keep box coverage, but let molecular samples set
                            // the shared foreground colour in a mixed cell.
                            bits |= bit;
                            coverage += 1;
                            if fb.sample_depth(i) <= far && (!body || !fb.is_context(i)) {
                                for c in 0..3 {
                                    sum[c] += u32::from(rgb[c]);
                                }
                                count += 1;
                            }
                        }
                    }
                }
                if count == 0 {
                    continue;
                }
                let glyph = match self.glyph {
                    TextGlyph::Braille => char::from_u32(0x2800 + u32::from(bits)).unwrap(),
                    TextGlyph::Ascii => b" .:-=+*#%@"[(coverage * 9) / 8] as char,
                    TextGlyph::Blocks => block_character(bits),
                    TextGlyph::Octant => {
                        let pattern = (bits & 0xe1)
                            | ((bits & 8) >> 2)
                            | ((bits & 2) << 1)
                            | ((bits & 16) >> 1)
                            | ((bits & 4) << 2);
                        crate::render::octant::OCTANTS[pattern as usize]
                    }
                };
                let rgb = sum.map(|c| (c / count) as u8);
                let color = Color::Rgb(rgb[0], rgb[1], rgb[2]);
                cell.set_char(glyph).set_fg(if self.truecolor {
                    color
                } else {
                    crate::ui::palette::ansi256(color)
                });
            }
        }
    }
}

/// Original allocation-heavy conversion retained only as an equivalence oracle.
#[cfg(test)]
#[allow(clippy::needless_range_loop)]
fn framebuffer_to_text_widget_reference(
    fb: &Framebuffer,
    ascii: bool,
    depth_window: f32,
) -> Paragraph<'static> {
    // Terminal cell grid dimensions derived from the framebuffer.
    let term_cols = fb.width.div_ceil(2);
    let term_rows = fb.height.div_ceil(4);

    if term_cols == 0 || term_rows == 0 {
        return Paragraph::new("");
    }

    // Braille dot bit values indexed by (dx, dy) within the 2x4 cell block.
    // Layout:
    //   Col 0  Col 1
    //   bit 0  bit 3   (row 0)
    //   bit 1  bit 4   (row 1)
    //   bit 2  bit 5   (row 2)
    //   bit 6  bit 7   (row 3)
    const BRAILLE_BITS: [[u8; 4]; 2] = [
        [0x01, 0x02, 0x04, 0x40], // column 0: rows 0-3
        [0x08, 0x10, 0x20, 0x80], // column 1: rows 0-3
    ];

    let quant_step: u8 = 1;

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(term_rows);

    for tr in 0..term_rows {
        let py_base = tr * 4;

        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut run_text = String::new();
        // Track the current run's color; None means blank (space) run.
        let mut run_color: Option<[u8; 3]> = None;
        let mut run_started = false;

        let flush = |spans: &mut Vec<Span<'static>>, text: &str, color: &Option<[u8; 3]>| {
            if text.is_empty() {
                return;
            }
            let style = match color {
                Some(c) => Style::default().fg(Color::Rgb(c[0], c[1], c[2])),
                None => Style::default(),
            };
            spans.push(Span::styled(text.to_string(), style));
        };

        for tc in 0..term_cols {
            let px_base = tc * 2;

            // A character can carry only one foreground colour. Select the
            // nearest surface band before merging subpixels; averaging rear
            // surfaces into the same character creates false transparency.
            let nearest = (0..2)
                .flat_map(|dx| (0..4).map(move |dy| (px_base + dx, py_base + dy)))
                .filter(|&(x, y)| x < fb.width && y < fb.height)
                .map(|(x, y)| fb.depth[y * fb.width + x])
                .fold(f32::INFINITY, f32::min);
            let far_limit = nearest + depth_window.max(0.001);

            // Build braille bit pattern and accumulate color of "on" dots.
            let mut bits: u8 = 0;
            let mut r_sum: u32 = 0;
            let mut g_sum: u32 = 0;
            let mut b_sum: u32 = 0;
            let mut on_count: u32 = 0;
            let mut coverage: u32 = 0;

            for (dx, col_bits) in BRAILLE_BITS.iter().enumerate() {
                let px = px_base + dx;
                if px >= fb.width {
                    continue;
                }
                for (dy, &bit) in col_bits.iter().enumerate() {
                    let py = py_base + dy;
                    if py >= fb.height {
                        continue;
                    }
                    let c = fb.color[py * fb.width + px];
                    if fb.depth[py * fb.width + px].is_finite() {
                        bits |= bit;
                        coverage += 1;
                        if fb.depth[py * fb.width + px] <= far_limit {
                            r_sum += c[0] as u32;
                            g_sum += c[1] as u32;
                            b_sum += c[2] as u32;
                            on_count += 1;
                        }
                    }
                }
            }

            if bits == 0 {
                // All dots off — emit a space.
                let cell_color: Option<[u8; 3]> = None;
                if run_started && run_color == cell_color {
                    run_text.push(' ');
                } else {
                    if run_started {
                        flush(&mut spans, &run_text, &run_color);
                    }
                    run_text.clear();
                    run_text.push(' ');
                    run_color = cell_color;
                    run_started = true;
                }
            } else {
                // Compute average color of "on" pixels.
                let avg = quantize_color(
                    [
                        (r_sum / on_count) as u8,
                        (g_sum / on_count) as u8,
                        (b_sum / on_count) as u8,
                    ],
                    quant_step,
                );
                let cell_color = Some(avg);

                let braille_char = if ascii {
                    b" .:-=+*#%@"[(coverage as usize * 9) / 8] as char
                } else {
                    char::from_u32(0x2800u32 + bits as u32).unwrap_or(' ')
                };

                if run_started && run_color == cell_color {
                    run_text.push(braille_char);
                } else {
                    if run_started {
                        flush(&mut spans, &run_text, &run_color);
                    }
                    run_text.clear();
                    run_text.push(braille_char);
                    run_color = cell_color;
                    run_started = true;
                }
            }
        }

        if run_started {
            flush(&mut spans, &run_text, &run_color);
        }

        lines.push(Line::from(spans));
    }

    Paragraph::new(lines)
}

/// Normalize a 3-component vector in place and return the result.
/// If the vector has zero length, returns `[0.0, 0.0, 0.0]`.
pub fn normalize(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

/// Default light direction (normalized) pointing from the upper-right-front.
///
/// The X component is negative to compensate for the camera's X-negation
/// (which corrects chirality so L-amino acids render correctly).  In screen
/// space this still appears as upper-right lighting.
pub fn default_light_dir() -> [f64; 3] {
    normalize([-0.3, 0.8, 0.5])
}

#[cfg(test)]
mod tests {
    #[test]
    fn display_brightness_keeps_geometry_alpha_and_identity_and_clips_predictably() {
        let mut fb = Framebuffer::new(3, 1);
        fb.color = vec![[0, 0, 0], [40, 80, 120], [200, 180, 20]];
        fb.depth = vec![f32::INFINITY, 1.0, 2.0];
        let before = fb.to_rgba_image();
        let storage = fb.color.as_ptr();
        fb.apply_brightness(1.0);
        assert_eq!(fb.to_rgba_image(), before);
        fb.apply_brightness(2.0);
        assert_eq!(fb.color, vec![[0, 0, 0], [80, 160, 240], [255, 255, 40]]);
        assert_eq!(fb.color.as_ptr(), storage);
        assert_eq!(fb.depth, vec![f32::INFINITY, 1.0, 2.0]);
        assert!(
            fb.to_rgba_image()
                .pixels()
                .zip(before.pixels())
                .all(|(a, b)| a[3] == b[3])
        );
    }

    use super::*;

    #[test]
    fn direct_text_matches_original_for_all_braille_patterns_and_odd_sizes() {
        for (width, height) in [(32, 64), (31, 63), (1, 1), (7, 9)] {
            let mut fb = Framebuffer::new(width, height);
            let bit = [[1, 8], [2, 16], [4, 32], [64, 128]];
            for y in 0..height {
                for x in 0..width {
                    let pattern = ((y / 4) * 16 + x / 2) as u8;
                    if pattern & bit[y % 4][x % 2] != 0 {
                        let i = y * width + x;
                        fb.color[i] = [(x * 11 + 1) as u8, (y * 7 + 1) as u8, 200];
                        fb.depth[i] = (i % 5) as f32;
                    }
                }
            }
            let area = Rect::new(3, 2, width.div_ceil(2) as u16, height.div_ceil(4) as u16);
            for ascii in [true, false] {
                for window in [0.001, 1.0, f32::INFINITY] {
                    let mut expected = Buffer::empty(area);
                    let mut actual = Buffer::empty(area);
                    framebuffer_to_text_widget_reference(&fb, ascii, window)
                        .render(area, &mut expected);
                    let widget = if ascii {
                        framebuffer_to_ascii_widget(&fb, window)
                    } else {
                        framebuffer_to_braille_widget(&fb, window)
                    };
                    widget.render(area, &mut actual);
                    assert_eq!(actual, expected);
                }
            }
        }
    }

    #[test]
    fn solid_blocks_fill_cells_without_adding_terminal_rows() {
        let mut fb = Framebuffer::new(4, 8);
        fb.color.fill([40, 120, 240]);
        fb.depth.fill(0.0);
        let area = Rect::new(0, 0, 2, 2);
        let mut buffer = Buffer::empty(area);
        framebuffer_to_blocks_widget(&fb, 1.0).render(area, &mut buffer);
        assert!(buffer.content.iter().all(|c| c.symbol() == "█"));
        assert_eq!(block_character(0x01), '▘');
        assert_eq!(block_character(0x08), '▝');
        assert_eq!(block_character(0x04), '▖');
        assert_eq!(block_character(0x80), '▗');
        assert_eq!(block_character(0x1b), '▀');
        assert_eq!(block_character(0xe4), '▄');
        fb.clear();
        framebuffer_to_blocks_widget(&fb, 1.0).render(area, &mut buffer);
        assert!(
            buffer
                .content
                .iter()
                .all(|c| c.symbol() == " " && c.fg == Color::Reset)
        );
    }

    #[test]
    #[ignore = "release component benchmark; run explicitly with --ignored --nocapture"]
    fn benchmark_text_conversion() {
        use std::{hint::black_box, time::Instant};
        let mut fb = Framebuffer::new(320, 160);
        for i in 0..fb.color.len() {
            if (i * 17 % 23) < 14 {
                fb.color[i] = [(i * 7) as u8, (i * 11) as u8, 180];
                fb.depth[i] = (i % 13) as f32;
            }
        }
        let area = Rect::new(0, 0, 160, 40);
        let mut buffer = Buffer::empty(area);
        for original in [true, false] {
            let start = Instant::now();
            for _ in 0..500 {
                if original {
                    framebuffer_to_text_widget_reference(black_box(&fb), false, 1.0)
                        .render(area, &mut buffer);
                } else {
                    framebuffer_to_braille_widget(black_box(&fb), 1.0).render(area, &mut buffer);
                }
                black_box(&buffer);
            }
            println!(
                "text conversion {}: {:.3} us/frame",
                if original { "original" } else { "direct" },
                start.elapsed().as_secs_f64() * 1e6 / 500.0
            );
        }
    }

    #[test]
    fn foreground_cell_edges_never_recolour_molecular_geometry() {
        let mut fb = Framebuffer::new(6, 12);
        fb.depth.fill(10.0);
        fb.color.fill([240, 150, 20]);
        fb.begin_context();
        for y in 0..fb.height {
            fb.set_pixel(0, y, 1.0, [150, 170, 190]);
        }
        fb.drawing_context = false;
        let area = Rect::new(0, 0, 2, 2);
        for mut widget in [
            framebuffer_to_braille_widget(&fb, 0.1),
            framebuffer_to_ascii_widget(&fb, 0.1),
            framebuffer_to_blocks_widget(&fb, 0.1),
            framebuffer_to_octant_widget(&fb, 0.1),
        ] {
            let mut buffer = Buffer::empty(area);
            widget.truecolor = true;
            let solid = match widget.glyph {
                TextGlyph::Braille => '⣿',
                TextGlyph::Ascii => '@',
                TextGlyph::Blocks => '█',
                TextGlyph::Octant => crate::render::octant::OCTANTS[255],
            }
            .to_string();
            widget.render(area, &mut buffer);
            assert!(
                buffer
                    .content
                    .iter()
                    .all(|c| c.fg == Color::Rgb(240, 150, 20))
            );
            assert!(
                buffer.content.iter().all(|c| c.symbol() == solid),
                "box pixels must remain in the glyph"
            );
        }
        let mut buffer = Buffer::empty(area);
        crate::render::fine_dots::FineDots {
            framebuffer: &fb,
            depth_window: 0.1,
            truecolor: true,
        }
        .render(area, &mut buffer);
        assert!(
            buffer
                .content
                .iter()
                .all(|c| c.fg == Color::Rgb(240, 150, 20))
        );
        assert!(
            buffer
                .content
                .iter()
                .all(
                    |c| crate::render::fine_dots::pattern(c.symbol().chars().next().unwrap())
                        == Some(0x7fff)
                ),
            "FineDots must preserve every box pixel"
        );
        fb.clear();
        fb.begin_context();
        fb.set_pixel(0, 0, 1.0, [150, 170, 190]);
        fb.drawing_context = false;
        framebuffer_to_braille_widget(&fb, 0.1).render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(150, 170, 190));
    }

    #[test]
    fn text_cells_do_not_blend_distant_surfaces() {
        use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
        let area = Rect::new(0, 0, 1, 1);
        for ascii in [true, false] {
            for front in [[255, 0, 0], [0, 0, 255]] {
                let rear = if front[0] == 255 {
                    [0, 0, 255]
                } else {
                    [255, 0, 0]
                };
                let mut fb = Framebuffer::new(2, 4);
                fb.color.fill(rear);
                fb.depth.fill(20.0);
                fb.color[0] = front;
                fb.depth[0] = 0.0;
                let mut buffer = Buffer::empty(area);
                let widget = if ascii {
                    framebuffer_to_ascii_widget(&fb, 1.0)
                } else {
                    framebuffer_to_braille_widget(&fb, 1.0)
                };
                widget.render(area, &mut buffer);
                assert_eq!(buffer[(0, 0)].fg, Color::Rgb(front[0], front[1], front[2]));
                assert_eq!(buffer[(0, 0)].symbol(), if ascii { "@" } else { "⣿" });
            }
        }
    }

    #[test]
    fn sloping_opaque_surfaces_preserve_coverage_in_every_text_mode() {
        let area = Rect::new(0, 0, 4, 4);
        let mut fb = Framebuffer::new(8, 16);
        fb.color.fill([230, 150, 20]);
        for y in 0..fb.height {
            for x in 0..fb.width {
                fb.depth[y * fb.width + x] = (x + y * 2) as f32;
            }
        }
        for (widget, solid) in [
            (framebuffer_to_braille_widget(&fb, 0.1), '⣿'),
            (framebuffer_to_ascii_widget(&fb, 0.1), '@'),
            (framebuffer_to_blocks_widget(&fb, 0.1), '█'),
            (framebuffer_to_octant_widget(&fb, 0.1), '█'),
        ] {
            let mut buffer = Buffer::empty(area);
            widget.render(area, &mut buffer);
            for cell in &buffer.content {
                assert_eq!(cell.symbol(), solid.to_string());
                assert_eq!(cell.fg, Color::Rgb(230, 150, 20));
            }
        }
    }

    #[test]
    fn ascii_viewport_has_only_ascii_glyphs_and_retains_color() {
        use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};
        let mut fb = Framebuffer::new(4, 4);
        for y in 0..4 {
            for x in 0..2 {
                fb.color[y * 4 + x] = [0, 180, 255];
                fb.depth[y * 4 + x] = 0.0;
            }
        }
        let area = Rect::new(0, 0, 2, 1);
        let mut buffer = Buffer::empty(area);
        framebuffer_to_ascii_widget(&fb, 1.0).render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].symbol(), "@");
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(0, 180, 255));
        assert_eq!(buffer[(1, 0)].symbol(), " ");
        assert!(buffer.content.iter().all(|cell| cell.symbol().is_ascii()));
    }

    #[test]
    fn test_new_and_clear() {
        let mut fb = Framebuffer::new(4, 4);
        assert_eq!(fb.color.len(), 16);
        assert_eq!(fb.depth.len(), 16);
        assert!(fb.depth[0].is_infinite());
        assert_eq!(fb.color[0], [0, 0, 0]);

        // Write something, then clear
        fb.color[0] = [255, 0, 0];
        fb.depth[0] = 1.0;
        fb.clear();
        assert_eq!(fb.color[0], [0, 0, 0]);
        assert!(fb.depth[0].is_infinite());
    }

    #[test]
    fn test_zbuffer() {
        let mut fb = Framebuffer::new(4, 4);
        fb.set_pixel(1, 1, 5.0, [255, 0, 0]);
        assert_eq!(fb.color[5], [255, 0, 0]);

        // Closer fragment wins
        fb.set_pixel(1, 1, 3.0, [0, 255, 0]);
        assert_eq!(fb.color[5], [0, 255, 0]);

        // Farther fragment is rejected
        fb.set_pixel(1, 1, 4.0, [0, 0, 255]);
        assert_eq!(fb.color[5], [0, 255, 0]);
    }

    #[test]
    fn test_normalize() {
        let v = normalize([3.0, 0.0, 4.0]);
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-9);
        assert!((v[0] - 0.6).abs() < 1e-9);
        assert!((v[2] - 0.8).abs() < 1e-9);
    }

    #[test]
    fn test_default_light_dir_is_unit() {
        let d = default_light_dir();
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_rasterize_covers_pixels() {
        let mut fb = Framebuffer::new(10, 10);
        let tri = Triangle {
            verts: [[2.0, 2.0, 1.0], [8.0, 2.0, 1.0], [5.0, 8.0, 1.0]],
            color: [200, 100, 50],
            normal: [0.0, 0.0, 1.0],
        };
        fb.rasterize_triangle(&tri, normalize([0.0, 0.0, 1.0]));

        // The centroid (5,4) should definitely be filled
        let idx = 4 * 10 + 5;
        assert_ne!(fb.color[idx], [0, 0, 0]);
        // A corner outside the triangle should remain black
        assert_eq!(fb.color[0], [0, 0, 0]);
    }

    #[test]
    fn test_draw_line_3d() {
        let mut fb = Framebuffer::new(10, 10);
        fb.draw_line_3d([0.0, 0.0, 1.0], [9.0, 9.0, 2.0], [255, 255, 255]);
        // Diagonal line should touch (0,0) and (9,9)
        assert_eq!(fb.color[0], [255, 255, 255]);
        assert_eq!(fb.color[9 * 10 + 9], [255, 255, 255]);
    }

    #[test]
    fn test_draw_circle() {
        let mut fb = Framebuffer::new(20, 20);
        fb.draw_circle(10.0, 10.0, 3.0, [128, 64, 32]);
        // Center pixel should be filled
        assert_eq!(fb.color[10 * 20 + 10], [128, 64, 32]);
        // Far corner should not be
        assert_eq!(fb.color[0], [0, 0, 0]);
    }

    #[test]
    fn test_framebuffer_to_widget_basic() {
        let mut fb = Framebuffer::new(2, 4);
        fb.color[0] = [255, 0, 0]; // row 0, col 0 (top pixel of term row 0)
        fb.color[2] = [0, 255, 0]; // row 1, col 0 (bottom pixel of term row 0)
        // The widget should produce 2 terminal rows for 4 pixel rows
        let _widget = framebuffer_to_widget(&fb);
        // Just ensure it doesn't panic; visual inspection is manual
    }

    #[test]
    fn test_quantize_channel_no_op() {
        // step=1 should be a no-op
        assert_eq!(quantize_channel(0, 1), 0);
        assert_eq!(quantize_channel(127, 1), 127);
        assert_eq!(quantize_channel(255, 1), 255);
    }

    #[test]
    fn test_quantize_channel_step_8() {
        // 0 stays 0
        assert_eq!(quantize_channel(0, 8), 0);
        // 4 rounds to 8 (nearest multiple of 8)
        assert_eq!(quantize_channel(4, 8), 8);
        // 3 rounds to 0
        assert_eq!(quantize_channel(3, 8), 0);
        // 128 stays 128
        assert_eq!(quantize_channel(128, 8), 128);
        // 255 should quantize to a valid u8 (256 clamped to 255)
        let q255 = quantize_channel(255, 8);
        assert!(
            q255 == 248 || q255 == 255,
            "unexpected quantize(255, 8): {}",
            q255
        );
        // 252 should round up to 248 or be clamped
        let q252 = quantize_channel(252, 8);
        assert!(
            q252 == 248 || q252 == 255,
            "unexpected quantize(252, 8): {}",
            q252
        );
    }

    #[test]
    fn test_quantize_color_black_unchanged() {
        assert_eq!(quantize_color([0, 0, 0], 8), [0, 0, 0]);
    }

    #[test]
    fn test_quantize_color_near_black_stays_visible() {
        // A dim color like [3, 2, 1] would quantize to [0,0,0] without the
        // guard.  The function should keep it visible.
        let q = quantize_color([3, 2, 1], 8);
        assert_ne!(q, [0, 0, 0], "near-black color should not vanish");
    }

    #[test]
    fn test_quantize_color_normal() {
        let q = quantize_color([200, 100, 50], 8);
        // Each channel should be a multiple of 8 (or 255 if clamped)
        for &c in &q {
            assert!(c % 8 == 0 || c == 255, "channel {} not quantized", c);
        }
    }

    #[test]
    fn test_apply_depth_tint_blends_colors() {
        let mut fb = Framebuffer::new(4, 1);
        // Place pixels at different depths: near (z=1) and far (z=10)
        let near_color = [200, 100, 50];
        let far_color = [200, 100, 50];
        fb.color[0] = near_color;
        fb.depth[0] = 1.0;
        fb.color[1] = far_color;
        fb.depth[1] = 10.0;
        // Pixels 2 and 3 remain at INFINITY (background)

        let fog = [40, 50, 70];
        fb.apply_depth_tint(fog, 0.5);

        // Near pixel (z=1, t=0.0) should stay unchanged
        assert_eq!(
            fb.color[0], near_color,
            "nearest pixel should keep original color"
        );

        // Far pixel (z=10, t=1.0) should be blended halfway toward fog
        // new = base + (fog - base) * 1.0 * 0.5
        // R: 200 + (40 - 200) * 0.5 = 200 - 80 = 120
        // G: 100 + (50 - 100) * 0.5 = 100 - 25 = 75
        // B:  50 + (70 -  50) * 0.5 =  50 + 10 = 60
        assert_eq!(
            fb.color[1],
            [120, 75, 60],
            "farthest pixel should blend toward fog"
        );
    }

    #[test]
    fn test_apply_depth_tint_skips_background() {
        let mut fb = Framebuffer::new(4, 1);
        // Set one valid pixel and leave others at INFINITY
        fb.color[0] = [200, 100, 50];
        fb.depth[0] = 5.0;
        fb.color[1] = [180, 90, 40];
        fb.depth[1] = 10.0;
        // Pixels 2 and 3 are background (depth = INFINITY, color = [0,0,0])

        fb.apply_depth_tint([40, 50, 70], 0.5);

        // Background pixels must remain [0,0,0]
        assert_eq!(
            fb.color[2],
            [0, 0, 0],
            "background pixel at index 2 should stay black"
        );
        assert_eq!(
            fb.color[3],
            [0, 0, 0],
            "background pixel at index 3 should stay black"
        );
    }

    #[test]
    fn test_draw_dashed_line_3d_has_gaps() {
        let mut fb = Framebuffer::new(20, 1);
        // Horizontal dashed line across the entire width: dash=3, gap=3
        fb.draw_dashed_line_3d([0.0, 0.0, 1.0], [19.0, 0.0, 2.0], [255, 255, 255], 3.0, 3.0);

        // Count drawn (non-black) and gap (black) pixels.
        let drawn: usize = fb.color[..20].iter().filter(|c| **c != [0, 0, 0]).count();
        let gap: usize = fb.color[..20].iter().filter(|c| **c == [0, 0, 0]).count();

        // There should be both drawn and gap pixels (not all drawn, not all gap).
        assert!(drawn > 0, "dashed line should draw some pixels");
        assert!(gap > 0, "dashed line should leave some gaps");
    }

    #[test]
    fn test_draw_dashed_line_3d_z_interpolation() {
        let mut fb = Framebuffer::new(10, 1);
        fb.draw_dashed_line_3d(
            [0.0, 0.0, 1.0],
            [9.0, 0.0, 10.0],
            [255, 255, 255],
            100.0,
            0.0,
        );

        // With dash_len >> line length, all pixels should be drawn.
        // Check z interpolation: first pixel should be near 1.0, last near 10.0.
        assert!(
            (fb.depth[0] - 1.0).abs() < 0.5,
            "start depth should be near 1.0, got {}",
            fb.depth[0]
        );
        assert!(
            (fb.depth[9] - 10.0).abs() < 0.5,
            "end depth should be near 10.0, got {}",
            fb.depth[9]
        );
    }

    #[test]
    fn test_draw_dashed_line_3d_respects_zbuffer() {
        let mut fb = Framebuffer::new(10, 1);
        // Draw a solid foreground line at z=1
        fb.draw_line_3d([0.0, 0.0, 1.0], [9.0, 0.0, 1.0], [255, 0, 0]);
        // Draw a dashed background line at z=5 (farther) — should not overwrite
        fb.draw_dashed_line_3d([0.0, 0.0, 5.0], [9.0, 0.0, 5.0], [0, 255, 0], 100.0, 0.0);

        // All pixels should remain red (closer z wins)
        for i in 0..10 {
            assert_eq!(
                fb.color[i],
                [255, 0, 0],
                "pixel {} should stay red (z-buffer)",
                i
            );
        }
    }

    #[test]
    fn test_draw_dashed_line_3d_diagonal() {
        let mut fb = Framebuffer::new(10, 10);
        fb.draw_dashed_line_3d([0.0, 0.0, 1.0], [9.0, 9.0, 2.0], [128, 128, 128], 2.0, 2.0);

        // At least the first pixel should be drawn (start of first dash).
        assert_ne!(
            fb.color[0],
            [0, 0, 0],
            "first pixel of diagonal dashed line should be drawn"
        );

        // Count total drawn pixels — should be roughly half of the diagonal length.
        let total_drawn: usize = fb.color.iter().filter(|c| **c != [0, 0, 0]).count();
        assert!(
            total_drawn > 0 && total_drawn < 14,
            "diagonal should have partial coverage, got {}",
            total_drawn
        );
    }

    #[test]
    fn test_draw_dashed_line_3d_offscreen_clipped() {
        let mut fb = Framebuffer::new(10, 10);
        // Both endpoints off the same side — should be silently skipped.
        fb.draw_dashed_line_3d(
            [-5.0, -5.0, 1.0],
            [-1.0, -1.0, 1.0],
            [255, 255, 255],
            2.0,
            1.0,
        );
        let drawn: usize = fb.color.iter().filter(|c| **c != [0, 0, 0]).count();
        assert_eq!(drawn, 0, "fully off-screen dashed line should draw nothing");
    }

    #[test]
    fn test_draw_dashed_line_3d_zero_cycle_falls_back_to_solid() {
        let mut fb = Framebuffer::new(20, 1);
        // dash_len=0, gap_len=0 => cycle=0, which would produce NaN via `% 0.0`.
        // The guard should fall back to a solid line instead.
        fb.draw_dashed_line_3d([0.0, 0.0, 1.0], [19.0, 0.0, 2.0], [255, 255, 255], 0.0, 0.0);

        // Every pixel along the horizontal line should be drawn (solid fallback).
        let drawn: usize = fb.color[..20].iter().filter(|c| **c != [0, 0, 0]).count();
        assert_eq!(
            drawn, 20,
            "zero-cycle dashed line should draw solid (got {} pixels)",
            drawn
        );

        // Also verify z-interpolation is intact: endpoints should have expected depths.
        assert!(
            (fb.depth[0] - 1.0).abs() < 0.5,
            "start depth should be near 1.0"
        );
        assert!(
            (fb.depth[19] - 2.0).abs() < 0.5,
            "end depth should be near 2.0"
        );
    }

    #[test]
    fn test_draw_dashed_line_3d_negative_args_falls_back_to_solid() {
        let mut fb = Framebuffer::new(10, 1);
        // Negative dash_len should trigger the guard and draw a solid line.
        fb.draw_dashed_line_3d([0.0, 0.0, 1.0], [9.0, 0.0, 1.0], [200, 100, 50], -1.0, 3.0);

        let drawn: usize = fb.color[..10].iter().filter(|c| **c != [0, 0, 0]).count();
        assert_eq!(
            drawn, 10,
            "negative dash_len should draw solid (got {} pixels)",
            drawn
        );
    }
}

#[cfg(test)]
mod custom_background_tests {
    use super::*;
    #[test]
    fn black_geometry_stays_visible_on_a_custom_background() {
        let mut fb = Framebuffer::new(2, 4);
        fb.depth[0] = 0.0;
        let area = ratatui::layout::Rect::new(0, 0, 1, 1);
        let mut buffer = ratatui::buffer::Buffer::empty(area);
        framebuffer_to_braille_widget(&fb, 1.0).render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].symbol(), "⠁");
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(0, 0, 0));
        let image = fb.to_rgb_image_with_background([255, 255, 255]);
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0]);
        assert_eq!(image.get_pixel(1, 0).0, [255, 255, 255]);
    }
}
