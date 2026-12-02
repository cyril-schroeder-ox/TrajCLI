use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Projection {
    Orthographic,
    Perspective,
}

#[derive(Debug, Clone, Copy)]
pub enum RotationAxis {
    X,
    Y,
    Z,
}

/// Reference frame used by manual, mouse and continuous rotation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RotationFrame {
    #[default]
    Screen,
    Molecule,
}
impl RotationFrame {
    pub fn label(self) -> &'static str {
        match self {
            Self::Screen => "screen",
            Self::Molecule => "molecule",
        }
    }
}

impl Projection {
    pub fn from_name(name: &str) -> Self {
        if name == "perspective" {
            Self::Perspective
        } else {
            Self::Orthographic
        }
    }
}

/// 3D camera for viewing protein structures
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    #[serde(default)]
    pub rotation_frame: RotationFrame,
    pub rot_x: f64,
    pub rot_y: f64,
    pub rot_z: f64,
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub target: [f64; 3],
    /// Legacy Y-axis flag, also used by the panel protocol.
    pub auto_rotate: bool,
    pub auto_rotate_x: bool,
    pub auto_rotate_z: bool,
    pub rotation_speed: f64,
    rotation_directions: [f64; 3],
    pub projection: Projection,
    pub distance: f64,
    #[serde(skip, default = "Instant::now")]
    last_tick: Instant,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            rotation_frame: RotationFrame::Screen,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            target: [0.0; 3],
            auto_rotate: false,
            auto_rotate_x: false,
            auto_rotate_z: false,
            rotation_speed: Self::AUTO_ROTATE_SPEED,
            rotation_directions: [1.0; 3],
            projection: Projection::Orthographic,
            distance: 200.0,
            last_tick: Instant::now(),
        }
    }
}

/// A projected 2D point with depth
#[derive(Debug, Clone, Copy)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub z: f64, // depth for z-buffering
}

/// Pre-computed sin/cos values for a single frame.
///
/// Computing `sin_cos()` for each of the three rotation angles is expensive
/// when done per-vertex (millions of calls per frame).  `ProjectionCache`
/// evaluates the six trig values once and then reuses them for every
/// `project()` and `rotate_normal()` call within the frame.
#[derive(Debug, Clone, Copy)]
pub struct ProjectionCache {
    sin_x: f64,
    cos_x: f64,
    sin_y: f64,
    cos_y: f64,
    sin_z: f64,
    cos_z: f64,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    target: [f64; 3],
    projection: Projection,
    distance: f64,
}

impl ProjectionCache {
    /// Project a 3D point to 2D using the cached trig values.
    ///
    /// The math is identical to [`Camera::project()`] but avoids redundant
    /// `sin_cos()` evaluations.
    #[inline]
    pub fn project(&self, x: f64, y: f64, z: f64) -> Projected {
        let [x3, y3, z2] = self.camera_position(x, y, z);

        let scale = if self.projection == Projection::Perspective {
            let denominator = self.distance + z2;
            if denominator <= self.distance * 0.01 {
                return Projected {
                    x: f64::NAN,
                    y: f64::NAN,
                    z: f64::NAN,
                };
            }
            self.distance / denominator
        } else {
            1.0
        };
        Projected {
            x: -x3 * self.zoom * scale + self.pan_x,
            y: y3 * self.zoom * scale + self.pan_y,
            // Affine in reciprocal eye depth: correct barycentric interpolation.
            z: z2 * scale,
        }
    }

    /// Invert a rendered sample, including reciprocal perspective depth.
    pub fn unproject(&self, p: Projected) -> Option<[f64; 3]> {
        let scale = if self.projection == Projection::Perspective {
            (self.distance - p.z) / self.distance
        } else {
            1.
        };
        if !scale.is_finite() || scale <= 0. || self.zoom <= 0. {
            return None;
        }
        let v = [
            (self.pan_x - p.x) / (self.zoom * scale),
            (p.y - self.pan_y) / (self.zoom * scale),
            p.z / scale,
        ];
        let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
            .map(|b| self.rotate_normal(b[0], b[1], b[2]));
        let world = std::array::from_fn(|i| {
            self.target[i] + (0..3).map(|j| basis[i][j] * v[j]).sum::<f64>()
        });
        world.iter().all(|v| v.is_finite()).then_some(world)
    }

