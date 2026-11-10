//! Bounded coarse Gaussian density surface; uses the already PBC-processed scene.
//! Separable Gaussian deposition and marching tetrahedra avoid external tools.
//! Grid/triangle budgets coarsen the complete surface instead of truncating it.
use crate::{
    model::protein::Protein,
    render::{
        color::{ColorScheme, color_to_rgb},
        hd::RenderOptions,
        ribbon::RibbonTriangle,
    },
};
#[derive(Clone, Copy)]
struct Point {
    position: [f64; 3],
    color: [u8; 3],
    sigma: f64,
}
const MAX_AXIS: usize = 80;
const MAX_TRIANGLES: usize = 250_000;
const ISO: f32 = 0.5;
fn points(
    protein: &Protein,
    colours: &ColorScheme,
    options: RenderOptions,
    ligands: bool,
) -> Vec<Point> {
    let mut points = Vec::new();
    let mut add = |atom: &crate::model::protein::Atom, color| {
        let element = atom.element.trim().to_ascii_uppercase();
        if !options.hydrogens && matches!(element.as_str(), "H" | "D" | "T") {
            return;
        }
        let sigma = match element.as_str() {
            "H" | "D" | "T" => 1.0,
            "O" => 1.2,
            "N" => 1.3,
            "S" | "P" => 1.5,
            _ => 1.4,
        };
        points.push(Point {
            position: [atom.x, atom.y, atom.z],
            color,
            sigma,
        });
    };
    for chain in &protein.chains {
        for residue in &chain.residues {
            for atom in &residue.atoms {
                add(atom, color_to_rgb(colours.atom_color(atom, residue, chain)));
            }
        }
    }
    if ligands {
        for ligand in &protein.ligands {
            for atom in &ligand.atoms {
                add(atom, color_to_rgb(colours.ligand_atom_color(atom, ligand)));
            }
        }
    }
    points
}
#[cfg(test)]
pub fn generate(
    protein: &Protein,
    colours: &ColorScheme,
    options: RenderOptions,
    ligands: bool,
) -> Vec<RibbonTriangle> {
    generate_bounded(
        protein,
        colours,
        options,
        ligands,
        options.quality.triangle_budget(),
    )
}
pub fn generate_bounded(
    protein: &Protein,
    colours: &ColorScheme,
    options: RenderOptions,
    ligands: bool,
    budget: usize,
) -> Vec<RibbonTriangle> {
    let atoms = points(protein, colours, options, ligands);
    if atoms.is_empty() {
        return Vec::new();
    }
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for atom in &atoms {
        for axis in 0..3 {
            low[axis] = low[axis].min(atom.position[axis] - 5.0);
            high[axis] = high[axis].max(atom.position[axis] + 5.0);
        }
    }
    let extent = (0..3).map(|i| high[i] - low[i]).fold(0.0, f64::max);
    let max_axis =
        (if options.high_quality { 128 } else { MAX_AXIS }) + (options.quality.scale() - 1) * 24;
    let max_triangles = if options.high_quality {
        750_000
    } else {
        MAX_TRIANGLES
    };
    let max_triangles = (max_triangles * options.quality.scale()).min(budget);
    let requested = if options.high_quality {
        options.surface_spacing.min(1.0)
    } else {
        options.surface_spacing
    };
    let mut spacing = (requested.clamp(0.75, 4.0) / (options.quality.scale() as f64).sqrt())
        .max(0.4)
        .max(extent / (max_axis - 2) as f64);
    loop {
        let dimensions =
            std::array::from_fn(|i| ((high[i] - low[i]) / spacing).ceil() as usize + 1);
        if let Some(mut mesh) = grid(&atoms, low, dimensions, spacing, max_triangles) {
            if colours.scheme_type == super::color::ColorSchemeType::Electrostatic {
                let mut shading = Vec::with_capacity(mesh.len() * 3);
                for tri in &mut mesh {
                    let old = tri.smooth.as_ref().unwrap().vertices();
                    let mut average = [0u32; 3];
                    for (i, (normal, _)) in old.iter().enumerate() {
                        let p = std::array::from_fn(|k| tri.verts[i][k] + normal[k] * 1.4);
                        let rgb = colours.potential_color(p).unwrap_or([160; 3]);
                        for k in 0..3 {
                            average[k] += u32::from(rgb[k]);
                        }
                        shading.push((*normal, rgb));
                    }
                    tri.color = average.map(|v| (v / 3) as u8);
                }
                let values = std::sync::Arc::new(shading);
                for (i, tri) in mesh.iter_mut().enumerate() {
                    tri.smooth = Some(super::ribbon::SmoothTriangle {
                        values: values.clone(),
                        offset: i * 3,
                    });
                }
            }
            return mesh;
        }
        spacing *= 1.35;
    }
}
fn grid(
    atoms: &[Point],
    origin: [f64; 3],
    n: [usize; 3],
    spacing: f64,
    max_triangles: usize,
) -> Option<Vec<RibbonTriangle>> {
    let mut density = vec![[0.0f32; 4]; n.iter().product()];
    let index = |x, y, z| x + n[0] * (y + n[1] * z);
    for atom in atoms {
        let centre = std::array::from_fn::<_, 3, _>(|i| (atom.position[i] - origin[i]) / spacing);
        let radius = 3.0 * atom.sigma / spacing;
        let start: [usize; 3] =
            std::array::from_fn(|i| (centre[i] - radius).ceil().max(0.0) as usize);
        let end: [usize; 3] =
            std::array::from_fn(|i| ((centre[i] + radius).floor() as usize).min(n[i] - 1));
        let mut weights = [[0.0f32; 32]; 3];
        for axis in 0..3 {
            for cell in start[axis]..=end[axis] {
                let d = (cell as f64 - centre[axis]) * spacing;
                weights[axis][cell - start[axis]] =
                    (-d * d / (2.0 * atom.sigma * atom.sigma)).exp() as f32;
            }
        }
        for z in start[2]..=end[2] {
            for y in start[1]..=end[1] {
                for x in start[0]..=end[0] {
                    let w = weights[0][x - start[0]]
                        * weights[1][y - start[1]]
                        * weights[2][z - start[2]];
                    let sample = &mut density[index(x, y, z)];
                    sample[0] += w;
                    for c in 0..3 {
                        sample[c + 1] += w * f32::from(atom.color[c]);
                    }
                }
            }
        }
    }
    let offsets = [
        [0, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
        [1, 1, 0],
        [0, 0, 1],
        [1, 0, 1],
        [0, 1, 1],
        [1, 1, 1],
    ];
    let tetrahedra = [
        [0, 1, 3, 7],
        [0, 3, 2, 7],
        [0, 2, 6, 7],
        [0, 6, 4, 7],
        [0, 4, 5, 7],
        [0, 5, 1, 7],
    ];
    let mut mesh = Vec::new();
    let mut shading = Vec::new();
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let corners = offsets.map(|o| [x + o[0], y + o[1], z + o[2]]);
                let samples = corners.map(|p| density[index(p[0], p[1], p[2])]);
                if samples.iter().all(|s| s[0] < ISO) || samples.iter().all(|s| s[0] >= ISO) {
                    continue;
                }
                let positions: [[f64; 3]; 8] =
                    corners.map(|p| std::array::from_fn(|i| origin[i] + p[i] as f64 * spacing));
                // Central differences of the same density field give consistent
                // normals at shared vertices, independent of tetrahedron faces.
                let gradients = corners.map(|p| {
                    std::array::from_fn::<_, 3, _>(|axis| {
                        let mut low = p;
                        let mut high = p;
                        low[axis] = p[axis].saturating_sub(1);
                        high[axis] = (p[axis] + 1).min(n[axis] - 1);
                        -f64::from(
                            density[index(high[0], high[1], high[2])][0]
                                - density[index(low[0], low[1], low[2])][0],
                        )
                    })
                });
                for tetra in tetrahedra {
                    let mut inside = [0usize; 4];
                    let mut outside = [0usize; 4];
                    let mut ni = 0;
                    let mut no = 0;
                    for i in tetra {
                        if samples[i][0] >= ISO {
                            inside[ni] = i;
                            ni += 1;
                        } else {
                            outside[no] = i;
                            no += 1;
                        }
                    }
                    if ni == 0 || no == 0 {
                        continue;
                    }
                    let crossing = |a: usize, b: usize| {
                        let t = f64::from((ISO - samples[a][0]) / (samples[b][0] - samples[a][0]));
                        let p = std::array::from_fn(|i| {
                            positions[a][i] + t * (positions[b][i] - positions[a][i])
                        });
                        let color = std::array::from_fn(|c| {
                            let ca = samples[a][c + 1] / samples[a][0].max(1e-8);
                            let cb = samples[b][c + 1] / samples[b][0].max(1e-8);
                            (f64::from(ca) + t * f64::from(cb - ca)).clamp(0.0, 255.0) as u8
                        });
                        let gradient = std::array::from_fn(|i| {
                            gradients[a][i] + t * (gradients[b][i] - gradients[a][i])
                        });
                        (p, color, gradient)
                    };
                    let mut emit = |vertices: [([f64; 3], [u8; 3], [f64; 3]); 3]| {
                        let verts = vertices.map(|v| v.0);
                        let a = std::array::from_fn::<_, 3, _>(|i| verts[1][i] - verts[0][i]);
                        let b = std::array::from_fn::<_, 3, _>(|i| verts[2][i] - verts[0][i]);
                        let mut normal = [
                            a[1] * b[2] - a[2] * b[1],
                            a[2] * b[0] - a[0] * b[2],
                            a[0] * b[1] - a[1] * b[0],
                        ];
                        let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
                        if length < 1e-10 {
                            return;
                        }
                        let direction = (0..3)
                            .map(|i| normal[i] * (positions[inside[0]][i] - verts[0][i]))
                            .sum::<f64>();
                        normal =
                            normal.map(|v| v / length * if direction > 0.0 { -1.0 } else { 1.0 });
                        let color = std::array::from_fn(|c| {
                            (vertices.iter().map(|v| u16::from(v.1[c])).sum::<u16>() / 3) as u8
                        });
                        shading.extend(vertices.map(|v| {
                            let length = v.2.iter().map(|n| n * n).sum::<f64>().sqrt();
                            (
                                if length > 1e-10 {
                                    v.2.map(|n| n / length)
                                } else {
                                    normal
                                },
                                v.1,
                            )
                        }));
                        mesh.push(RibbonTriangle {
                            verts,
                            color,
                            normal,
                            surface: true,
                            material: None,
                            smooth: None,
                            colour_override: false,
                        });
                    };
                    match ni {
                        1 => emit([
                            crossing(inside[0], outside[0]),
                            crossing(inside[0], outside[1]),
                            crossing(inside[0], outside[2]),
                        ]),
                        3 => emit([
                            crossing(outside[0], inside[0]),
                            crossing(outside[0], inside[1]),
                            crossing(outside[0], inside[2]),
                        ]),
                        2 => {
                            let p = [
                                crossing(inside[0], outside[0]),
                                crossing(inside[0], outside[1]),
                                crossing(inside[1], outside[0]),
                                crossing(inside[1], outside[1]),
                            ];
                            emit([p[0], p[1], p[2]]);
                            emit([p[1], p[3], p[2]]);
                        }
                        _ => unreachable!(),
                    }
                    if mesh.len() > max_triangles {
                        return None;
                    }
                }
            }
        }
    }
    let values = std::sync::Arc::new(shading);
    for (i, tri) in mesh.iter_mut().enumerate() {
        tri.smooth = Some(super::ribbon::SmoothTriangle {
            values: values.clone(),
            offset: i * 3,
        });
    }
    Some(mesh)
}
/// Shared full-detail export geometry, using the same display coordinates.
pub fn scene_mesh(
    protein: &Protein,
    colours: &ColorScheme,
    mode: crate::app::VizMode,
    options: RenderOptions,
    ligands: bool,
) -> anyhow::Result<Vec<RibbonTriangle>> {
    scene_mesh_bounded(
        protein,
        colours,
        mode,
        options,
        ligands,
        options.quality.triangle_budget(),
    )
}
pub fn scene_mesh_bounded(
    protein: &Protein,
    colours: &ColorScheme,
    mode: crate::app::VizMode,
    mut options: RenderOptions,
    ligands: bool,
    budget: usize,
) -> anyhow::Result<Vec<RibbonTriangle>> {
    options.high_quality = true;
    let mut mesh = Vec::new();
    if mode.uses_mesh() {
        let lod = super::ribbon::RibbonLod::for_residue_count(protein.residue_count())
            .with_widths(options.helix_width, options.sheet_width)
            .with_radius(options.tube_radius_scale)
            .with_nucleotides(options.nucleotide_style, options.hydrogens)
            .with_style(mode.ribbon_style())
            .with_quality(options.quality)
            .bounded(protein, budget / 2)?;
        super::ribbon::generate_ribbon_mesh_with_lod(protein, colours, lod, &mut mesh);
        if mode == crate::app::VizMode::Surface {
            mesh.extend(generate_bounded(
                protein,
                colours,
                options,
                ligands,
                budget / 2,
            ));
        }
    }
    for tri in &mut mesh {
        let p = std::array::from_fn(|i| (tri.verts[0][i] + tri.verts[1][i] + tri.verts[2][i]) / 3.);
        tri.material = colours.group_material(p);
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gaussian_mesh_is_bounded_translation_invariant_and_keeps_input_coordinates() {
        let mut protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let original = protein.chains[0].residues[0].atoms[0].x;
        let first = generate(&protein, &colours, RenderOptions::default(), false);
        assert!(!first.is_empty());
        assert!(first.len() <= MAX_TRIANGLES);
        assert!(
            first
                .iter()
                .all(|t| t.surface && t.verts.iter().flatten().all(|v| v.is_finite()))
        );
        assert_eq!(protein.chains[0].residues[0].atoms[0].x, original);
        let shift = [30.0, -45.0, 80.0];
        for chain in &mut protein.chains {
            for residue in &mut chain.residues {
                for atom in &mut residue.atoms {
                    atom.x += shift[0];
                    atom.y += shift[1];
                    atom.z += shift[2];
                }
            }
        }
        let moved = generate(&protein, &colours, RenderOptions::default(), false);
        assert_eq!(first.len(), moved.len());
        for (a, b) in first.iter().zip(moved) {
            for (p, q) in a.verts.iter().zip(b.verts) {
                for i in 0..3 {
                    assert!((p[i] + shift[i] - q[i]).abs() < 1e-5);
                }
            }
        }
    }
    #[test]
    fn export_surface_is_finer_and_shared_vertices_have_matching_gradient_normals() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let coarse = generate(&protein, &colours, RenderOptions::default(), false);
        let fine = generate(
            &protein,
            &colours,
            RenderOptions {
                high_quality: true,
                ..Default::default()
            },
            false,
        );
        assert!(fine.len() > coarse.len());
        let mut seen = std::collections::HashMap::new();
        for tri in fine {
            for (point, (normal, _)) in tri.verts.into_iter().zip(tri.smooth.unwrap().vertices()) {
                assert!((normal.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-6);
                let key = point.map(|v| (v * 1e6).round() as i64);
                if let Some(old) = seen.insert(key, normal) {
                    assert!(old.iter().zip(normal).all(|(a, b)| (a - b).abs() < 1e-4));
                }
            }
        }
    }

    /// Component timing only: excludes terminal/SSH output and trajectory decoding.
    #[test]
    #[ignore = "release surface component benchmark; run explicitly"]
    fn benchmark_surface_components() {
        use crate::{
            app::VizMode,
            render::{camera::Camera, framebuffer::Framebuffer, hd},
        };
        use std::{hint::black_box, time::Instant};
        let protein = crate::parser::pdb::load_structure("examples/4HHB.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let mut camera = Camera::default();
        camera.zoom = 2.0;
        for mode in [VizMode::Cartoon, VizMode::Surface] {
            let options = RenderOptions {
                dither: true,
                ..Default::default()
            };
            let started = Instant::now();
            let mesh = scene_mesh(&protein, &colours, mode, options, false).unwrap();
            let build_ms = started.elapsed().as_secs_f64() * 1000.0;
            let mut fb = Framebuffer::new(400, 180);
            let started = Instant::now();
            for _ in 0..30 {
                camera.rot_y += 0.01;
                hd::render_hd_framebuffer_into(
                    &mut fb,
                    &protein,
                    &camera,
                    &colours,
                    mode,
                    400.0,
                    180.0,
                    &mesh,
                    false,
                    &[],
                    options,
                );
                black_box(&fb);
            }
            println!(
                "{mode:?}: {} triangles; build {build_ms:.2} ms; cached raster {:.2} ms/frame",
                mesh.len(),
                started.elapsed().as_secs_f64() * 1000.0 / 30.0
            );
        }
    }
}
