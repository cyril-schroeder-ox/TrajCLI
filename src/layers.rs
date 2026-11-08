//! Representation layers are visual masks over loaded atoms, never new coordinates.
//! Geometry is cached in App; every layer shares the base camera and depth buffer.
use crate::{
    materials::Material,
    model::protein::*,
    render::{
        color::{ColorScheme, color_to_rgb},
        hd::RenderOptions,
        ribbon::RibbonTriangle,
    },
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    Cartoon,
    Surface,
    Backbone,
    Sticks,
    Sidechains,
    Spheres,
}
impl Style {
    pub const ALL: [Self; 6] = [
        Self::Cartoon,
        Self::Surface,
        Self::Backbone,
        Self::Sticks,
        Self::Sidechains,
        Self::Spheres,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cartoon => "Cartoon",
            Self::Surface => "Surface",
            Self::Backbone => "Backbone",
            Self::Sticks => "Ball and stick",
            Self::Sidechains => "Sidechains + CA",
            Self::Spheres => "Spheres",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub expression: String,
    pub style: Style,
    pub material: Material,
    pub colour: Option<[u8; 3]>,
    pub element_colours: bool,
    pub visible: bool,
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Spec {
    pub id: u64,
    pub expression: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Mask {
    pub id: u64,
    pub indices: Vec<usize>,
}
#[derive(Clone)]
pub struct State {
    pub base_visible: bool,
    pub items: Vec<Layer>,
    pub masks: Vec<Mask>,
    pub bonds: Vec<[usize; 2]>,
    pub revision: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            base_visible: true,
            items: Vec::new(),
            masks: Vec::new(),
            bonds: Vec::new(),
            revision: 0,
        }
    }
}
impl State {
    pub fn specs(&self) -> Vec<Spec> {
        self.items
            .iter()
            .map(|l| Spec {
                id: l.id,
                expression: l.expression.clone(),
            })
            .collect()
    }
    pub fn next_id(&self) -> u64 {
        self.items.iter().map(|l| l.id).max().unwrap_or(0) + 1
    }
    /// Remap wire-order selections and bonds into Protein's polymer/ligand order.
    pub fn update(
        &mut self,
        masks: &[Mask],
        bonds: &[[usize; 2]],
        mapping: &[usize],
    ) -> anyhow::Result<()> {
        let mut inverse = vec![usize::MAX; mapping.len()];
        for (i, &wire) in mapping.iter().enumerate() {
            anyhow::ensure!(wire < inverse.len(), "Invalid layer mapping");
            inverse[wire] = i;
        }
        let mut next = masks.to_vec();
        for mask in &mut next {
            for index in &mut mask.indices {
                anyhow::ensure!(*index < inverse.len(), "Layer atom outside topology");
                *index = inverse[*index];
            }
        }
        let mut next_bonds = Vec::with_capacity(bonds.len());
        for &[a, b] in bonds {
            anyhow::ensure!(
                a < inverse.len() && b < inverse.len(),
                "Bond outside topology"
            );
            next_bonds.push([inverse[a], inverse[b]]);
        }
        self.masks = next;
        self.bonds = next_bonds;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    pub fn mesh(
        &self,
        protein: &Protein,
        colours: &ColorScheme,
        options: RenderOptions,
        cell: Option<&crate::periodic::Cell>,
    ) -> Vec<RibbonTriangle> {
        let mut out = Vec::new();
        for layer in self
            .items
            .iter()
            .filter(|l| l.visible && l.material.opacity > 0.0)
        {
            let mut selected = vec![false; protein.atom_count()];
            if let Some(mask) = self.masks.iter().find(|m| m.id == layer.id) {
                for &i in &mask.indices {
                    if let Some(v) = selected.get_mut(i) {
                        *v = true;
                    }
                }
            }
            if !selected.iter().any(|&v| v) {
                continue;
            }
            let start = out.len();
            let element_scheme = ColorScheme::new(
                crate::render::color::ColorSchemeType::Element,
                protein.residue_count(),
            );
            let colours = if layer.element_colours {
                &element_scheme
            } else {
                colours
            };
            match layer.style {
                Style::Cartoon | Style::Surface => {
                    let subset = subset(protein, &selected, layer.style == Style::Cartoon);
                    if layer.style == Style::Surface {
                        out.extend(crate::render::surface::generate(
                            &subset, colours, options, true,
                        ));
                    } else {
                        crate::render::ribbon::generate_ribbon_mesh_with_lod(
                            &subset,
                            colours,
                            crate::render::ribbon::RibbonLod::for_residue_count(
                                subset.residue_count(),
                            )
                            .with_widths(options.helix_width, options.sheet_width),
                            &mut out,
                        );
                    }
                }
                _ => atoms_and_bonds(
                    &mut out,
                    protein,
                    colours,
                    &selected,
                    &self.bonds,
                    layer.style,
                    options,
                    cell,
                ),
            }
            let material = std::sync::Arc::new(layer.material);
            for triangle in &mut out[start..] {
                triangle.material = Some(material.clone());
                if let Some(rgb) = layer.colour {
                    triangle.color = rgb;
                    triangle.colour_override = true;
                }
            }
        }
        out
    }
}
/// Never join cartoon paths across an unselected residue. Surface uses exact atoms.
fn subset(protein: &Protein, selected: &[bool], residues: bool) -> Protein {
    let mut result = Protein {
        name: protein.name.clone(),
        chains: Vec::new(),
        ligands: Vec::new(),
    };
    let mut index = 0;
    for chain in &protein.chains {
        let mut current = Chain {
            id: chain.id.clone(),
            residues: Vec::new(),
            molecule_type: chain.molecule_type,
        };
        for residue in &chain.residues {
            let flags = &selected[index..index + residue.atoms.len()];
            index += residue.atoms.len();
            if flags.iter().any(|&v| v) {
                let mut r = residue.clone();
                if !residues {
                    r.atoms = r
                        .atoms
                        .into_iter()
                        .zip(flags)
                        .filter_map(|(a, &v)| v.then_some(a))
                        .collect();
                }
                current.residues.push(r);
            } else if !current.residues.is_empty() {
                result.chains.push(current.clone());
                current.residues.clear();
            }
        }
        if !current.residues.is_empty() {
            result.chains.push(current);
        }
    }
    for ligand in &protein.ligands {
        let flags = &selected[index..index + ligand.atoms.len()];
        index += ligand.atoms.len();
        let mut l = ligand.clone();
        l.atoms = l
            .atoms
            .into_iter()
            .zip(flags)
            .filter_map(|(a, &v)| v.then_some(a))
            .collect();
        if !l.atoms.is_empty() {
            result.ligands.push(l);
        }
    }
    result
}
fn position(a: &Atom) -> [f64; 3] {
    [a.x, a.y, a.z]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: [f64; 3]) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    scale(a, 1.0 / norm(a).max(1e-12))
}
fn triangle(out: &mut Vec<RibbonTriangle>, verts: [[f64; 3]; 3], colour: [u8; 3]) {
    let normal = unit(cross(sub(verts[1], verts[0]), sub(verts[2], verts[0])));
    out.push(RibbonTriangle {
        surface: false,
        material: None,
        smooth: None,
        colour_override: false,
        verts,
        color: colour,
        normal,
    });
}
fn cylinder(out: &mut Vec<RibbonTriangle>, a: [f64; 3], b: [f64; 3], radius: f64, colour: [u8; 3]) {
    let direction = unit(sub(b, a));
    if norm(sub(b, a)) < 1e-6 {
        return;
    }
    let u = unit(cross(
        direction,
        if direction[0].abs() < 0.8 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        },
    ));
    let v = cross(direction, u);
    let ring: Vec<_> = (0..8)
        .map(|i| {
            let t = i as f64 * std::f64::consts::TAU / 8.0;
            scale(add(scale(u, t.cos()), scale(v, t.sin())), radius)
        })
        .collect();
    for i in 0..8 {
        let j = (i + 1) % 8;
        let aa = add(a, ring[i]);
        let ab = add(a, ring[j]);
        let ba = add(b, ring[i]);
        let bb = add(b, ring[j]);
        triangle(out, [aa, ab, bb], colour);
        triangle(out, [aa, bb, ba], colour);
    }
}
fn sphere(out: &mut Vec<RibbonTriangle>, centre: [f64; 3], radius: f64, colour: [u8; 3]) {
    // A small cached mesh is sufficient for selected sidechains; shared rasterizer
    // gives proper depth and opacity without a second atom-rendering pipeline.
    let point = |lat: usize, lon: usize| {
        let t = lat as f64 * std::f64::consts::PI / 6.0;
        let p = lon as f64 * std::f64::consts::TAU / 8.0;
        add(
            centre,
            scale([t.sin() * p.cos(), t.sin() * p.sin(), t.cos()], radius),
        )
    };
    for lat in 0..6 {
        for lon in 0..8 {
            let a = point(lat, lon);
            let b = point(lat, lon + 1);
            let c = point(lat + 1, lon + 1);
            let d = point(lat + 1, lon);
            if lat > 0 {
                triangle(out, [a, b, c], colour);
            }
            if lat < 5 {
                triangle(out, [a, c, d], colour);
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn atoms_and_bonds(
    out: &mut Vec<RibbonTriangle>,
    protein: &Protein,
    colours: &ColorScheme,
    selected: &[bool],
    bonds: &[[usize; 2]],
    style: Style,
    options: RenderOptions,
    cell: Option<&crate::periodic::Cell>,
) {
    let mut atoms = Vec::with_capacity(selected.len());
    let mut rgb = Vec::with_capacity(selected.len());
    let mut residue_ids = Vec::with_capacity(selected.len());
    let mut owners = Vec::with_capacity(selected.len());
    let mut residue_id = 0;
    for (owner, chain) in protein.chains.iter().enumerate() {
        for residue in &chain.residues {
            for atom in &residue.atoms {
                atoms.push(atom);
                rgb.push(color_to_rgb(colours.atom_color(atom, residue, chain)));
                residue_ids.push(residue_id);
                owners.push(owner);
            }
            residue_id += 1;
        }
    }
    for (owner, ligand) in protein.ligands.iter().enumerate() {
        for atom in &ligand.atoms {
            atoms.push(atom);
            rgb.push(color_to_rgb(colours.ligand_atom_color(atom, ligand)));
            residue_ids.push(residue_id);
            owners.push(protein.chains.len() + owner);
        }
        residue_id += 1;
    }
    let mask: Vec<_> = atoms
        .iter()
        .zip(selected)
        .map(|(a, &s)| {
            s && (options.hydrogens
                || !matches!(a.element.to_ascii_uppercase().as_str(), "H" | "D" | "T"))
                && (style != Style::Sidechains
                    || !matches!(a.name.as_str(), "N" | "C" | "O" | "OXT"))
                && (style != Style::Backbone || matches!(a.name.as_str(), "CA" | "C4'"))
        })
        .collect();
    let delta = |a: usize, b: usize| {
        let d = sub(position(atoms[b]), position(atoms[a]));
        cell.map_or(d, |c| c.displacement(d))
    };
    let mut links = Vec::new();
    if style != Style::Spheres {
        if style == Style::Backbone {
            let mut last = None;
            for (i, a) in atoms.iter().enumerate() {
                if matches!(a.name.as_str(), "CA" | "C4'") {
                    if let Some(j) = last
                        && mask[i]
                        && mask[j]
                        && owners[i] == owners[j]
                        && residue_ids[i] == residue_ids[j] + 1
                        && norm(delta(j, i)) < 8.0
                    {
                        links.push([j, i]);
                    }
                    last = Some(i);
                }
            }
        } else if !bonds.is_empty() {
            links.extend(
                bonds
                    .iter()
                    .copied()
                    .filter(|[a, b]| mask.get(*a) == Some(&true) && mask.get(*b) == Some(&true)),
            );
        } else {
            // Visual fallback only when the file has no bonds. Restrict guesses
            // to each residue, so neighbouring sidechains never become bonded.
            let chosen: Vec<_> = mask
                .iter()
                .enumerate()
                .filter_map(|(i, &s)| s.then_some(i))
                .collect();
            for (k, &a) in chosen.iter().enumerate() {
                for &b in &chosen[k + 1..] {
                    if residue_ids[b] != residue_ids[a] {
                        break;
                    }
                    let d = delta(a, b);
                    let length = norm(d);
                    let cutoff = 1.3
                        * (crate::render::bond::covalent_radius(&atoms[a].element)
                            + crate::render::bond::covalent_radius(&atoms[b].element));
                    if length > 0.4 && length <= cutoff {
                        links.push([a, b]);
                    }
                }
            }
        }
        for [a, b] in links {
            let p = position(atoms[a]);
            let q = position(atoms[b]);
            let d = delta(a, b);
            let radius = 0.10 * options.bond_scale;
            // Two MIC half-bonds stay attached to their own displayed atoms even
            // when a deliberately wrapped view places them in different images.
            cylinder(out, p, add(p, scale(d, 0.5)), radius, rgb[a]);
            cylinder(out, sub(q, scale(d, 0.5)), q, radius, rgb[b]);
        }
    }
    for (i, a) in atoms.iter().enumerate() {
        if mask[i] {
            let radius = if style == Style::Spheres {
                crate::render::bond::covalent_radius(&a.element).max(0.3)
            } else {
                0.22
            };
            sphere(out, position(a), radius, rgb[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_remap_and_single_colour_sidechains_preserve_the_source() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let first = protein.chains[0].residues[0].atoms[0].x;
        let count = protein.chains[0].residues[0].atoms.len();
        let mut state = State::default();
        state.items.push(Layer {
            id: 1,
            name: "Site".into(),
            expression: "resid 1".into(),
            style: Style::Sidechains,
            material: Material::MATTE,
            colour: Some([210, 40, 70]),
            element_colours: false,
            visible: true,
        });
        let mapping: Vec<_> = (0..protein.atom_count()).rev().collect();
        state
            .update(
                &[Mask {
                    id: 1,
                    indices: (protein.atom_count() - count..protein.atom_count()).collect(),
                }],
                &[],
                &mapping,
            )
            .unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let mesh = state.mesh(&protein, &colours, RenderOptions::default(), None);
        assert!(!mesh.is_empty());
        assert!(
            mesh.iter().all(
                |t| t.color == [210, 40, 70] && t.material.as_deref() == Some(&Material::MATTE)
            )
        );
        assert_eq!(protein.chains[0].residues[0].atoms[0].x, first);
        assert!(
            state
                .update(
                    &[Mask {
                        id: 1,
                        indices: vec![protein.atom_count()]
                    }],
                    &[],
                    &mapping
                )
                .is_err()
        );
        state.items[0].visible = false;
        assert!(
            state
                .mesh(&protein, &colours, RenderOptions::default(), None)
                .is_empty()
        );
    }
    #[test]
    fn cartoon_subsets_do_not_bridge_an_unselected_residue() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut selected = vec![true; protein.atom_count()];
        let start = protein.chains[0].residues[0].atoms.len();
        let end = start + protein.chains[0].residues[1].atoms.len();
        selected[start..end].fill(false);
        let result = subset(&protein, &selected, true);
        assert_eq!(result.chains.len(), 2);
        assert_eq!(result.residue_count(), protein.residue_count() - 1);
        assert_eq!(result.chains[0].residues.len(), 1);
    }
}