    /// World coordinates transformed once into camera coordinates, without zoom.
    fn camera_position(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let [x, y, z] = [x - self.target[0], y - self.target[1], z - self.target[2]];
        // Rotation around X axis
        let y1 = y * self.cos_x - z * self.sin_x;
        let z1 = y * self.sin_x + z * self.cos_x;

        // Rotation around Y axis
        let x2 = x * self.cos_y + z1 * self.sin_y;
        let z2 = -x * self.sin_y + z1 * self.cos_y;

        // Rotation around Z axis
        let x3 = x2 * self.cos_z - y1 * self.sin_z;
        let y3 = x2 * self.sin_z + y1 * self.cos_z;

        [x3, y3, z2]
    }
    pub fn sphere(&self, x: f64, y: f64, z: f64, radius: f64) -> super::sphere::Sphere {
        super::sphere::Sphere::new(
            self.camera_position(x, y, z),
            radius,
            self.zoom,
            [self.pan_x, self.pan_y],
            self.projection,
            self.distance,
        )
    }

    /// Apply the camera rotation to a direction vector (no zoom/pan).
    #[inline]
    pub fn rotate_normal(&self, nx: f64, ny: f64, nz: f64) -> [f64; 3] {
        let y1 = ny * self.cos_x - nz * self.sin_x;
        let z1 = ny * self.sin_x + nz * self.cos_x;

        let x2 = nx * self.cos_y + z1 * self.sin_y;
        let z2 = -nx * self.sin_y + z1 * self.cos_y;

        let x3 = x2 * self.cos_z - y1 * self.sin_z;
        let y3 = x2 * self.sin_z + y1 * self.cos_z;

        [x3, y3, z2]
    }
}

impl Camera {
    const ROT_STEP: f64 = 0.1;
    const ZOOM_STEP: f64 = 0.1;
    const PAN_STEP: f64 = 2.0;

    pub fn toggle_rotation_frame(&mut self) {
        self.rotation_frame = match self.rotation_frame {
            RotationFrame::Screen => RotationFrame::Molecule,
            RotationFrame::Molecule => RotationFrame::Screen,
        };
        self.reset_tick_timer();
    }

    /// Screen rotations pre-multiply; molecule rotations post-multiply the
    /// current orientation. Euler angles are only the storage format, never
    /// interpreted as independent axes after a compound rotation.
    pub fn rotate_by(&mut self, axis: RotationAxis, angle: f64) {
        if angle == 0.0 {
            return;
        }
        let angular = match axis {
            RotationAxis::X => [angle, 0., 0.],
            RotationAxis::Y => [0., angle, 0.],
            RotationAxis::Z => [0., 0., angle],
        };
        self.rotate_vector(angular);
    }
    /// Exact constant-angular-velocity step, independent of tick subdivision.
    fn rotate_vector(&mut self, angular: [f64; 3]) {
        let angle = angular.iter().map(|v| v * v).sum::<f64>().sqrt();
        if angle == 0. {
            return;
        }
        let axis = angular.map(|v| v / angle);
        let (sin, cos) = angle.sin_cos();
        let rotate = |v: [f64; 3]| {
            let dot = axis.into_iter().zip(v).map(|(a, b)| a * b).sum::<f64>();
            let cross = [
                axis[1] * v[2] - axis[2] * v[1],
                axis[2] * v[0] - axis[0] * v[2],
                axis[0] * v[1] - axis[1] * v[0],
            ];
            std::array::from_fn(|i| cos * v[i] + sin * cross[i] + (1. - cos) * dot * axis[i])
        };
        let cache = self.projection_cache();
        let columns =
            [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|v| match self.rotation_frame {
                RotationFrame::Screen => rotate(cache.rotate_normal(v[0], v[1], v[2])),
                RotationFrame::Molecule => {
                    let [x, y, z] = rotate(v);
                    cache.rotate_normal(x, y, z)
                }
            });
        self.rot_y = (-columns[0][2]).clamp(-1., 1.).asin();
        if self.rot_y.cos().abs() > 1e-10 {
            self.rot_x = columns[1][2].atan2(columns[2][2]);
            self.rot_z = columns[0][1].atan2(columns[0][0]);
        } else {
            self.rot_x = 0.;
            self.rot_z = (-columns[1][0]).atan2(columns[1][1]);
        }
    }
    pub fn rotate_x(&mut self, dir: f64) {
        self.rotate_by(RotationAxis::X, dir * Self::ROT_STEP);
    }
    pub fn rotate_y(&mut self, dir: f64) {
        self.rotate_by(RotationAxis::Y, -dir * Self::ROT_STEP);
    }
    pub fn rotate_z(&mut self, dir: f64) {
        self.rotate_by(RotationAxis::Z, -dir * Self::ROT_STEP);
    }
    pub fn zoom_in(&mut self) {
        self.zoom *= 1.0 + Self::ZOOM_STEP;
    }
    pub fn zoom_out(&mut self) {
        self.zoom *= 1.0 - Self::ZOOM_STEP;
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.pan_x += dx * Self::PAN_STEP;
        self.pan_y += dy * Self::PAN_STEP;
    }
    pub fn reset(&mut self) {
        let rotation_frame = self.rotation_frame;
        *self = Self::default();
        self.rotation_frame = rotation_frame;
    }

