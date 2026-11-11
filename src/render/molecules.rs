//! Explicit sugar/lipid depictions over an unchanged, ordered atom selection.
use super::{
    color::{ColorScheme, color_to_rgb},
    hd::RenderOptions,
    ribbon::RibbonTriangle,
};
use crate::{
    layers::{self, Style},
    model::protein::{Atom, Protein},
};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
type V = [f64; 3];

#[derive(Clone, Copy, serde::Deserialize)]
enum Shape {
    Sphere,
    Cube,
    Cone,
    Diamond,
    Star,
}
#[derive(serde::Deserialize)]
struct Sugar {
    shape: Shape,
    colour: [u8; 3],
}
#[derive(serde::Deserialize)]
struct Catalogue {
    glycans: HashMap<String, Sugar>,
    lipids: HashSet<String>,
}
fn catalogue() -> &'static Catalogue {
    static DATA: OnceLock<Catalogue> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/molecule-names.json"))
            .expect("molecule catalogue")
    })
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: V, s: f64) -> V {
    a.map(|v| v * s)
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn pos(a: &Atom) -> V {
    [a.x, a.y, a.z]
}
fn element(a: &Atom, e: &str) -> bool {
    a.element.trim().eq_ignore_ascii_case(e)
}
fn heavy(a: &Atom) -> bool {
    !["H", "D", "T"].iter().any(|e| element(a, e))
}
fn delta(a: V, b: V, cell: Option<&crate::periodic::Cell>) -> V {
    let d = sub(b, a);
    cell.map_or(d, |c| c.displacement(d))
}
struct Group<'a> {
    name: &'a str,
    atoms: &'a [Atom],
    offset: usize,
    rgb: [u8; 3],
    explicit: Option<&'a [[usize; 2]]>,
    edges: Vec<[usize; 2]>,
}
fn groups<'a>(protein: &'a Protein, colours: &ColorScheme) -> Vec<Group<'a>> {
    let mut result = Vec::new();
    let mut offset = 0;
    for chain in &protein.chains {
        for r in &chain.residues {
            result.push(Group {
                name: &r.name,
                atoms: &r.atoms,
                offset,
                rgb: r
                    .atoms
                    .first()
                    .map_or([160; 3], |a| color_to_rgb(colours.atom_color(a, r, chain))),
                explicit: None,
                edges: Vec::new(),
            });
            offset += r.atoms.len();
        }
    }
    for l in &protein.ligands {
        result.push(Group {
            name: &l.name,
            atoms: &l.atoms,
            offset,
            rgb: l
                .atoms
                .first()
                .map_or([160; 3], |a| color_to_rgb(colours.ligand_atom_color(a, l))),
            explicit: l.bonds.as_deref(),
            edges: Vec::new(),
        });
        offset += l.atoms.len();
    }
    result
}
// Deterministic bounded cycle search: one oxygen and four/five carbon atoms.
fn ring(g: &Group<'_>, selected: &[bool]) -> Option<Vec<usize>> {
    fn visit(
        g: &Group<'_>,
        neighbours: &[Vec<usize>],
        start: usize,
        path: &mut Vec<usize>,
        steps: &mut usize,
    ) -> bool {
        *steps += 1;
        if *steps > 4096 {
            return false;
        }
        let current = *path.last().unwrap();
        if path.len() >= 5 && neighbours[current].contains(&start) {
            return true;
        }
        if path.len() == 6 {
            return false;
        }
        for &next in &neighbours[current] {
            if element(&g.atoms[next], "C") && !path.contains(&next) {
                path.push(next);
                if visit(g, neighbours, start, path, steps) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut neighbours = vec![Vec::new(); g.atoms.len()];
    for &[a, b] in &g.edges {
        if selected[g.offset + a] && selected[g.offset + b] {
            neighbours[a].push(b);
            neighbours[b].push(a);
        }
    }
    for n in &mut neighbours {
        n.sort_unstable();
        n.dedup();
    }
    for (i, a) in g.atoms.iter().enumerate() {
        if selected[g.offset + i] && element(a, "O") {
            let mut path = vec![i];
            let mut steps = 0;
            if visit(g, &neighbours, i, &mut path, &mut steps) {
                return Some(path);
            }
        }
    }
    None
}
fn triangle(out: &mut Vec<RibbonTriangle>, verts: [V; 3], rgb: [u8; 3]) {
    let n = cross(sub(verts[1], verts[0]), sub(verts[2], verts[0]));
    if norm(n) > 1e-10 {
        out.push(RibbonTriangle {
            verts,
            color: rgb,
            normal: scale(n, 1. / norm(n)),
            surface: false,
            material: None,
            smooth: None,
            colour_override: false,
        });
    }
}
fn sphere(
    out: &mut Vec<RibbonTriangle>,
    centre: V,
    radius: f64,
    rgb: [u8; 3],
    options: RenderOptions,
) {
    let start = out.len();
    layers::sphere(out, centre, radius, rgb, options.quality);
    for triangle in &mut out[start..] {
        triangle.verts.swap(0, 1);
        triangle.normal = scale(triangle.normal, -1.);
    }
}
fn room(out: &[RibbonTriangle], end: usize, count: usize) -> anyhow::Result<()> {
    anyhow::ensure!(
        count <= end.saturating_sub(out.len()),
        "Sugar/lipid representation exceeds the scene geometry budget; reduce the selection or hide a layer"
    );
    Ok(())
}
fn prism(out: &mut Vec<RibbonTriangle>, points: &[V], normal: V, thickness: f64, rgb: [u8; 3]) {
    let centre = scale(
        points.iter().copied().fold([0.; 3], add),
        1. / points.len() as f64,
    );
    let d = scale(normal, thickness);
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        triangle(out, [add(centre, d), add(a, d), add(b, d)], rgb);
        triangle(out, [sub(centre, d), sub(b, d), sub(a, d)], rgb);
        triangle(out, [add(a, d), sub(a, d), sub(b, d)], rgb);
        triangle(out, [add(a, d), sub(b, d), add(b, d)], rgb);
    }
}
fn symbol(
    out: &mut Vec<RibbonTriangle>,
    sugar: &Sugar,
    centre: V,
    points: &[V],
    options: RenderOptions,
    radius: f64,
    end: usize,
) -> anyhow::Result<()> {
    let x = scale(
        sub(points[1], points[0]),
        1. / norm(sub(points[1], points[0])).max(1e-12),
    );
    let z = cross(x, sub(points[2], points[0]));
    let z = scale(z, 1. / norm(z).max(1e-12));
    let y = cross(z, x);
    if norm(z) < 0.5 {
        return Ok(());
    }
    let transform = |v: V| {
        add(
            centre,
            add(
                scale(x, v[0] * radius),
                add(scale(y, v[1] * radius), scale(z, v[2] * radius)),
            ),
        )
    };
    match sugar.shape {
        Shape::Sphere => {
            room(out, end, options.quality.sphere_triangles())?;
            sphere(out, centre, radius, sugar.colour, options);
        }
        Shape::Cube => {
            room(out, end, 12)?;
            let p = [
                [-1., -1., -1.],
                [1., -1., -1.],
                [1., 1., -1.],
                [-1., 1., -1.],
                [-1., -1., 1.],
                [1., -1., 1.],
                [1., 1., 1.],
                [-1., 1., 1.],
            ]
            .map(transform);
            for [a, b, c, d] in [
                [0, 3, 2, 1],
                [4, 5, 6, 7],
                [0, 1, 5, 4],
                [1, 2, 6, 5],
                [2, 3, 7, 6],
                [3, 0, 4, 7],
            ] {
                triangle(out, [p[a], p[b], p[c]], sugar.colour);
                triangle(out, [p[a], p[c], p[d]], sugar.colour);
            }
        }
        Shape::Diamond => {
            room(out, end, 8)?;
            let p = [
                [1.4, 0., 0.],
                [-1.4, 0., 0.],
                [0., 1.4, 0.],
                [0., -1.4, 0.],
                [0., 0., 1.4],
                [0., 0., -1.4],
            ]
            .map(transform);
            for [a, b, c] in [
                [0, 2, 4],
                [2, 1, 4],
                [1, 3, 4],
                [3, 0, 4],
                [2, 0, 5],
                [1, 2, 5],
                [3, 1, 5],
                [0, 3, 5],
            ] {
                triangle(out, [p[a], p[b], p[c]], sugar.colour);
            }
        }
        Shape::Cone => {
            let n = 12 * options.quality.scale();
            room(out, end, n * 2)?;
            for i in 0..n {
                let p = |i: usize| {
                    let a = i as f64 * std::f64::consts::TAU / n as f64;
                    transform([a.cos(), -0.8, a.sin()])
                };
                triangle(
                    out,
                    [transform([0., 1.4, 0.]), p(i + 1), p(i)],
                    sugar.colour,
                );
                triangle(
                    out,
                    [transform([0., -0.8, 0.]), p(i), p(i + 1)],
                    sugar.colour,
                );
            }
        }
        Shape::Star => {
            room(out, end, 40)?;
            let points: Vec<_> = (0..10)
                .map(|i| {
                    let a = i as f64 * std::f64::consts::TAU / 10.;
                    let r = if i % 2 == 0 { 1.4 } else { 0.6 };
                    transform([-r * a.sin(), r * a.cos(), 0.])
                })
                .collect();
            prism(out, &points, z, radius * 0.25, sugar.colour);
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn link(
    out: &mut Vec<RibbonTriangle>,
    a: V,
    b: V,
    rgb: [u8; 3],
    radius: f64,
    options: RenderOptions,
    cell: Option<&crate::periodic::Cell>,
    end: usize,
) -> anyhow::Result<()> {
    room(out, end, 32 * options.quality.scale())?;
    let half = scale(delta(a, b, cell), 0.5);
    layers::cylinder(out, a, add(a, half), radius, rgb, options.quality);
    layers::cylinder(out, sub(b, half), b, radius, rgb, options.quality);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn append(
    out: &mut Vec<RibbonTriangle>,
    protein: &Protein,
    colours: &ColorScheme,
    selected: &[bool],
    bonds: &[[usize; 2]],
    style: Style,
    options: RenderOptions,
    radius_scale: f64,
    cell: Option<&crate::periodic::Cell>,
    budget: usize,
) -> anyhow::Result<()> {
    let start = out.len();
    let end = start.saturating_add(budget);
    let mut groups = groups(protein, colours);
    let mut lookup = vec![None; selected.len()];
    let mut fallback = vec![false; selected.len()];
    for (r, g) in groups.iter().enumerate() {
        let recognised = if style == Style::LipidCartoon {
            catalogue().lipids.contains(g.name)
        } else {
            catalogue().glycans.contains_key(g.name)
        };
        if recognised {
            for i in 0..g.atoms.len() {
                lookup[g.offset + i] = Some((r, i));
            }
        }
    }
    for &[a, b] in bonds {
        if let (Some(&Some((r, i))), Some(&Some((s, j)))) = (lookup.get(a), lookup.get(b))
            && r == s
        {
            groups[r].edges.push([i, j]);
        }
    }
    for g in &mut groups {
        if g.atoms.is_empty() || lookup[g.offset].is_none() {
            continue;
        }
        if bonds.is_empty() {
            if let Some(edges) = g.explicit {
                g.edges.extend_from_slice(edges);
            } else if g.atoms.len() <= 512 {
                for (i, a) in g.atoms.iter().enumerate().filter(|(_, a)| heavy(a)) {
                    for (j, b) in g
                        .atoms
                        .iter()
                        .enumerate()
                        .skip(i + 1)
                        .filter(|(_, a)| heavy(a))
                    {
                        let distance = norm(delta(pos(a), pos(b), cell));
                        let cutoff = 1.3
                            * (super::bond::covalent_radius(&a.element)
                                + super::bond::covalent_radius(&b.element));
                        if distance > 0.4 && distance <= cutoff {
                            g.edges.push([i, j]);
                        }
                    }
                }
            }
        }
    }
    let mut centres = vec![None; groups.len()];
    for (r, g) in groups.iter().enumerate() {
        if g.atoms.is_empty() || lookup[g.offset].is_none() {
            continue;
        }
        if style == Style::LipidCartoon {
            let heads: Vec<_> = g
                .atoms
                .iter()
                .enumerate()
                .filter(|(i, a)| {
                    selected[g.offset + i]
                        && (element(a, "P") || matches!(a.name.trim(), "PO4" | "ROH"))
                })
                .map(|(i, _)| i)
                .collect();
            let heads = if heads.is_empty() {
                g.atoms
                    .iter()
                    .enumerate()
                    .filter(|(i, a)| selected[g.offset + i] && (element(a, "O") || element(a, "N")))
                    .map(|(i, _)| i)
                    .collect()
            } else {
                heads
            };
            if heads.is_empty() || g.edges.is_empty() {
                for i in 0..g.atoms.len() {
                    fallback[g.offset + i] = selected[g.offset + i];
                }
                continue;
            }
            for &i in &heads {
                room(out, end, options.quality.sphere_triangles())?;
                sphere(out, pos(&g.atoms[i]), 1.15 * radius_scale, g.rgb, options);
            }
            for &[i, j] in &g.edges {
                if selected[g.offset + i]
                    && selected[g.offset + j]
                    && heavy(&g.atoms[i])
                    && heavy(&g.atoms[j])
                {
                    let carbon = element(&g.atoms[i], "C") && element(&g.atoms[j], "C");
                    link(
                        out,
                        pos(&g.atoms[i]),
                        pos(&g.atoms[j]),
                        g.rgb,
                        if carbon {
                            0.28 * radius_scale
                        } else {
                            0.12 * options.bond_scale
                        },
                        options,
                        cell,
                        end,
                    )?;
                }
            }
        } else if let Some(ring) = ring(g, selected) {
            let mut points = vec![pos(&g.atoms[ring[0]])];
            for &i in &ring[1..] {
                points.push(add(
                    *points.last().unwrap(),
                    delta(
                        pos(&g.atoms[ring[points.len() - 1]]),
                        pos(&g.atoms[i]),
                        cell,
                    ),
                ));
            }
            let centre = scale(
                points.iter().copied().fold([0.; 3], add),
                1. / points.len() as f64,
            );
            let n = cross(sub(points[1], points[0]), sub(points[2], points[0]));
            if norm(n) < 1e-8 {
                for i in 0..g.atoms.len() {
                    fallback[g.offset + i] = selected[g.offset + i];
                }
                continue;
            }
            if style == Style::GlycanSymbols {
                symbol(
                    out,
                    &catalogue().glycans[g.name],
                    centre,
                    &points,
                    options,
                    1.3 * radius_scale,
                    end,
                )?;
                centres[r] = Some(centre);
            } else {
                room(out, end, 4 * points.len())?;
                prism(
                    out,
                    &points,
                    scale(n, 1. / norm(n).max(1e-12)),
                    0.08 * radius_scale,
                    g.rgb,
                );
                for i in 0..g.atoms.len() {
                    fallback[g.offset + i] = selected[g.offset + i];
                }
            }
        } else {
            // Incomplete/linear residues retain their selected atoms; never fake a ring.
            for i in 0..g.atoms.len() {
                fallback[g.offset + i] = selected[g.offset + i];
            }
        }
    }
    if style == Style::GlycanSymbols {
        let mut linked = std::collections::HashSet::new();
        for &[a, b] in bonds {
            if selected.get(a) != Some(&true) || selected.get(b) != Some(&true) {
                continue;
            }
            if let (Some((r, _)), Some((s, _))) = (lookup[a], lookup[b])
                && r != s
                && let (Some(p), Some(q)) = (centres[r], centres[s])
                && linked.insert((r.min(s), r.max(s)))
            {
                link(
                    out,
                    p,
                    q,
                    [190; 3],
                    0.12 * options.bond_scale,
                    options,
                    cell,
                    end,
                )?;
            }
        }
    }
    if fallback.iter().any(|&v| v) {
        let mut fallback_bonds = bonds.to_vec();
        if bonds.is_empty() {
            for g in &groups {
                fallback_bonds.extend(g.edges.iter().map(|&[a, b]| [g.offset + a, g.offset + b]));
            }
        }
        layers::atoms_and_bonds(
            out,
            protein,
            colours,
            &fallback,
            &fallback_bonds,
            if fallback_bonds.is_empty() {
                Style::Spheres
            } else {
                Style::Sticks
            },
            options,
            radius_scale,
            cell,
            end.saturating_sub(out.len()),
        )?;
    }
    anyhow::ensure!(
        out.len() - start <= budget,
        "Molecule geometry budget exceeded"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::protein::{Ligand, LigandType};
    fn atom(name: &str, element: &str, p: V) -> Atom {
        Atom {
            name: name.into(),
            element: element.into(),
            x: p[0],
            y: p[1],
            z: p[2],
            b_factor: 0.,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        }
    }
    fn sugar(name: &str, offset: V) -> Ligand {
        Ligand {
            name: name.into(),
            chain_id: "G".into(),
            seq_num: 1,
            ligand_type: LigandType::Ligand,
            atoms: (0..6)
                .map(|i| {
                    let a = i as f64 * std::f64::consts::TAU / 6.;
                    atom(
                        &format!("{}{}", if i == 0 { "O" } else { "C" }, i),
                        if i == 0 { "O" } else { "C" },
                        add(
                            offset,
                            [1.45 * a.cos(), 1.45 * a.sin(), 0.1 * (i % 2) as f64],
                        ),
                    )
                })
                .collect(),
            bonds: Some((0..6).map(|i| [i, (i + 1) % 6]).collect()),
        }
    }
    fn protein(ligands: Vec<Ligand>) -> Protein {
        Protein {
            name: "fixture".into(),
            chains: vec![],
            ligands,
        }
    }
    fn mesh(
        p: &Protein,
        selection: &[bool],
        bonds: &[[usize; 2]],
        style: Style,
        budget: usize,
    ) -> anyhow::Result<Vec<RibbonTriangle>> {
        let colours = ColorScheme::new(super::super::color::ColorSchemeType::Chain, 0);
        let mut out = Vec::new();
        append(
            &mut out,
            p,
            &colours,
            selection,
            bonds,
            style,
            RenderOptions::default(),
            1.,
            None,
            budget,
        )?;
        Ok(out)
    }
    #[test]
    fn recognised_snfg_shapes_preserve_atoms_and_saved_style_names() {
        for (name, expected) in [
            ("NAG", 12),
            ("BMA", 80),
            ("FUC", 24),
            ("SIA", 8),
            ("XYL", 40),
        ] {
            let p = protein(vec![sugar(name, [0.; 3])]);
            let before = format!("{p:?}");
            let mesh = mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 1000).unwrap();
            assert_eq!(mesh.len(), expected);
            assert_eq!(format!("{p:?}"), before);
            assert!(
                mesh.iter()
                    .all(|t| t.color == catalogue().glycans[name].colour
                        && t.verts.iter().flatten().all(|v| v.is_finite()))
            );
        }
        for s in [Style::GlycanSymbols, Style::SugarRings, Style::LipidCartoon] {
            assert_eq!(
                s,
                serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()
            );
        }
        assert!(
            !catalogue()
                .lipids
                .iter()
                .any(|n| matches!(n.as_str(), "CL" | "CHL"))
        );
    }
    #[test]
    fn symbol_surfaces_point_outwards_for_consistent_lighting() {
        for name in ["NAG", "BMA", "FUC", "SIA", "XYL"] {
            let p = protein(vec![sugar(name, [0.; 3])]);
            let centre = scale(
                p.ligands[0].atoms.iter().map(pos).fold([0.; 3], add),
                1. / 6.,
            );
            for t in mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 1000).unwrap() {
                let point = scale(t.verts.into_iter().fold([0.; 3], add), 1. / 3.);
                let d = sub(point, centre);
                assert!(
                    (0..3).map(|i| d[i] * t.normal[i]).sum::<f64>() > 0.,
                    "{name}"
                );
            }
        }
    }
    #[test]
    fn missing_ring_bonds_and_partial_selections_do_not_invent_symbols() {
        let mut p = protein(vec![sugar("NAG", [0.; 3])]);
        p.ligands[0].bonds.as_mut().unwrap().pop();
        assert!(
            mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 2000)
                .unwrap()
                .len()
                > 12
        );
        p.ligands[0].bonds = Some(vec![]);
        assert!(
            mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 2000)
                .unwrap()
                .len()
                > 12
        );
        let p = protein(vec![sugar("NAG", [0.; 3])]);
        assert!(
            mesh(
                &p,
                &[true, true, false, true, true, true],
                &[],
                Style::GlycanSymbols,
                2000
            )
            .unwrap()
            .len()
                > 12
        );
        assert!(mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 11).is_err());
        let mut p = p;
        for a in &mut p.ligands[0].atoms {
            a.y = 0.;
            a.z = 0.;
        }
        assert!(
            !mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 2000)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn only_explicit_inter_residue_bonds_connect_symbols() {
        let p = protein(vec![sugar("NAG", [0.; 3]), sugar("NAG", [3., 0., 0.])]);
        assert_eq!(
            mesh(&p, &[true; 12], &[], Style::GlycanSymbols, 2000)
                .unwrap()
                .len(),
            24
        );
        let mut bonds: Vec<_> = (0..2)
            .flat_map(|r| (0..6).map(move |i| [r * 6 + i, r * 6 + (i + 1) % 6]))
            .collect();
        bonds.extend([[1, 6], [6, 1]]);
        assert_eq!(
            mesh(&p, &[true; 12], &bonds, Style::GlycanSymbols, 2000)
                .unwrap()
                .len(),
            56
        );
        let mut selection = [true; 12];
        selection[6..].fill(false);
        assert_eq!(
            mesh(&p, &selection, &bonds, Style::GlycanSymbols, 2000)
                .unwrap()
                .len(),
            12
        );
    }
    #[test]
    fn filled_rings_add_faces_and_lipids_keep_actual_branches() {
        let mut p = protein(vec![sugar("NAG", [0.; 3])]);
        let rings = mesh(&p, &[true; 6], &[], Style::SugarRings, 2000).unwrap();
        let atoms = mesh(&p, &[true; 6], &[], Style::GlycanSymbols, 2000).unwrap();
        assert!(rings.len() > atoms.len());
        p.ligands[0].name = "POPC".into();
        p.ligands[0].atoms[0].element = "P".into();
        let lipid = mesh(&p, &[true; 6], &[], Style::LipidCartoon, 2000).unwrap();
        assert_eq!(lipid.len(), 80 + 6 * 32);
        p.ligands[0].name = "UNKNOWN".into();
        assert!(
            mesh(&p, &[true; 6], &[], Style::LipidCartoon, 2000)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn wrapped_ring_geometry_uses_the_existing_minimum_image() {
        let mut p = protein(vec![sugar("NAG", [9.5, 5., 5.])]);
        for a in &mut p.ligands[0].atoms {
            a.x = a.x.rem_euclid(10.);
        }
        let cell = crate::periodic::Cell::from_corners(
            &crate::periodic::from_dimensions([10., 10., 10., 90., 90., 90.]).unwrap(),
        )
        .unwrap();
        let colours = ColorScheme::new(super::super::color::ColorSchemeType::Chain, 0);
        let mut out = Vec::new();
        append(
            &mut out,
            &p,
            &colours,
            &[true; 6],
            &[],
            Style::GlycanSymbols,
            RenderOptions::default(),
            1.,
            Some(&cell),
            1000,
        )
        .unwrap();
        let xs: Vec<_> = out.iter().flat_map(|t| t.verts.map(|v| v[0])).collect();
        assert!(
            xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - xs.iter().copied().fold(f64::INFINITY, f64::min)
                < 4.
        );
    }
}
