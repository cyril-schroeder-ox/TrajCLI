//! A periodic cell in the same displayed coordinate frame as the molecules.
use crate::{
    model::protein::Protein,
    render::{camera::Camera, framebuffer::Framebuffer},
};
use std::{io::BufRead, path::Path};
pub type BoxCorners = [[f64; 3]; 8];
/// Exact minimum-image geometry for any supported non-singular triclinic cell.
/// The reciprocal-vector bounds include every lattice point that can improve
/// the initial nearest-integer candidate; component-wise rounding alone is not
/// correct for tilted cells. Rotation of the whole scene preserves this metric.
#[derive(Clone, Debug)]
pub struct Cell {
    vectors: [[f64; 3]; 3],
    reciprocal: [[f64; 3]; 3],
    orthogonal: bool,
}
impl Cell {
    pub fn from_corners(corners: &BoxCorners) -> anyhow::Result<Self> {
        let vectors = [4, 2, 1].map(|k| std::array::from_fn(|j| corners[k][j] - corners[0][j]));
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let det = dot(vectors[0], cross(vectors[1], vectors[2]));
        anyhow::ensure!(
            corners.iter().flatten().all(|v| v.is_finite()) && det.abs() > 1e-8,
            "Invalid periodic cell; periodic analysis is unavailable"
        );
        let reciprocal = [
            cross(vectors[1], vectors[2]),
            cross(vectors[2], vectors[0]),
            cross(vectors[0], vectors[1]),
        ]
        .map(|r| r.map(|v| v / det));
        let radius = vectors
            .iter()
            .map(|v| dot(*v, *v).sqrt() * 0.5)
            .sum::<f64>();
        let bound = reciprocal
            .iter()
            .map(|r| 2.0 * (radius * dot(*r, *r).sqrt()).ceil() + 3.0)
            .product::<f64>();
        anyhow::ensure!(
            bound <= 250000.0,
            "Periodic cell is too ill-conditioned for exact minimum-image analysis"
        );
        let orthogonal = [(0, 1), (0, 2), (1, 2)].iter().all(|&(i, j)| {
            dot(vectors[i], vectors[j]).abs()
                < 1e-12 * (dot(vectors[i], vectors[i]) * dot(vectors[j], vectors[j])).sqrt()
        });
        Ok(Self {
            vectors,
            reciprocal,
            orthogonal,
        })
    }
    pub(crate) fn fractional(&self, point: [f64; 3]) -> [f64; 3] {
        self.reciprocal.map(|r| dot(point, r))
    }
    pub(crate) fn fractional_extents(&self, radius: f64) -> [f64; 3] {
        self.reciprocal.map(|r| radius * dot(r, r).sqrt() + 1e-10)
    }
    pub fn displacement(&self, d: [f64; 3]) -> [f64; 3] {
        let f = self.reciprocal.map(|r| dot(d, r));
        let rounded = f.map(f64::round);
        let shift = |n: [f64; 3]| {
            std::array::from_fn(|j| {
                d[j] - n[0] * self.vectors[0][j]
                    - n[1] * self.vectors[1][j]
                    - n[2] * self.vectors[2][j]
            })
        };
        let mut best = shift(rounded);
        if self.orthogonal {
            return best;
        }
        let mut squared = dot(best, best);
        let radius = squared.sqrt();
        let ranges: [(i64, i64); 3] = std::array::from_fn(|i| {
            let extent = radius * dot(self.reciprocal[i], self.reciprocal[i]).sqrt() + 1e-10;
            (
                (f[i] - extent).ceil() as i64,
                (f[i] + extent).floor() as i64,
            )
        });
        for i in ranges[0].0..=ranges[0].1 {
            for j in ranges[1].0..=ranges[1].1 {
                for k in ranges[2].0..=ranges[2].1 {
                    let candidate = shift([i as f64, j as f64, k as f64]);
                    let q = dot(candidate, candidate);
                    if q < squared {
                        squared = q;
                        best = candidate;
                    }
                }
            }
        }
        best
    }
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn draw(fb: &mut Framebuffer, camera: &Camera, corners: &BoxCorners, color: [u8; 3]) {
    let cache = camera.projection_cache();
    let half_w = fb.width as f64 / 2.0;
    let half_h = fb.height as f64 / 2.0;
    let points = corners.map(|p| {
        let p = cache.project(p[0], p[1], p[2]);
        [p.x + half_w, half_h - p.y, p.z]
    });
    fb.begin_context();
    for (i, &point) in points.iter().enumerate() {
        for bit in [1, 2, 4] {
            let j = i ^ bit;
            if i < j && point.iter().chain(points[j].iter()).all(|v| v.is_finite()) {
                fb.draw_line_3d(point, points[j], color);
            }
        }
    }
    fb.drawing_context = false;
}
pub fn geometry_center(protein: &Protein, show_ligands: bool) -> [f64; 3] {
    let mut sum = [0.0; 3];
    let mut n = 0;
    for p in visible_points(protein, show_ligands) {
        for i in 0..3 {
            sum[i] += p[i];
        }
        n += 1;
    }
    if n > 0 {
        sum.map(|v| v / n as f64)
    } else {
        [0.0; 3]
    }
}
pub fn visible_points(
    protein: &Protein,
    show_ligands: bool,
) -> impl Iterator<Item = [f64; 3]> + '_ {
    protein
        .chains
        .iter()
        .flat_map(|c| &c.residues)
        .flat_map(|r| &r.atoms)
        .chain(
            protein
                .ligands
                .iter()
                .filter(move |_| show_ligands)
                .flat_map(|l| &l.atoms),
        )
        .map(|a| [a.x, a.y, a.z])
}
/// Build conventional crystallographic axes from lengths (Å) and angles (degrees).
/// Invalid metadata is an error, never an implicit non-periodic scene.
pub fn from_dimensions(dimensions: [f64; 6]) -> anyhow::Result<BoxCorners> {
    let [a, b, c, alpha, beta, gamma] = dimensions;
    anyhow::ensure!(
        dimensions.iter().all(|v| v.is_finite())
            && [a, b, c].iter().all(|v| *v > 0.0)
            && [alpha, beta, gamma].iter().all(|v| *v > 0.0 && *v < 180.0),
        "Invalid periodic cell lengths or angles"
    );
    let (alpha, beta, gamma) = (alpha.to_radians(), beta.to_radians(), gamma.to_radians());
    let cx = c * beta.cos();
    let cy = c * (alpha.cos() - beta.cos() * gamma.cos()) / gamma.sin();
    let cz2 = c * c - cx * cx - cy * cy;
    anyhow::ensure!(cz2 > 0.0, "Singular periodic cell");
    let vectors = [
        [a, 0.0, 0.0],
        [b * gamma.cos(), b * gamma.sin(), 0.0],
        [cx, cy, cz2.sqrt()],
    ];
    let corners = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            (if i & 4 != 0 { vectors[0][j] } else { 0.0 })
                + (if i & 2 != 0 { vectors[1][j] } else { 0.0 })
                + (if i & 1 != 0 { vectors[2][j] } else { 0.0 })
        })
    });
    Cell::from_corners(&corners)?;
    Ok(corners)
}