    /// Auto-rotate speed in radians per second (~0.6 rad/s = one full turn in ~10s).
    const AUTO_ROTATE_SPEED: f64 = 0.6;

    /// Maximum dt (in seconds) that a single tick can apply.  This prevents
    /// the protein from "jumping" when a frame takes longer than expected or
    /// when frames are skipped.  At 30 FPS the nominal interval is ~0.033s;
    /// we allow up to 2x that to accommodate occasional slow frames while
    /// still clamping large gaps.
    const MAX_DT: f64 = 0.066;

    pub fn set_auto_rotate(&mut self, axis: RotationAxis, enabled: bool) {
        match axis {
            RotationAxis::X => self.auto_rotate_x = enabled,
            RotationAxis::Y => self.auto_rotate = enabled,
            RotationAxis::Z => self.auto_rotate_z = enabled,
        };
        self.reset_tick_timer();
    }
    pub fn reverse_auto_rotate(&mut self, axis: RotationAxis) {
        let index = match axis {
            RotationAxis::X => 0,
            RotationAxis::Y => 1,
            RotationAxis::Z => 2,
        };
        self.rotation_directions[index] = -1.0;
        self.reset_tick_timer();
    }
    pub fn toggle_auto_rotate(&mut self, axis: RotationAxis) {
        self.toggle_rotation_direction(axis, 1.0);
    }

    /// The same direction key stops its axis; the opposite key reverses it.
    pub fn toggle_rotation_direction(&mut self, axis: RotationAxis, direction: f64) {
        let index = match axis {
            RotationAxis::X => 0,
            RotationAxis::Y => 1,
            RotationAxis::Z => 2,
        };
        let enabled = match axis {
            RotationAxis::X => &mut self.auto_rotate_x,
            RotationAxis::Y => &mut self.auto_rotate,
            RotationAxis::Z => &mut self.auto_rotate_z,
        };
        *enabled = !(*enabled && self.rotation_directions[index] == direction);
        self.rotation_directions[index] = direction;
        self.reset_tick_timer();
    }

