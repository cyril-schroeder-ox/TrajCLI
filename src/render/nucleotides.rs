//! Geometry-based DNA/RNA depictions; all coordinates remain in the source frame.
use crate::{
    model::protein::{Atom, Chain, MoleculeType, Protein, Residue, is_purine},
    render::{
        color::{ColorScheme, color_to_rgb},
        hd::RenderOptions,
        quality::Quality,
        ribbon::RibbonTriangle,
    },
};
type V = [f64; 3];
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    clap::ValueEnum,
)]
pub enum Style {
    Plain,
    Filled,
    Slab,
    #[default]
    TubeSlab,
    TubeEllipsoid,
    TubeMuffler,
    Ladder,
    Stubs,
}
impl Style {
    pub const ALL: [Self; 8] = [
        Self::Plain,
        Self::Filled,
        Self::Slab,
        Self::TubeSlab,
        Self::TubeEllipsoid,
        Self::TubeMuffler,
        Self::Ladder,
        Self::Stubs,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "Plain",
            Self::Filled => "Filled",
            Self::Slab => "Slab",
            Self::TubeSlab => "Tube/Slab",
            Self::TubeEllipsoid => "Tube/Ellipsoid",
            Self::TubeMuffler => "Tube/Muffler",
            Self::Ladder => "Ladder",
            Self::Stubs => "Stubs",
        }
    }
    pub fn atomic(self) -> bool {
        matches!(self, Self::Plain | Self::Filled | Self::Slab)
    }
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: V, s: f64) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V) -> V {
    scale(a, 1. / length(a).max(1e-12))
}
fn pos(a: &Atom) -> V {
    [a.x, a.y, a.z]
}
fn atom<'a>(r: &'a Residue, name: &str) -> Option<&'a Atom> {
    r.atoms
        .iter()
        .find(|a| a.name.trim().replace('*', "'") == name)
}
fn sugar(a: &Atom) -> bool {
    let n = a.name.trim();
    n.contains(['\'', '*']) || matches!(n, "P" | "OP1" | "OP2" | "OP3" | "O1P" | "O2P" | "O3P")
}
fn visible(a: &Atom, hydrogens: bool) -> bool {
    hydrogens
        || !matches!(
            a.element.trim().to_ascii_uppercase().as_str(),
            "H" | "D" | "T"
        )
}
fn ring(r: &Residue, names: &[&str]) -> Vec<V> {
    names.iter().filter_map(|n| atom(r, n).map(pos)).collect()
}
const SIX: &[&str] = &["N1", "C2", "N3", "C4", "C5", "C6"];
const FIVE: &[&str] = &["C4", "C5", "N7", "C8", "N9"];
const SUGAR: &[&str] = &["C1'", "C2'", "C3'", "C4'", "O4'"];
fn tri(out: &mut Vec<RibbonTriangle>, v: [V; 3], rgb: [u8; 3]) {
    let n = cross(sub(v[1], v[0]), sub(v[2], v[0]));
    if length(n) > 1e-10 {
        out.push(RibbonTriangle {
            verts: v,
            color: rgb,
            normal: unit(n),
            surface: false,
            material: None,
            smooth: None,
            colour_override: false,
        });
    }
}
fn quad(out: &mut Vec<RibbonTriangle>, v: [V; 4], rgb: [u8; 3]) {
    tri(out, [v[0], v[1], v[2]], rgb);
    tri(out, [v[0], v[2], v[3]], rgb);
}
fn filled(out: &mut Vec<RibbonTriangle>, points: &[V], rgb: [u8; 3]) {
    if points.len() < 3 {
        return;
    }
    let centre = scale(
        points.iter().copied().fold([0.; 3], add),
        1. / points.len() as f64,
    );
    let n = unit(cross(sub(points[1], points[0]), sub(points[2], points[0])));
    let offset = scale(n, 0.07);
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        tri(
            out,
            [add(centre, offset), add(a, offset), add(b, offset)],
            rgb,
        );
        tri(
            out,
            [sub(centre, offset), sub(b, offset), sub(a, offset)],
            rgb,
        );
        quad(
            out,
            [
                add(a, offset),
                sub(a, offset),
                sub(b, offset),
                add(b, offset),
            ],
            rgb,
        );
    }
}
struct Base<'a> {
    residue: &'a Residue,
    centre: V,
    axes: [V; 3],
    half: [f64; 3],
    attachment: V,
    anchor: V,
    end: V,
    rgb: [u8; 3],
}
fn base<'a>(r: &'a Residue, c: &Chain, colours: &ColorScheme) -> Option<Base<'a>> {
    let six = ring(r, SIX);
    if six.len() != 6 {
        return None;
    }
    let mut points = six.clone();
    if is_purine(&r.name) {
        points.extend(ring(r, &["N7", "C8", "N9"]));
    }
    let n = unit(cross(sub(six[1], six[0]), sub(six[2], six[0])));
    if length(n) < 0.9 {
        return None;
    }
    let centre = scale(
        points.iter().copied().fold([0.; 3], add),
        1. / points.len() as f64,
    );
    let attachment = pos(atom(r, if is_purine(&r.name) { "N9" } else { "N1" })?);
    let mut u = sub(centre, attachment);
    u = unit(sub(u, scale(n, dot(u, n))));
    if length(u) < 0.9 {
        return None;
    }
    let v = unit(cross(n, u));
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for p in points {
        let d = sub(p, centre);
        for (i, axis) in [u, v].iter().enumerate() {
            let x = dot(d, *axis);
            low[i] = low[i].min(x);
            high[i] = high[i].max(x);
        }
    }
    let centre = add(
        centre,
        add(
            scale(u, (low[0] + high[0]) / 2.),
            scale(v, (low[1] + high[1]) / 2.),
        ),
    );
    let c3 = atom(r, "C3'").or_else(|| atom(r, "C4'"))?;
    let c4 = atom(r, "C4'").unwrap_or(c3);
    let anchor = scale(add(pos(c3), pos(c4)), 0.5);
    let end = atom(r, if is_purine(&r.name) { "N1" } else { "N3" }).map_or(centre, pos);
    Some(Base {
        residue: r,
        centre,
        axes: [u, v, n],
        half: [
            (high[0] - low[0]) / 2. + 0.3,
            (high[1] - low[1]) / 2. + 0.3,
            0.25,
        ],
        attachment,
        anchor,
        end,
        rgb: color_to_rgb(colours.residue_color(r, c)),
    })
}
fn shape(out: &mut Vec<RibbonTriangle>, b: &Base<'_>, style: Style, quality: Quality) {
    let transform = |p: V| (0..3).fold(b.centre, |a, i| add(a, scale(b.axes[i], p[i] * b.half[i])));
    if matches!(style, Style::Slab | Style::TubeSlab) {
        let p: Vec<V> = (0..8)
            .map(|i| {
                transform(std::array::from_fn(|j| {
                    if i & (1 << j) == 0 { -1. } else { 1. }
                }))
            })
            .collect();
        for [a, c, d, e] in [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ] {
            quad(out, [p[a], p[c], p[d], p[e]], b.rgb);
        }
    } else if style == Style::TubeMuffler {
        let steps = 12 * quality.scale();
        for i in 0..steps {
            let a = i as f64 * std::f64::consts::TAU / steps as f64;
            let z = (i + 1) as f64 * std::f64::consts::TAU / steps as f64;
            let [p, q, r, s] = [
                [-1., a.cos(), a.sin()],
                [1., a.cos(), a.sin()],
                [1., z.cos(), z.sin()],
                [-1., z.cos(), z.sin()],
            ]
            .map(transform);
            quad(out, [p, q, r, s], b.rgb);
            tri(out, [transform([-1., 0., 0.]), s, p], b.rgb);
            tri(out, [transform([1., 0., 0.]), q, r], b.rgb);
        }
    } else {
        let first = out.len();
        let mut shading = Vec::new();
        let lat = 8 * quality.scale();
        let lon = 12 * quality.scale();
        let point = |i: usize, j: usize| {
            let a = i as f64 * std::f64::consts::PI / lat as f64;
            let z = j as f64 * std::f64::consts::TAU / lon as f64;
            [a.sin() * z.cos(), a.sin() * z.sin(), a.cos()]
        };
        for i in 0..lat {
            for j in 0..lon {
                let p = [
                    point(i, j),
                    point(i + 1, j),
                    point(i + 1, j + 1),
                    point(i, j + 1),
                ];
                if i > 0 {
                    smooth_triangle(out, b, [p[0], p[1], p[3]], transform, &mut shading);
                }
                if i + 1 < lat {
                    smooth_triangle(out, b, [p[1], p[2], p[3]], transform, &mut shading);
                }
            }
        }
        let values = std::sync::Arc::new(shading);
        for (i, t) in out[first..].iter_mut().enumerate() {
            t.smooth = Some(crate::render::ribbon::SmoothTriangle {
                values: values.clone(),
                offset: i * 3,
            });
        }
    }
}
fn smooth_triangle(
    out: &mut Vec<RibbonTriangle>,
    b: &Base<'_>,
    p: [V; 3],
    transform: impl Fn(V) -> V,
    shading: &mut Vec<crate::render::ribbon::VertexShading>,
) {
    let start = out.len();
    tri(out, p.map(&transform), b.rgb);
    if out.len() != start {
        shading.extend(p.map(|p| {
            (
                unit((0..3).fold([0.; 3], |a, i| add(a, scale(b.axes[i], p[i] / b.half[i])))),
                b.rgb,
            )
        }));
    }
}
fn atomic_geometry(chain: &Chain, style: Style, hydrogens: bool) -> (Protein, Vec<[usize; 2]>) {
    let mut chain = chain.clone();
    if style == Style::Slab {
        for r in &mut chain.residues {
            r.atoms.retain(sugar);
        }
    }
    let mut bonds = Vec::new();
    let mut index = 0;
    let mut previous = None;
    for r in &chain.residues {
        for (i, a) in r.atoms.iter().enumerate() {
            if !visible(a, hydrogens) {
                continue;
            }
            for (j, b) in r.atoms.iter().enumerate().skip(i + 1) {
                if visible(b, hydrogens)
                    && length(sub(pos(a), pos(b))) > 0.4
                    && crate::render::bond::atoms_bonded(
                        &a.element, a.x, a.y, a.z, &b.element, b.x, b.y, b.z,
                    )
                {
                    bonds.push([index + i, index + j]);
                }
            }
        }
        if let Some((i, p)) = previous
            && let Some((j, a)) = r
                .atoms
                .iter()
                .enumerate()
                .find(|(_, a)| a.name.trim() == "P")
            && length(sub(pos(a), p)) < 2.3
        {
            bonds.push([i, index + j]);
        }
        previous = r
            .atoms
            .iter()
            .enumerate()
            .find(|(_, a)| matches!(a.name.trim(), "O3'" | "O3*"))
            .map(|(i, a)| (index + i, pos(a)));
        index += r.atoms.len();
    }
    (
        Protein {
            name: chain.id.clone(),
            chains: vec![chain],
            ligands: vec![],
        },
        bonds,
    )
}
/// Additional geometry cost beyond the backbone tube; bound before allocating meshes.
pub fn estimate(chain: &Chain, style: Style, quality: Quality, hydrogens: bool) -> usize {
    let residues = chain.residues.len();
    let s = quality.scale();
    let atomic = if style.atomic() {
        let (p, b) = atomic_geometry(chain, style, hydrogens);
        let count = p.chains[0]
            .residues
            .iter()
            .flat_map(|r| &r.atoms)
            .filter(|a| visible(a, hydrogens))
            .count();
        count.saturating_mul(quality.sphere_triangles()) + b.len().saturating_mul(32 * s)
    } else {
        0
    };
    let shapes = match style {
        Style::Plain => 0,
        Style::Filled => 100,
        Style::Slab => 64,
        Style::TubeSlab => 12 + 16 * s,
        Style::TubeMuffler => 64 * s,
        Style::TubeEllipsoid => 192 * s * s + 16 * s,
        Style::Ladder | Style::Stubs => 64 * s,
    };
    atomic.saturating_add(residues.saturating_mul(shapes))
}
pub fn append(
    chain: &Chain,
    colours: &ColorScheme,
    style: Style,
    quality: Quality,
    hydrogens: bool,
    radius_scale: f64,
    out: &mut Vec<RibbonTriangle>,
) {
    if style.atomic() {
        let (p, bonds) = atomic_geometry(chain, style, hydrogens);
        let _ = crate::layers::atoms_and_bonds(
            out,
            &p,
            colours,
            &vec![true; p.atom_count()],
            &bonds,
            crate::layers::Style::Sticks,
            RenderOptions {
                quality,
                hydrogens,
                ..Default::default()
            },
            radius_scale,
            None,
            usize::MAX,
        );
    }
    let bases: Vec<_> = chain
        .residues
        .iter()
        .filter_map(|r| base(r, chain, colours))
        .collect();
    if matches!(style, Style::Filled | Style::Slab) {
        for b in &bases {
            filled(out, &ring(b.residue, SUGAR), b.rgb);
            if style == Style::Filled {
                filled(out, &ring(b.residue, SIX), b.rgb);
                if is_purine(&b.residue.name) {
                    filled(out, &ring(b.residue, FIVE), b.rgb);
                }
            }
        }
    }
    if matches!(
        style,
        Style::Slab | Style::TubeSlab | Style::TubeEllipsoid | Style::TubeMuffler
    ) {
        for b in &bases {
            shape(out, b, style, quality);
            if style != Style::Slab {
                crate::layers::cylinder(
                    out,
                    b.anchor,
                    b.attachment,
                    0.2 * radius_scale,
                    b.rgb,
                    quality,
                );
            }
        }
    }
    if matches!(style, Style::Ladder | Style::Stubs) {
        // Pairing is completed scene-wide after individual chains, not by strand order.
        for b in &bases {
            crate::layers::cylinder(out, b.anchor, b.end, 0.45 * radius_scale, b.rgb, quality);
        }
    }
}
/// Join Watson-Crick pairs using heavy-atom geometry, without treating proximity as measured H-bonds.
pub fn append_pairs(
    protein: &Protein,
    colours: &ColorScheme,
    quality: Quality,
    radius_scale: f64,
    out: &mut Vec<RibbonTriangle>,
) {
    use std::collections::HashMap;
    let bases: Vec<_> = protein
        .chains
        .iter()
        .filter(|c| matches!(c.molecule_type, MoleculeType::DNA | MoleculeType::RNA))
        .flat_map(|c| c.residues.iter().filter_map(move |r| base(r, c, colours)))
        .collect();
    let mut cells: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let key = |p: V| p.map(|v| (v / 6.).floor() as i32);
    for (i, b) in bases.iter().enumerate() {
        cells.entry(key(b.centre)).or_default().push(i);
    }
    let mut candidates = Vec::new();
    for (i, a) in bases.iter().enumerate() {
        let c = key(a.centre);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if let Some(items) = cells.get(&[c[0] + x, c[1] + y, c[2] + z]) {
                        for &j in items {
                            if j <= i {
                                continue;
                            }
                            let b = &bases[j];
                            if dot(a.axes[2], b.axes[2]).abs() < 0.8
                                || dot(sub(a.centre, b.centre), a.axes[2]).abs() > 1.5
                            {
                                continue;
                            }
                            let names =
                                match (canonical(&a.residue.name), canonical(&b.residue.name)) {
                                    ('A', 'T') => vec![("N6", "O4"), ("N1", "N3")],
                                    ('T', 'A') => vec![("O4", "N6"), ("N3", "N1")],
                                    ('G', 'C') => vec![("O6", "N4"), ("N1", "N3"), ("N2", "O2")],
                                    ('C', 'G') => vec![("N4", "O6"), ("N3", "N1"), ("O2", "N2")],
                                    _ => continue,
                                };
                            let distances: Vec<_> = names
                                .iter()
                                .filter_map(|(n, m)| {
                                    Some(length(sub(
                                        pos(atom(a.residue, n)?),
                                        pos(atom(b.residue, m)?),
                                    )))
                                })
                                .filter(|&d| (2.2..=3.6).contains(&d))
                                .collect();
                            if distances.len() >= 2 {
                                candidates.push((
                                    distances.iter().sum::<f64>() / distances.len() as f64,
                                    i,
                                    j,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut paired = vec![false; bases.len()];
    for (_, i, j) in candidates {
        if paired[i] || paired[j] {
            continue;
        }
        paired[i] = true;
        paired[j] = true;
        let a = &bases[i];
        let b = &bases[j];
        let middle = scale(add(a.end, b.end), 0.5);
        crate::layers::cylinder(out, a.end, middle, 0.45 * radius_scale, a.rgb, quality);
        crate::layers::cylinder(out, middle, b.end, 0.45 * radius_scale, b.rgb, quality);
    }
}
fn canonical(name: &str) -> char {
    match name {
        "A" | "DA" | "AMP" => 'A',
        "T" | "DT" | "U" | "UMP" => 'T',
        "G" | "DG" | "GMP" => 'G',
        "C" | "DC" | "CMP" => 'C',
        _ => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{
        color::ColorSchemeType,
        ribbon::{self, RibbonLod},
    };
    #[test]
    fn dna_and_rna_styles_are_finite_bounded_and_keep_the_source_atoms() {
        for file in ["examples/1BNA.pdb", "examples/1RNA.pdb"] {
            let p = crate::parser::pdb::load_structure(file).unwrap();
            let original: Vec<_> = p
                .chains
                .iter()
                .flat_map(|c| &c.residues)
                .flat_map(|r| &r.atoms)
                .map(pos)
                .collect();
            let c = ColorScheme::new(ColorSchemeType::Nucleotide, p.residue_count());
            let mut counts = Vec::new();
            for style in Style::ALL {
                let lod = RibbonLod::for_residue_count(p.residue_count())
                    .with_nucleotides(style, false)
                    .bounded(&p, Quality::Low.triangle_budget())
                    .unwrap();
                let mut mesh = Vec::new();
                ribbon::generate_ribbon_mesh_with_lod(&p, &c, lod, &mut mesh);
                assert!(!mesh.is_empty(), "{file} {style:?}");
                assert!(mesh.len() <= Quality::Low.triangle_budget());
                assert!(
                    mesh.iter()
                        .all(|t| t.verts.iter().flatten().all(|v| v.is_finite())
                            && t.normal.iter().all(|v| v.is_finite()))
                );
                counts.push(mesh.len());
            }
            assert!(counts[1] > counts[0]);
            assert!(counts[4] > counts[3]);
            assert!(
                counts[6] > counts[7],
                "Watson-Crick pairing was not found in {file}: {counts:?}"
            );
            let after: Vec<_> = p
                .chains
                .iter()
                .flat_map(|c| &c.residues)
                .flat_map(|r| &r.atoms)
                .map(pos)
                .collect();
            assert_eq!(original, after);
        }
    }
    #[test]
    fn slab_frames_rotate_with_the_base_plane_and_smooth_data_are_shared() {
        let p = crate::parser::pdb::load_structure("examples/1BNA.pdb").unwrap();
        let chain = &p.chains[0];
        let c = ColorScheme::new(ColorSchemeType::Nucleotide, p.residue_count());
        let r = &chain.residues[0];
        let a = base(r, chain, &c).unwrap();
        let mut rotated = r.clone();
        for x in &mut rotated.atoms {
            let [a, b, c] = pos(x);
            x.x = c;
            x.y = a;
            x.z = b;
        }
        let b = base(&rotated, chain, &c).unwrap();
        let mut ma = Vec::new();
        let mut mb = Vec::new();
        shape(&mut ma, &a, Style::TubeSlab, Quality::Low);
        shape(&mut mb, &b, Style::TubeSlab, Quality::Low);
        for (ta, tb) in ma.iter().zip(&mb) {
            for (pa, pb) in ta.verts.iter().zip(tb.verts) {
                assert!(length(sub([pa[2], pa[0], pa[1]], pb)) < 1e-9);
            }
        }
        ma.clear();
        shape(&mut ma, &a, Style::TubeEllipsoid, Quality::High);
        let first = ma[0].smooth.as_ref().unwrap();
        let last = ma.last().unwrap().smooth.as_ref().unwrap();
        assert!(std::sync::Arc::ptr_eq(&first.values, &last.values));
        assert_eq!(first.values.len(), ma.len() * 3);
        assert!(
            ma.iter()
                .flat_map(|t| t.smooth.as_ref().unwrap().vertices())
                .all(|(n, _)| (length(n) - 1.).abs() < 1e-9)
        );
    }
}
