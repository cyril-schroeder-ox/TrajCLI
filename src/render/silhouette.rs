//! Screen-space black silhouettes from coverage and depth discontinuities.
//! No triangle-edge strokes: smooth surfaces and coplanar mesh edges stay clean.
use super::framebuffer::Framebuffer;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Silhouette {
    pub enabled: bool,
    /// Radius in framebuffer pixels; independent of output dimensions.
    pub width: u8,
    /// Relative to the visible scene depth span; steep smooth slopes are rejected.
    pub depth_jump: f64,
}
impl Default for Silhouette {
    fn default() -> Self {
        Self {
            enabled: false,
            width: 1,
            depth_jump: 0.02,
        }
    }
}
impl Silhouette {
    pub fn validate(self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (1..=6).contains(&self.width)
                && self.depth_jump.is_finite()
                && (0.001..=1.0).contains(&self.depth_jump),
            "Outline width must be 1..6 pixels; depth jump 0.001..1"
        );
        Ok(())
    }
}
pub fn apply(fb: &mut Framebuffer, options: Silhouette) {
    fb.outline.clear();
    if !options.enabled {
        return;
    }
    let depth = if fb.geometry_depth.is_empty() {
        &fb.depth
    } else {
        &fb.geometry_depth
    };
    let mut near = f32::INFINITY;
    let mut far = f32::NEG_INFINITY;
    for &d in depth {
        if d.is_finite() {
            near = near.min(d);
            far = far.max(d);
        }
    }
    if !near.is_finite() {
        return;
    }
    let threshold = ((far - near) * options.depth_jump as f32).max(1e-4);
    let radius = i32::from(options.width.clamp(1, 6));
    fb.outline.resize(fb.depth.len(), false);
    for y in 0..fb.height {
        for x in 0..fb.width {
            let i = y * fb.width + x;
            let z = depth[i];
            if !z.is_finite() {
                continue;
            }
            let mut edge = false;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                for step in 1..=radius {
                    let nx = x as i32 + dx * step;
                    let ny = y as i32 + dy * step;
                    if nx < 0 || ny < 0 || nx >= fb.width as i32 || ny >= fb.height as i32 {
                        continue;
                    }
                    let other = depth[ny as usize * fb.width + nx as usize];
                    if !other.is_finite() {
                        edge = true;
                        break;
                    }
                    if other - z > threshold {
                        let px = x as i32 - dx * step;
                        let py = y as i32 - dy * step;
                        let opposite = if px >= 0
                            && py >= 0
                            && px < fb.width as i32
                            && py < fb.height as i32
                        {
                            depth[py as usize * fb.width + px as usize]
                        } else {
                            z
                        };
                        // A constant depth gradient is a slope, not an occlusion.
                        if opposite.is_finite() && (other - 2.0 * z + opposite).abs() > threshold {
                            edge = true;
                            break;
                        }
                    }
                }
                if edge {
                    break;
                }
            }
            fb.outline[i] = edge && fb.depth[i].is_finite();
        }
    }
    for (i, &edge) in fb.outline.iter().enumerate() {
        if edge {
            fb.color[i] = [0, 0, 0];
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outlines_follow_shapes_and_depth_steps_without_stroking_smooth_slopes() {
        let mut fb = Framebuffer::new(12, 12);
        for y in 2..10 {
            for x in 2..10 {
                fb.depth[y * 12 + x] = (x + y) as f32;
                fb.color[y * 12 + x] = [220, 140, 20];
            }
        }
        let depths = fb.depth.clone();
        apply(
            &mut fb,
            Silhouette {
                enabled: true,
                ..Default::default()
            },
        );
        assert_eq!(fb.color[2 * 12 + 4], [0, 0, 0]);
        assert_eq!(fb.color[6 * 12 + 6], [220, 140, 20]);
        assert_eq!(fb.depth, depths);
        fb.depth.fill(10.0);
        fb.color.fill([220, 140, 20]);
        for y in 0..12 {
            for x in 6..12 {
                fb.depth[y * 12 + x] = 20.0;
            }
        }
        apply(
            &mut fb,
            Silhouette {
                enabled: true,
                ..Default::default()
            },
        );
        assert!(fb.outline[6 * 12 + 5]);
        assert!(!fb.outline[6 * 12 + 6]);
        assert!(!fb.outline[6 * 12 + 4]);
        apply(&mut fb, Silhouette::default());
        assert!(fb.outline.is_empty());
    }
}
