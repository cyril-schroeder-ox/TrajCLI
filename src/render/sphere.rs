//! Analytic sphere impostors with world-space radii and shared surface depth.
//!
//! One ray/sphere intersection per covered pixel avoids allocating a sphere mesh.
//! Orthographic and perspective depth match Camera::project and ribbon triangles.
use super::{camera::Projection, framebuffer::Framebuffer};

pub struct Sphere {
    material: crate::materials::Material,
    center: [f64; 3], // camera coordinates, before projection and X mirroring
    radius: f64,
    zoom: f64,
    pan: [f64; 2],
    projection: Projection,
    distance: f64,
}
impl Sphere {
    pub fn new(
        center: [f64; 3],
        radius: f64,
        zoom: f64,
        pan: [f64; 2],
        projection: Projection,
        distance: f64,
    ) -> Self {
        Self {
            material: Default::default(),
            center,
            radius,
            zoom,
            pan,
            projection,
            distance,
        }
    }
    pub fn with_material(mut self, material: crate::materials::Material) -> Self {
        self.material = material;
        self
    }
    /// Conservative projected bounds; near-plane crossing matches mesh clipping.
    fn bounds(&self) -> Option<[f64; 4]> {
        let [x, y, z] = self.center;
        if ![x, y, z, self.radius, self.zoom, self.distance]
            .iter()
            .all(|v| v.is_finite())
            || self.radius <= 0.0
            || self.zoom <= 0.0
        {
            return None;
        }
        let c = [-x, y];
        let mut bounds = [0.0; 4];
        for axis in 0..2 {
            let (low, high) = if self.projection == Projection::Orthographic {
                (
                    (c[axis] - self.radius) * self.zoom,
                    (c[axis] + self.radius) * self.zoom,
                )
            } else {
                let eye_z = self.distance + z;
                if eye_z - self.radius <= self.distance * 0.01 {
                    return None;
                }
                // Tangents to the sphere, including off-axis perspective bounds.
                let denom = eye_z * eye_z - self.radius * self.radius;
                let extent = self.radius * (c[axis] * c[axis] + denom).sqrt();
                let focal = self.distance * self.zoom;
                (
                    (c[axis] * eye_z - extent) * focal / denom,
                    (c[axis] * eye_z + extent) * focal / denom,
                )
            };
            bounds[axis * 2] = low + self.pan[axis];
            bounds[axis * 2 + 1] = high + self.pan[axis];
        }
        Some(bounds)
    }
    /// Return projected depth and an outward camera-space normal at one pixel.
    fn surface(&self, sx: f64, sy: f64) -> Option<(f64, [f64; 3])> {
        let [cx, cy, cz] = self.center;
        if self.projection == Projection::Orthographic {
            let dx = -(sx - self.pan[0]) / self.zoom - cx;
            let dy = (sy - self.pan[1]) / self.zoom - cy;
            let inside = self.radius * self.radius - dx * dx - dy * dy;
            if inside < 0.0 {
                return None;
            }
            let dz = -inside.sqrt();
            Some((
                cz + dz,
                [dx / self.radius, dy / self.radius, dz / self.radius],
            ))
        } else {
            // Eye is at (0,0,-distance). Parameter t is eye-space Z, making
            // d-d²/t the same reciprocal-depth coordinate as mesh projection.
            let rx = -(sx - self.pan[0]) / (self.zoom * self.distance);
            let ry = (sy - self.pan[1]) / (self.zoom * self.distance);
            let eye_z = self.distance + cz;
            let a = rx * rx + ry * ry + 1.0;
            let b = rx * cx + ry * cy + eye_z;
            let c = cx * cx + cy * cy + eye_z * eye_z - self.radius * self.radius;
            let discriminant = b * b - a * c;
            if discriminant < 0.0 {
                return None;
            }
            let t = (b - discriminant.sqrt()) / a;
            if t <= self.distance * 0.01 {
                return None;
            }
            Some((
                self.distance - self.distance * self.distance / t,
                [
                    (t * rx - cx) / self.radius,
                    (t * ry - cy) / self.radius,
                    (t - eye_z) / self.radius,
                ],
            ))
        }
    }
    pub fn draw(&self, fb: &mut Framebuffer, color: [u8; 3]) {
        if self.material.opacity <= 0.0 {
            return;
        }
        let Some([x0, x1, y0, y1]) = self.bounds() else {
            return;
        };
        let half_w = fb.width as f64 / 2.0;
        let half_h = fb.height as f64 / 2.0;
        if fb.width == 0 || fb.height == 0 {
            return;
        }
        let left = (x0 + half_w).floor().max(0.0) as usize;
        let right = (x1 + half_w).ceil().min(fb.width as f64 - 1.0).max(0.0) as usize;
        let top = (half_h - y1).floor().max(0.0) as usize;
        let bottom = (half_h - y0).ceil().min(fb.height as f64 - 1.0).max(0.0) as usize;
        if left > right || top > bottom {
            return;
        }
        let previous_glow = fb.drawing_glow;
        fb.drawing_glow = (self.material.glow * 255.).round() as u8;
        let shader = self.material.shader();
        let closest = if self.projection == Projection::Orthographic {
            self.center[2] - self.radius
        } else {
            self.distance
                - self.distance * self.distance / (self.distance + self.center[2] - self.radius)
        } as f32;
        for py in top..=bottom {
            for px in left..=right {
                let index = py * fb.width + px;
                // Reject fully occluded samples before the intersection/shading.
                if closest >= fb.depth[index] {
                    continue;
                }
                let Some((depth, normal)) =
                    self.surface(px as f64 + 0.5 - half_w, half_h - py as f64 - 0.5)
                else {
                    continue;
                };
                if depth as f32 >= fb.depth[index] {
                    continue;
                }
                fb.blend_pixel(
                    px,
                    py,
                    depth as f32,
                    shader.shade(color, normal, false),
                    self.material.opacity,
                );
            }
        }
        fb.drawing_glow = previous_glow;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::camera::Camera;
    fn camera(projection: Projection, zoom: f64) -> Camera {
        let mut camera = Camera::default();
        camera.rot_x = 0.0;
        camera.rot_y = 0.0;
        camera.rot_z = 0.0;
        camera.zoom = zoom;
        camera.projection = projection;
        camera
    }
    #[test]
    fn spheres_are_occluded_by_a_nearer_surface_and_have_curved_depth() {
        for projection in [Projection::Orthographic, Projection::Perspective] {
            for zoom in [8.0, 32.0] {
                let camera = camera(projection, zoom);
                let mut fb = Framebuffer::new(101, 101);
                fb.color.fill([10, 100, 100]);
                fb.depth.fill(0.0);
                camera
                    .projection_cache()
                    .sphere(0.0, 0.0, 3.0, 1.0)
                    .draw(&mut fb, [250, 30, 30]);
                assert!(fb.color.iter().all(|c| *c == [10, 100, 100]));
                // A sphere crossing the plane protrudes at its centre, but its
                // rim stays hidden. A flat billboard cannot satisfy this test.
                camera
                    .projection_cache()
                    .sphere(0.0, 0.0, 0.5, 1.0)
                    .draw(&mut fb, [250, 30, 30]);
                assert!(fb.depth[50 * 101 + 50] < 0.0);
                assert_eq!(fb.depth[50 * 101 + 50 + (zoom * 0.95) as usize], 0.0);
                let front = camera.project(0.0, 0.0, -0.5).z as f32;
                assert!((fb.depth[50 * 101 + 50] - front).abs() < 1e-4);
            }
        }
    }
    #[test]
    fn zoom_scales_world_radius_and_shading_varies_across_the_surface() {
        let mut counts = Vec::new();
        for zoom in [10.0, 20.0] {
            let mut fb = Framebuffer::new(101, 101);
            camera(Projection::Orthographic, zoom)
                .projection_cache()
                .sphere(0.0, 0.0, 0.0, 1.0)
                .draw(&mut fb, [220, 100, 50]);
            counts.push(fb.depth.iter().filter(|z| z.is_finite()).count());
            assert_ne!(fb.color[45 * 101 + 50], fb.color[55 * 101 + 50]);
        }
        assert!((counts[1] as f64 / counts[0] as f64 - 4.0).abs() < 0.1);
    }
    #[test]
    fn black_material_keeps_a_specular_shape_cue() {
        let mut fb = Framebuffer::new(101, 101);
        camera(Projection::Orthographic, 30.0)
            .projection_cache()
            .sphere(0.0, 0.0, 0.0, 1.0)
            .with_material(
                crate::materials::presets()
                    .into_iter()
                    .find(|(n, _)| n == "Glossy")
                    .unwrap()
                    .1,
            )
            .draw(&mut fb, [0, 0, 0]);
        assert!(fb.color.iter().any(|c| c[0] > 30));
        assert!(
            fb.color
                .iter()
                .zip(&fb.depth)
                .any(|(c, z)| *c == [0, 0, 0] && z.is_finite())
        );
    }

    #[test]
    fn off_axis_perspective_depth_is_a_real_ray_sphere_intersection() {
        let sphere = camera(Projection::Perspective, 10.0)
            .projection_cache()
            .sphere(2.0, 1.0, 0.0, 1.0);
        let p = camera(Projection::Perspective, 10.0).project(2.0, 1.0, 0.0);
        let (depth, n) = sphere.surface(p.x, p.y).unwrap();
        assert!(depth < 0.0);
        assert!((n.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-8);
    }
}