    pub fn scale_rotation_speed(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.rotation_speed = (self.rotation_speed * factor).clamp(0.0001, 100.0);
        }
    }

    pub fn is_auto_rotating(&self) -> bool {
        self.auto_rotate_x || self.auto_rotate || self.auto_rotate_z
    }

    pub fn stop_auto_rotate(&mut self) {
        self.auto_rotate_x = false;
        self.auto_rotate = false;
        self.auto_rotate_z = false;
        self.reset_tick_timer();
    }

    /// Fixed-width status; only changes when an axis is toggled.
    pub fn auto_rotation_label(&self) -> String {
        [self.auto_rotate_x, self.auto_rotate, self.auto_rotate_z]
            .into_iter()
            .enumerate()
            .map(|(i, enabled)| {
                if !enabled {
                    '-'
                } else if self.rotation_directions[i] < 0.0 {
                    ['x', 'y', 'z'][i]
                } else {
                    ['X', 'Y', 'Z'][i]
                }
            })
            .collect()
    }

    pub fn tick(&mut self) {
        self.tick_at(Instant::now());
    }

    fn tick_at(&mut self, now: Instant) {
        let raw_dt = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        // Clamp dt so that a long gap (frame skip, slow draw, debugger pause)
        // never produces a visible jump in auto-rotation.
        let dt = raw_dt.min(Self::MAX_DT);
        let step = self.rotation_speed * dt;
        self.rotate_vector([
            if self.auto_rotate_x {
                step * self.rotation_directions[0]
            } else {
                0.
            },
            if self.auto_rotate {
                -step * self.rotation_directions[1]
            } else {
                0.
            },
            if self.auto_rotate_z {
                -step * self.rotation_directions[2]
            } else {
                0.
            },
        ]);
    }

    /// Reset the internal tick timer without applying any rotation.
    /// Call this when skipping frames so the next real tick starts from a
    /// fresh baseline rather than accumulating all the skipped time.
    pub fn reset_tick_timer(&mut self) {
        self.last_tick = Instant::now();
    }

    /// Project a 3D point to 2D using rotation matrices + orthographic projection
    #[cfg(test)]
    pub fn project(&self, x: f64, y: f64, z: f64) -> Projected {
        self.projection_cache().project(x, y, z)
    }

    pub fn toggle_projection(&mut self) {
        self.projection = match self.projection {
            Projection::Orthographic => Projection::Perspective,
            Projection::Perspective => Projection::Orthographic,
        };
    }

    /// Pre-compute sin/cos for the current rotation angles.
    ///
    /// Call this once per frame and then use [`ProjectionCache::project()`]
    /// and [`ProjectionCache::rotate_normal()`] for all per-vertex work.
    pub fn projection_cache(&self) -> ProjectionCache {
        let (sin_x, cos_x) = self.rot_x.sin_cos();
        let (sin_y, cos_y) = self.rot_y.sin_cos();
        let (sin_z, cos_z) = self.rot_z.sin_cos();
        ProjectionCache {
            sin_x,
            cos_x,
            sin_y,
            cos_y,
            sin_z,
            cos_z,
            zoom: self.zoom,
            pan_x: self.pan_x,
            pan_y: self.pan_y,
            target: self.target,
            projection: self.projection,
            distance: self.distance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_sample_unprojection_preserves_world_coordinates_and_perspective_depth() {
        for projection in [Projection::Orthographic, Projection::Perspective] {
            let camera = Camera {
                projection,
                rot_x: 0.7,
                rot_y: -0.4,
                rot_z: 1.2,
                pan_x: 13.,
                pan_y: -7.,
                zoom: 4.,
                target: [2., -3., 4.],
                ..Default::default()
            };
            let cache = camera.projection_cache();
            for world in [[1., 2., 3.], [-7., 8., 2.], [15., -10., 1.]] {
                let p = cache.project(world[0], world[1], world[2]);
                let restored = cache.unproject(p).unwrap();
                for i in 0..3 {
                    assert!((restored[i] - world[i]).abs() < 1e-11);
                }
                let rounded = Projected {
                    z: f64::from(p.z as f32),
                    ..p
                };
                let restored = cache.unproject(rounded).unwrap();
                for i in 0..3 {
                    assert!(
                        (restored[i] - world[i]).abs() < 1e-4,
                        "framebuffer depth is float32"
                    );
                }
            }
        }
    }
    #[test]
    fn chosen_frame_composes_all_axes_without_changing_framing() {
        let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for frame in [RotationFrame::Screen, RotationFrame::Molecule] {
            for axis in [RotationAxis::X, RotationAxis::Y, RotationAxis::Z] {
                for y in [
                    1.1,
                    std::f64::consts::FRAC_PI_2,
                    -std::f64::consts::FRAC_PI_2,
                ] {
                    let mut camera = Camera {
                        rot_x: 0.4,
                        rot_y: y,
                        rot_z: -0.8,
                        rotation_frame: frame,
                        zoom: 2.,
                        pan_x: 3.,
                        pan_y: 4.,
                        target: [1., 2., 3.],
                        ..Default::default()
                    };
                    let before = camera.clone();
                    let matrix =
                        basis.map(|[x, y, z]| before.projection_cache().rotate_normal(x, y, z));
                    let (sin, cos) = 0.1f64.sin_cos();
                    let delta = match axis {
                        RotationAxis::X => [[1., 0., 0.], [0., cos, sin], [0., -sin, cos]],
                        RotationAxis::Y => [[cos, 0., -sin], [0., 1., 0.], [sin, 0., cos]],
                        RotationAxis::Z => [[cos, sin, 0.], [-sin, cos, 0.], [0., 0., 1.]],
                    };
                    let (left, right) = if frame == RotationFrame::Screen {
                        (delta, matrix)
                    } else {
                        (matrix, delta)
                    };
                    camera.rotate_by(axis, 0.1);
                    let result =
                        basis.map(|[x, y, z]| camera.projection_cache().rotate_normal(x, y, z));
                    for col in 0..3 {
                        for row in 0..3 {
                            let expected =
                                (0..3).map(|k| left[k][row] * right[col][k]).sum::<f64>();
                            assert!(
                                (result[col][row] - expected).abs() < 1e-10,
                                "{frame:?} {axis:?} {y}: {} != {}",
                                result[col][row],
                                expected
                            );
                        }
                    }
                    camera.rotate_by(axis, -0.1);
                    for (actual, expected) in basis
                        .map(|[x, y, z]| camera.projection_cache().rotate_normal(x, y, z))
                        .into_iter()
                        .zip(matrix)
                    {
                        for (a, b) in actual.into_iter().zip(expected) {
                            assert!((a - b).abs() < 1e-10);
                        }
                    }
                    assert_eq!(
                        (camera.zoom, camera.pan_x, camera.pan_y, camera.target),
                        (before.zoom, before.pan_x, before.pan_y, before.target)
                    );
                }
            }
        }
    }

    #[test]
    fn frame_toggle_preserves_pose_and_legacy_views_default_to_screen() {
        let mut camera = Camera {
            rot_x: 0.4,
            rot_y: 1.1,
            rot_z: -0.8,
            ..Default::default()
        };
        let angles = [camera.rot_x, camera.rot_y, camera.rot_z];
        camera.toggle_rotation_frame();
        assert_eq!(camera.rotation_frame, RotationFrame::Molecule);
        assert_eq!([camera.rot_x, camera.rot_y, camera.rot_z], angles);
        let mut saved = serde_json::to_value(&camera).unwrap();
        assert_eq!(
            serde_json::from_value::<Camera>(saved.clone())
                .unwrap()
                .rotation_frame,
            RotationFrame::Molecule
        );
        saved.as_object_mut().unwrap().remove("rotation_frame");
        assert_eq!(
            serde_json::from_value::<Camera>(saved)
                .unwrap()
                .rotation_frame,
            RotationFrame::Screen
        );
        camera.reset();
        assert_eq!(camera.rotation_frame, RotationFrame::Molecule);
    }

    #[test]
    fn view_relative_roll_composes_after_orientation_including_gimbal_lock() {
        let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for angles in [
            [0., 0., 0.],
            [0.3, 1.1, -0.9],
            [-0.8, -1.3, 2.],
            [0., std::f64::consts::FRAC_PI_2, 0.],
            [0., -std::f64::consts::FRAC_PI_2, 0.],
        ] {
            let mut camera = Camera {
                rot_x: angles[0],
                rot_y: angles[1],
                rot_z: angles[2],
                zoom: 2.,
                pan_x: 3.,
                target: [1., 2., 3.],
                ..Default::default()
            };
            let before = camera.clone();
            let directions =
                basis.map(|[x, y, z]| camera.projection_cache().rotate_normal(x, y, z));
            camera.rotate_x(-1.);
            let (s, c) = (-Camera::ROT_STEP).sin_cos();
            for ([x, y, z], [a, b, d]) in directions
                .into_iter()
                .zip(basis.map(|[x, y, z]| camera.projection_cache().rotate_normal(x, y, z)))
            {
                for (actual, expected) in
                    [a, b, d].into_iter().zip([x, c * y - s * z, s * y + c * z])
                {
                    assert!((actual - expected).abs() < 1e-10);
                }
            }
            assert_eq!(
                (camera.zoom, camera.pan_x, camera.target),
                (before.zoom, before.pan_x, before.target)
            );
            camera.rotate_x(1.);
            for ([x, y, z], expected) in basis.into_iter().zip(directions) {
                let actual = camera.projection_cache().rotate_normal(x, y, z);
                for (a, b) in actual.into_iter().zip(expected) {
                    assert!((a - b).abs() < 1e-10);
                }
            }
        }
        let mut locked = Camera {
            rot_y: std::f64::consts::FRAC_PI_2,
            ..Default::default()
        };
        locked.rotate_x(0.);
        let normal = locked.projection_cache().rotate_normal(0., 1., 0.);
        assert!((normal[1] - 1.).abs() < 1e-10);
    }

    #[test]
    fn each_auto_rotation_axis_toggles_and_stops_independently() {
        for (axis, expected, label) in [
            (RotationAxis::X, [0.012, 0.0, 0.0], "X--"),
            (RotationAxis::Y, [0.0, -0.012, 0.0], "-Y-"),
            (RotationAxis::Z, [0.0, 0.0, -0.012], "--Z"),
        ] {
            let mut camera = Camera::default();
            camera.toggle_auto_rotate(axis);
            assert!(camera.is_auto_rotating());
            assert_eq!(camera.auto_rotation_label(), label);
            camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
            let angles = [camera.rot_x, camera.rot_y, camera.rot_z];
            for (actual, expected) in angles.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-12);
            }
            camera.toggle_auto_rotate(axis);
            camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
            assert_eq!([camera.rot_x, camera.rot_y, camera.rot_z], angles);
            assert!(!camera.is_auto_rotating());
            assert_eq!(camera.auto_rotation_label(), "---");
        }
    }

    #[test]
    fn auto_rotation_axes_combine_and_reset_clears_all() {
        let mut camera = Camera::default();
        for axis in [RotationAxis::X, RotationAxis::Y, RotationAxis::Z] {
            camera.toggle_auto_rotate(axis);
        }
        assert_eq!(camera.auto_rotation_label(), "XYZ");
        camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
        let x = camera.rot_x;
        let z = camera.rot_z;
        camera.toggle_auto_rotate(RotationAxis::Y);
        assert_eq!(camera.auto_rotation_label(), "X-Z");
        camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
        assert!(camera.rot_x > x);
        assert!(camera.rot_z < z);
        camera.reset();
        assert!(!camera.is_auto_rotating());
        assert_eq!([camera.rot_x, camera.rot_y, camera.rot_z], [0.0; 3]);
    }

    #[test]
    fn auto_rotation_speed_is_independent_of_tick_frequency() {
        for rotation_frame in [RotationFrame::Screen, RotationFrame::Molecule] {
            let mut slow = Camera {
                rot_x: 0.3,
                rot_y: -0.5,
                rot_z: 0.9,
                rotation_frame,
                ..Default::default()
            };
            for axis in [RotationAxis::X, RotationAxis::Y, RotationAxis::Z] {
                slow.toggle_auto_rotate(axis);
            }
            let mut fast = slow.clone();
            slow.tick_at(slow.last_tick + std::time::Duration::from_millis(60));
            for _ in 0..3 {
                fast.tick_at(fast.last_tick + std::time::Duration::from_millis(20));
            }
            for (a, b) in [slow.rot_x, slow.rot_y, slow.rot_z]
                .into_iter()
                .zip([fast.rot_x, fast.rot_y, fast.rot_z])
            {
                assert!((a - b).abs() < 1e-12, "{rotation_frame:?}: {a} != {b}");
            }
        }
    }

    #[test]
    fn stopping_all_axes_preserves_the_current_view() {
        let mut camera = Camera {
            rot_x: 0.2,
            rot_y: -0.4,
            rot_z: 0.7,
            zoom: 2.0,
            pan_x: 3.0,
            pan_y: -5.0,
            ..Camera::default()
        };
        for axis in [RotationAxis::X, RotationAxis::Y, RotationAxis::Z] {
            camera.toggle_auto_rotate(axis);
        }
        let before = camera.clone();
        camera.stop_auto_rotate();
        camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
        assert!(!camera.is_auto_rotating());
        assert_eq!(camera.auto_rotation_label(), "---");
        assert_eq!(camera.rot_x, before.rot_x);
        assert_eq!(camera.rot_y, before.rot_y);
        assert_eq!(camera.rot_z, before.rot_z);
        assert_eq!(camera.zoom, before.zoom);
        assert_eq!(camera.pan_x, before.pan_x);
        assert_eq!(camera.pan_y, before.pan_y);
    }

    #[test]
    fn project_identity_negates_x() {
        // With identity rotation (all angles zero) and unit zoom,
        // a point at positive world-X should project to negative screen-X.
        // This ensures a right-handed coordinate system so L-amino acids
        // are not rendered as their mirror-image D-amino acids.
        let cam = Camera::default();
        let p = cam.project(1.0, 0.0, 0.0);
        assert!(
            p.x < 0.0,
            "positive world-X should project to negative screen-X, got {}",
            p.x
        );
        assert!(
            (p.y).abs() < 1e-12,
            "Y should be zero for a point on the X axis"
        );
    }

    #[test]
    fn project_identity_preserves_y() {
        // Y axis should pass through without negation.
        let cam = Camera::default();
        let p = cam.project(0.0, 1.0, 0.0);
        assert!(
            p.y > 0.0,
            "positive world-Y should project to positive screen-Y, got {}",
            p.y
        );
        assert!(
            (p.x).abs() < 1e-12,
            "X should be zero for a point on the Y axis"
        );
    }

    #[test]
    fn project_respects_zoom_and_pan() {
        let cam = Camera {
            zoom: 2.0,
            pan_x: 5.0,
            pan_y: 3.0,
            ..Camera::default()
        };
        let p = cam.project(1.0, 1.0, 0.0);
        // x = -1.0 * 2.0 + 5.0 = 3.0
        assert!((p.x - 3.0).abs() < 1e-12, "expected x=3.0, got {}", p.x);
        // y = 1.0 * 2.0 + 3.0 = 5.0
        assert!((p.y - 5.0).abs() < 1e-12, "expected y=5.0, got {}", p.y);
    }

    #[test]
    fn rotate_y_produces_negative_delta() {
        let mut cam = Camera::default();
        cam.rotate_y(1.0);
        assert!(
            cam.rot_y < 0.0,
            "rotate_y(+1) should decrease rot_y, got {}",
            cam.rot_y
        );
    }

    #[test]
    fn rotate_z_produces_negative_delta() {
        let mut cam = Camera::default();
        cam.rotate_z(1.0);
        assert!(
            cam.rot_z < 0.0,
            "rotate_z(+1) should decrease rot_z, got {}",
            cam.rot_z
        );
    }

    #[test]
    fn tick_clamps_large_dt() {
        // Simulate a long gap (e.g. frame skip) by creating a camera whose
        // last_tick is far in the past, then calling tick().  The rotation
        // should be clamped to MAX_DT worth of movement.
        // Manually set last_tick 500ms in the past (way more than MAX_DT)
        let mut cam = Camera {
            auto_rotate: true,
            last_tick: Instant::now() - std::time::Duration::from_millis(500),
            ..Camera::default()
        };
        cam.tick();
        // Expected rotation ≈ -AUTO_ROTATE_SPEED * MAX_DT = -0.6 * 0.066 = -0.0396
        // Without clamping it would be -0.6 * 0.5 = -0.3
        let expected_max = Camera::AUTO_ROTATE_SPEED * Camera::MAX_DT;
        assert!(
            cam.rot_y.abs() <= expected_max + 0.001,
            "rotation should be clamped to at most {:0.4} rad, got {:0.4}",
            expected_max,
            cam.rot_y.abs()
        );
    }

    #[test]
    fn reset_tick_timer_prevents_jump() {
        // After reset_tick_timer(), the next tick() should see near-zero dt
        // and apply negligible rotation.
        // Set last_tick far in the past
        // Reset timer (as the main loop does during frame skips)
        let mut cam = Camera {
            auto_rotate: true,
            last_tick: Instant::now() - std::time::Duration::from_secs(2),
            ..Camera::default()
        };
        cam.reset_tick_timer();
        // Immediately tick — dt should be ~0
        cam.tick();
        assert!(
            cam.rot_y.abs() < 0.001,
            "rotation after reset_tick_timer + immediate tick should be ~0, got {}",
            cam.rot_y
        );
    }

    #[test]
    fn projection_cache_matches_camera_project() {
        // ProjectionCache::project() must produce identical results to
        // Camera::project() for any rotation/zoom/pan combination.
        let cam = Camera {
            rot_x: 0.7,
            rot_y: -1.2,
            rot_z: 0.3,
            zoom: 2.5,
            pan_x: 10.0,
            pan_y: -5.0,
            ..Camera::default()
        };

        let cache = cam.projection_cache();
        let points = [
            (1.0, 2.0, 3.0),
            (-4.0, 0.5, -1.0),
            (0.0, 0.0, 0.0),
            (100.0, -200.0, 50.0),
        ];
        for (x, y, z) in points {
            let a = cam.project(x, y, z);
            let b = cache.project(x, y, z);
            assert!((a.x - b.x).abs() < 1e-12, "x mismatch for ({x},{y},{z})");
            assert!((a.y - b.y).abs() < 1e-12, "y mismatch for ({x},{y},{z})");
            assert!((a.z - b.z).abs() < 1e-12, "z mismatch for ({x},{y},{z})");
        }
    }

    #[test]
    fn projection_cache_rotate_normal_matches() {
        // Verify rotate_normal matches the standalone rotate_normal logic.
        let cam = Camera {
            rot_x: 0.5,
            rot_y: -0.8,
            rot_z: 1.1,
            ..Camera::default()
        };

        let cache = cam.projection_cache();

        // Manually compute the expected rotation (same math as Camera::project
        // but without zoom/pan, and without X negation).
        let normals = [
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (0.577, 0.577, 0.577),
        ];
        for (nx, ny, nz) in normals {
            let result = cache.rotate_normal(nx, ny, nz);

            // Reproduce the rotation manually
            let (sin_x, cos_x) = cam.rot_x.sin_cos();
            let y1 = ny * cos_x - nz * sin_x;
            let z1 = ny * sin_x + nz * cos_x;
            let (sin_y, cos_y) = cam.rot_y.sin_cos();
            let x2 = nx * cos_y + z1 * sin_y;
            let z2 = -nx * sin_y + z1 * cos_y;
            let (sin_z, cos_z) = cam.rot_z.sin_cos();
            let x3 = x2 * cos_z - y1 * sin_z;
            let y3 = x2 * sin_z + y1 * cos_z;

            assert!((result[0] - x3).abs() < 1e-12, "nx mismatch");
            assert!((result[1] - y3).abs() < 1e-12, "ny mismatch");
            assert!((result[2] - z2).abs() < 1e-12, "nz mismatch");
        }
    }
}