/// wwPDB uses a 1 Å orthogonal cell as a non-crystallographic placeholder.
/// Do not apply this rule to trajectory cells: those are supplied explicitly.
pub fn imported_cell(dimensions: [f64; 6]) -> anyhow::Result<Option<BoxCorners>> {
    if dimensions
        .iter()
        .zip([1., 1., 1., 90., 90., 90.])
        .all(|(a, b)| (a - b).abs() < 1e-6)
    {
        return Ok(None);
    }
    from_dimensions(dimensions).map(Some)
}

/// Keep CRYST1 even when the permissive atomic-coordinate parser drops metadata.
/// Read only the PDB header, and fail closed when a cell record is malformed.
pub fn from_pdb(path: &Path) -> anyhow::Result<Option<BoxCorners>> {
    let input = std::io::BufReader::new(std::fs::File::open(path)?);
    for line in input.lines() {
        let line = line?;
        if line.starts_with("ATOM  ") || line.starts_with("HETATM") {
            break;
        }
        if line.starts_with("CRYST1") {
            let mut values = [0.0; 6];
            for (i, (a, b)) in [(6, 15), (15, 24), (24, 33), (33, 40), (40, 47), (47, 54)]
                .into_iter()
                .enumerate()
            {
                values[i] = line
                    .get(a..b)
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .ok_or_else(|| anyhow::anyhow!("Malformed CRYST1 periodic cell"))?;
            }
            return imported_cell(values);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tilted_pdb_cell_has_the_correct_lengths_and_shear() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        writeln!(
            file,
            "CRYST1   10.000   20.000   30.000  90.00  90.00  60.00 P 1           1"
        )
        .unwrap();
        let corners = from_pdb(file.path()).unwrap().unwrap();
        assert!((corners[4][0] - 10.0).abs() < 1e-10);
        assert!((corners[2][0] - 10.0).abs() < 1e-10);
        assert!((corners[2][1] - 20.0 * 60f64.to_radians().sin()).abs() < 1e-10);
        assert!((corners[1][2] - 30.0).abs() < 1e-10);
    }
    #[test]
    fn invalid_cell_is_never_treated_as_non_periodic() {
        assert!(from_dimensions([10.0, 0.0, 10.0, 90.0, 90.0, 90.0]).is_err());
        assert!(from_dimensions([10.0, 10.0, 10.0, 5.0, 5.0, 170.0]).is_err());
        let mut file = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        writeln!(file, "CRYST1 malformed").unwrap();
        assert!(from_pdb(file.path()).is_err());
    }
    #[test]
    fn framing_aims_at_the_geometry_centre_without_changing_coordinates() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = crate::app::App::new(
            protein,
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: crate::app::RenderMode::Braille,
                viz_mode: crate::app::VizMode::Backbone,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            100,
            35,
            ratatui_image::picker::Picker::halfblocks(),
            false,
        );
        for chain in &mut app.protein.chains {
            for residue in &mut chain.residues {
                for atom in &mut residue.atoms {
                    atom.x += 200.0;
                    atom.y -= 30.0;
                }
            }
        }
        let before: Vec<_> = visible_points(&app.protein, true).collect();
        app.camera.rot_y = 0.7;
        app.fit_current_scene(100, 35);
        assert_eq!(
            before,
            visible_points(&app.protein, true).collect::<Vec<_>>()
        );
        assert_eq!(app.camera.rot_y, 0.7);
        let center = geometry_center(&app.protein, true);
        let projected = app
            .camera
            .projection_cache()
            .project(center[0], center[1], center[2]);
        assert!(projected.x.abs() < 1e-10 && projected.y.abs() < 1e-10);
        assert!(app.camera.zoom > 0.0);
        app.camera.pan_x = 12.0;
        app.camera.pan_y = -4.0;
        app.camera.rot_z = 1.3;
        let before = app.camera.clone();
        let replacement = app.protein.clone();
        app.replace_visible_atoms(replacement);
        assert_eq!(app.camera.target, before.target);
        assert_eq!(app.camera.zoom, before.zoom);
        assert_eq!(app.camera.pan_x, before.pan_x);
        assert_eq!(app.camera.pan_y, before.pan_y);
        assert_eq!(app.camera.rot_y, before.rot_y);
        assert_eq!(app.camera.rot_z, before.rot_z);
    }
    #[test]
    fn exact_minimum_images_match_mdanalysis_for_tilted_and_rotated_cells() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/minimum-images.json")).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let vectors: [[f64; 3]; 3] = serde_json::from_value(case["vectors"].clone()).unwrap();
            let corners = std::array::from_fn(|k| {
                std::array::from_fn(|j| {
                    (if k & 4 != 0 { vectors[0][j] } else { 0.0 })
                        + (if k & 2 != 0 { vectors[1][j] } else { 0.0 })
                        + (if k & 1 != 0 { vectors[2][j] } else { 0.0 })
                })
            });
            let cell = Cell::from_corners(&corners).unwrap();
            let delta: [f64; 3] = serde_json::from_value(case["delta"].clone()).unwrap();
            let mic = cell.displacement(delta);
            let distance = dot(mic, mic).sqrt();
            assert!(
                (distance - case["distance"].as_f64().unwrap()).abs() < 1e-4,
                "{case}: {distance}"
            );
        }
    }
}