#[cfg(test)]
mod perspective_tests {
    use super::*;
    #[test]
    fn perspective_foreshortens_and_depth_is_monotonic() {
        let mut c = Camera {
            distance: 100.0,
            ..Camera::default()
        };
        assert_eq!(c.project(5.0, 0.0, -20.0).x, c.project(5.0, 0.0, 20.0).x);
        c.toggle_projection();
        let near = c.project(5.0, 0.0, -20.0);
        let far = c.project(5.0, 0.0, 20.0);
        assert!(near.x.abs() > far.x.abs());
        assert!(near.z < far.z);
        assert!(!c.project(0.0, 0.0, -101.0).x.is_finite());
        let zoom = c.zoom;
        c.toggle_projection();
        assert_eq!(zoom, c.zoom);
    }
}

#[cfg(test)]
mod rotation_control_tests {
    use super::*;
    #[test]
    fn reverse_keys_reverse_an_active_axis_and_toggle_off() {
        for axis in [RotationAxis::X, RotationAxis::Y, RotationAxis::Z] {
            let mut camera = Camera::default();
            camera.toggle_auto_rotate(axis);
            camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
            let forward = [camera.rot_x, camera.rot_y, camera.rot_z];
            camera.toggle_rotation_direction(axis, -1.0);
            assert!(camera.is_auto_rotating());
            camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
            assert!(
                [camera.rot_x, camera.rot_y, camera.rot_z]
                    .iter()
                    .all(|v| v.abs() < 1e-12)
            );
            assert!(forward.iter().any(|v| v.abs() > 0.0));
            camera.toggle_rotation_direction(axis, -1.0);
            assert!(!camera.is_auto_rotating());
        }
    }
    #[test]
    fn speed_controls_scale_elapsed_time_motion() {
        let mut camera = Camera::default();
        camera.toggle_auto_rotate(RotationAxis::X);
        camera.scale_rotation_speed(0.5);
        camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
        assert!((camera.rot_x - 0.006).abs() < 1e-12);
        camera.scale_rotation_speed(2.0);
        camera.tick_at(camera.last_tick + std::time::Duration::from_millis(20));
        assert!((camera.rot_x - 0.018).abs() < 1e-12);
        for factor in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            camera.scale_rotation_speed(factor);
            assert_eq!(camera.rotation_speed, 0.6);
        }
    }
}
