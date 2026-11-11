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
    Tube,
    VmdCartoon,
    Nucleotides(crate::render::nucleotides::Style),
    GlycanSymbols,
    SugarRings,
    LipidCartoon,
}
impl Style {
    pub const ALL: [Self; 19] = [
        Self::Cartoon,
        Self::VmdCartoon,
        Self::Tube,
        Self::Surface,
        Self::Backbone,
        Self::Sticks,
        Self::Sidechains,
        Self::Spheres,
        Self::Nucleotides(crate::render::nucleotides::Style::Plain),
        Self::Nucleotides(crate::render::nucleotides::Style::Filled),
        Self::Nucleotides(crate::render::nucleotides::Style::Slab),
        Self::Nucleotides(crate::render::nucleotides::Style::TubeSlab),
        Self::Nucleotides(crate::render::nucleotides::Style::TubeEllipsoid),
        Self::Nucleotides(crate::render::nucleotides::Style::TubeMuffler),
        Self::Nucleotides(crate::render::nucleotides::Style::Ladder),
        Self::Nucleotides(crate::render::nucleotides::Style::Stubs),
        Self::GlycanSymbols,
        Self::SugarRings,
        Self::LipidCartoon,
    ];
    pub fn uses_spline(self) -> bool {
        matches!(
            self,
            Self::Cartoon | Self::Tube | Self::VmdCartoon | Self::Nucleotides(_)
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cartoon => "NewCartoon",
            Self::Surface => "Surface",
            Self::Backbone => "Backbone",
            Self::Sticks => "Ball and stick",
            Self::Sidechains => "Sidechains + CA",
            Self::Spheres => "Spheres",
            Self::Tube => "Tube",
            Self::VmdCartoon => "Cartoon",
            Self::GlycanSymbols => "Sugars: SNFG symbols",
            Self::SugarRings => "Sugars: Filled rings",
            Self::LipidCartoon => "Lipids: Heads and tails",
            Self::Nucleotides(style) => match style {
                crate::render::nucleotides::Style::Plain => "Nucleotides: Plain",
                crate::render::nucleotides::Style::Filled => "Nucleotides: Filled",
                crate::render::nucleotides::Style::Slab => "Nucleotides: Slab",
                crate::render::nucleotides::Style::TubeSlab => "Nucleotides: Tube/Slab",
                crate::render::nucleotides::Style::TubeEllipsoid => "Nucleotides: Tube/Ellipsoid",
                crate::render::nucleotides::Style::TubeMuffler => "Nucleotides: Tube/Muffler",
                crate::render::nucleotides::Style::Ladder => "Nucleotides: Ladder",
                crate::render::nucleotides::Style::Stubs => "Nucleotides: Stubs",
            },
        }
    }
}
/// One style's appearance. A layer selection can own several independent styles.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Representation {
    pub style: Style,
    pub material: Material,
    pub inherit_material: bool,
    pub colour_scheme: Option<crate::render::color::ColorSchemeType>,
    pub colour: Option<[u8; 3]>,
    pub element_colours: bool,
    pub radius_scale: f64,
    pub bond_scale: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub expression: String,
    pub style: Style,
    /// The first style retains its legacy fields for saved-view compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_representations: Vec<Representation>,
    pub material: Material,
    #[serde(default)]
    pub inherit_material: bool,
    #[serde(default)]
    pub colour_scheme: Option<crate::render::color::ColorSchemeType>,
    pub colour: Option<[u8; 3]>,
    pub element_colours: bool,
    pub visible: bool,
    /// Assign a material to base geometry without adding an overlay.
    #[serde(default)]
    pub material_only: bool,
    #[serde(default)]
    pub selection_group: Option<String>,
    #[serde(default = "crate::materials::default_scale")]
    pub radius_scale: f64,
    // Missing in legacy states: inherit their saved base width until restored.
    #[serde(default)]
    pub bond_scale: Option<f64>,
}
impl Layer {
    pub fn representation(&self, index: usize) -> Representation {
        if index > 0 {
            return self.additional_representations[index - 1];
        }
        Representation {
            style: self.style,
            material: self.material,
            inherit_material: self.inherit_material,
            colour_scheme: self.colour_scheme,
            colour: self.colour,
            element_colours: self.element_colours,
            radius_scale: self.radius_scale,
            bond_scale: self.bond_scale,
        }
    }
    pub fn set_representation(&mut self, index: usize, r: Representation) {
        if index > 0 {
            self.additional_representations[index - 1] = r;
            return;
        }
        self.style = r.style;
        self.material = r.material;
        self.inherit_material = r.inherit_material;
        self.colour_scheme = r.colour_scheme;
        self.colour = r.colour;
        self.element_colours = r.element_colours;
        self.radius_scale = r.radius_scale;
        self.bond_scale = r.bond_scale;
    }
    pub fn representations(&self) -> impl Iterator<Item = Representation> + '_ {
        std::iter::once(self.representation(0))
            .chain(self.additional_representations.iter().copied())
    }
    pub fn representation_label(&self) -> String {
        Style::ALL
            .iter()
            .filter(|style| self.representations().any(|r| r.style == **style))
            .map(|style| style.label())
            .collect::<Vec<_>>()
            .join(" + ")
    }
    pub fn activate_representation(&mut self, index: usize) {
        if index > 0 {
            let old = self.representation(0);
            let next = self.additional_representations[index - 1];
            self.set_representation(0, next);
            self.additional_representations[index - 1] = old;
        }
    }
    pub fn add_representation(&mut self, style: Style) {
        if self.representations().any(|r| r.style == style) {
            return;
        }
        let mut r = self.representation(0);
        r.style = style;
        r.material.opacity = 1.0;
        self.additional_representations.push(r);
    }
    pub fn remove_representation(&mut self, style: Style) -> bool {
        if self.style == style {
            if self.additional_representations.is_empty() {
                return false;
            }
            let next = self.additional_representations.remove(0);
            self.set_representation(0, next);
        } else {
            self.additional_representations.retain(|r| r.style != style);
        }
        true
    }
    pub fn active_count(&self) -> usize {
        if self.material_only || !self.visible {
            return 0;
        }
        self.representations()
            .filter(|r| r.inherit_material || r.material.opacity > 0.)
            .count()
    }
    pub fn validate_geometry(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.additional_representations.len() < Style::ALL.len(),
            "Too many representations for one group"
        );
        anyhow::ensure!(
            !self.material_only || self.additional_representations.is_empty(),
            "Material assignments cannot contain representations"
        );
        let mut styles = Vec::new();
        for r in self.representations() {
            anyhow::ensure!(
                !styles.contains(&r.style),
                "Duplicate representation in group"
            );
            styles.push(r.style);
            r.material.validate()?;
            anyhow::ensure!(
                (0.1..=5.0).contains(&r.radius_scale)
                    && r.bond_scale.is_none_or(|v| (0.1..=5.0).contains(&v)),
                "Layer radius and bond width must be 0.1..5"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Spec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub id: u64,
    pub expression: String,
    pub visible: bool,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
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
                group: l.selection_group.clone(),
                id: l.id,
                expression: l.expression.clone(),
                visible: l.visible,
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
        if self.masks != next || self.bonds != next_bonds {
            self.masks = next;
            self.bonds = next_bonds;
            self.revision = self.revision.wrapping_add(1);
        }
        Ok(())
    }
    pub fn mesh_bounded(
        &self,
        protein: &Protein,
        colours: &ColorScheme,
        options: RenderOptions,
        cell: Option<&crate::periodic::Cell>,
        budget: usize,
        text_lod: Option<crate::render::ribbon::RibbonLod>,
    ) -> anyhow::Result<Vec<RibbonTriangle>> {
        let mut out = Vec::new();
        self.mesh_into(protein, colours, options, cell, budget, text_lod, &mut out)?;
        Ok(out)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn mesh_into(
        &self,
        protein: &Protein,
        colours: &ColorScheme,
        options: RenderOptions,
        cell: Option<&crate::periodic::Cell>,
        budget: usize,
        text_lod: Option<crate::render::ribbon::RibbonLod>,
        out: &mut Vec<RibbonTriangle>,
    ) -> anyhow::Result<()> {
        out.clear();
        if out.capacity() > budget.saturating_mul(2) {
            *out = Vec::new();
        }
        let mut selected = vec![false; protein.atom_count()];
        let mut schemes: Vec<ColorScheme> = Vec::new();
        let active = self.items.iter().map(Layer::active_count).sum::<usize>();
        let share = budget / active.max(1);
        for layer in self.items.iter().filter(|l| l.active_count() > 0) {
            selected.fill(false);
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
            if layer.material_only {
                continue;
            }
            layer.validate_geometry()?;
            for representation in layer
                .representations()
                .filter(|r| r.inherit_material || r.material.opacity > 0.)
            {
                let start = out.len();
                let element_scheme;
                let colours = if let Some(kind) = representation.colour_scheme {
                    let index = schemes
                        .iter()
                        .position(|c| c.scheme_type == kind)
                        .unwrap_or_else(|| {
                            let mut local = colours.clone();
                            local.set_scheme_type(kind);
                            local.prepare(protein);
                            schemes.push(local);
                            schemes.len() - 1
                        });
                    &schemes[index]
                } else if representation.element_colours {
                    element_scheme = colours.element_scheme();
                    &element_scheme
                } else {
                    colours
                };
                match representation.style {
                    Style::GlycanSymbols | Style::SugarRings | Style::LipidCartoon => {
                        crate::render::molecules::append(
                            out,
                            protein,
                            colours,
                            &selected,
                            &self.bonds,
                            representation.style,
                            options,
                            representation.radius_scale,
                            cell,
                            share,
                        )?;
                    }
                    Style::Nucleotides(style) => {
                        let mut subset = subset(protein, &selected, true);
                        subset.chains.retain(|c| {
                            matches!(c.molecule_type, MoleculeType::DNA | MoleculeType::RNA)
                        });
                        subset.ligands.clear();
                        let lod = text_lod
                            .unwrap_or_else(|| {
                                crate::render::ribbon::RibbonLod::for_residue_count(
                                    subset.residue_count(),
                                )
                                .with_quality(options.quality)
                            })
                            .with_nucleotides(style, options.hydrogens)
                            .with_radius(options.tube_radius_scale * representation.radius_scale)
                            .bounded(&subset, share)?;
                        crate::render::ribbon::append_ribbon_mesh_with_lod(
                            &subset, colours, lod, out,
                        );
                    }
                    Style::Cartoon | Style::Tube | Style::VmdCartoon | Style::Surface => {
                        let subset = subset(protein, &selected, representation.style.uses_spline());
                        if representation.style == Style::Surface {
                            out.extend(crate::render::surface::generate_bounded(
                                &subset, colours, options, true, share,
                            ));
                        } else {
                            crate::render::ribbon::append_ribbon_mesh_with_lod(
                                &subset,
                                colours,
                                text_lod
                                    .unwrap_or_else(|| {
                                        crate::render::ribbon::RibbonLod::for_residue_count(
                                            subset.residue_count(),
                                        )
                                        .with_quality(options.quality)
                                    })
                                    .with_widths(
                                        options.helix_width * representation.radius_scale,
                                        options.sheet_width * representation.radius_scale,
                                    )
                                    .with_radius(
                                        options.tube_radius_scale * representation.radius_scale,
                                    )
                                    .with_nucleotides(options.nucleotide_style, options.hydrogens)
                                    .with_style(match representation.style {
                                        Style::Tube => crate::render::ribbon::BackboneStyle::Tube,
                                        Style::VmdCartoon => {
                                            crate::render::ribbon::BackboneStyle::Cartoon
                                        }
                                        _ => crate::render::ribbon::BackboneStyle::NewCartoon,
                                    })
                                    .bounded(&subset, share)?,
                                out,
                            );
                        }
                    }
                    _ => atoms_and_bonds(
                        out,
                        protein,
                        colours,
                        &selected,
                        &self.bonds,
                        representation.style,
                        RenderOptions {
                            bond_scale: 0.8
                                * representation
                                    .bond_scale
                                    .unwrap_or(options.bond_scale / 0.8),
                            ..options
                        },
                        representation.radius_scale,
                        cell,
                        share,
                    )?,
                }
                let material = (!representation.inherit_material)
                    .then(|| std::sync::Arc::new(representation.material));
                for triangle in &mut out[start..] {
                    triangle.material = material.clone().or_else(|| {
                        let centre = std::array::from_fn(|i| {
                            (triangle.verts[0][i] + triangle.verts[1][i] + triangle.verts[2][i])
                                / 3.
                        });
                        colours.group_material(centre)
                    });
                    if let Some(rgb) = representation.colour {
                        triangle.color = rgb;
                        triangle.colour_override = true;
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn mesh(
        &self,
        protein: &Protein,
        colours: &ColorScheme,
        options: RenderOptions,
        cell: Option<&crate::periodic::Cell>,
    ) -> Vec<RibbonTriangle> {
        self.mesh_bounded(
            protein,
            colours,
            options,
            cell,
            crate::render::mesh::SCENE_TRIANGLES,
            None,
        )
        .unwrap()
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
        l.retain_atoms(flags);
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
pub(crate) fn cylinder(
    out: &mut Vec<RibbonTriangle>,
    a: [f64; 3],
    b: [f64; 3],
    radius: f64,
    colour: [u8; 3],
    quality: crate::render::quality::Quality,
) {
    let segments = 8 * quality.scale();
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
    let ring: Vec<_> = (0..segments)
        .map(|i| {
            let t = i as f64 * std::f64::consts::TAU / segments as f64;
            scale(add(scale(u, t.cos()), scale(v, t.sin())), radius)
        })
        .collect();
    for i in 0..segments {
        let j = (i + 1) % segments;
        let aa = add(a, ring[i]);
        let ab = add(a, ring[j]);
        let ba = add(b, ring[i]);
        let bb = add(b, ring[j]);
        triangle(out, [aa, ab, bb], colour);
        triangle(out, [aa, bb, ba], colour);
    }
}
pub(crate) fn sphere(
    out: &mut Vec<RibbonTriangle>,
    centre: [f64; 3],
    radius: f64,
    colour: [u8; 3],
    quality: crate::render::quality::Quality,
) {
    let latitudes = 6 * quality.scale();
    let longitudes = 8 * quality.scale();
    // A small cached mesh is sufficient for selected sidechains; shared rasterizer
    // gives proper depth and opacity without a second atom-rendering pipeline.
    let point = |lat: usize, lon: usize| {
        let t = lat as f64 * std::f64::consts::PI / latitudes as f64;
        let p = lon as f64 * std::f64::consts::TAU / longitudes as f64;
        add(
            centre,
            scale([t.sin() * p.cos(), t.sin() * p.sin(), t.cos()], radius),
        )
    };
    for lat in 0..latitudes {
        for lon in 0..longitudes {
            let a = point(lat, lon);
            let b = point(lat, lon + 1);
            let c = point(lat + 1, lon + 1);
            let d = point(lat + 1, lon);
            if lat > 0 {
                triangle(out, [a, b, c], colour);
            }
            if lat + 1 < latitudes {
                triangle(out, [a, c, d], colour);
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn atoms_and_bonds(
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
    let atom_triangles = mask
        .iter()
        .filter(|&&v| v)
        .count()
        .saturating_mul(options.quality.sphere_triangles());
    anyhow::ensure!(
        atom_triangles <= budget,
        "Atom representation exceeds the scene geometry budget; reduce the selection or hide a layer"
    );
    let max_links = (budget - atom_triangles) / (32 * options.quality.scale());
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
                        anyhow::ensure!(
                            links.len() < max_links,
                            "Bonds exceed the scene geometry budget"
                        );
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
                    .filter(|[a, b]| mask.get(*a) == Some(&true) && mask.get(*b) == Some(&true))
                    .take(max_links + 1),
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
                        anyhow::ensure!(
                            links.len() < max_links,
                            "Bonds exceed the scene geometry budget"
                        );
                        links.push([a, b]);
                    }
                }
            }
        }
        anyhow::ensure!(
            links.len() <= max_links,
            "Bonds exceed the scene geometry budget"
        );
        for [a, b] in links {
            let p = position(atoms[a]);
            let q = position(atoms[b]);
            let d = delta(a, b);
            let radius = 0.10 * options.bond_scale;
            // Two MIC half-bonds stay attached to their own displayed atoms even
            // when a deliberately wrapped view places them in different images.
            cylinder(
                out,
                p,
                add(p, scale(d, 0.5)),
                radius,
                rgb[a],
                options.quality,
            );
            cylinder(
                out,
                sub(q, scale(d, 0.5)),
                q,
                radius,
                rgb[b],
                options.quality,
            );
        }
    }
    for (i, a) in atoms.iter().enumerate() {
        if mask[i] {
            let radius = if style == Style::Spheres {
                crate::render::bond::covalent_radius(&a.element).max(0.3)
            } else {
                0.22
            };
            sphere(
                out,
                position(a),
                radius * radius_scale,
                rgb[i],
                options.quality,
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_styles_share_one_selection_and_keep_independent_appearance() {
        use crate::render::color::ColorSchemeType as C;
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut layer = Layer {
            id: 1,
            name: "Atoms".into(),
            expression: "index 0 1".into(),
            style: Style::Spheres,
            additional_representations: Vec::new(),
            material: Material::MATTE,
            inherit_material: false,
            colour_scheme: Some(C::Hydrophobicity),
            colour: Some([10, 20, 30]),
            element_colours: false,
            visible: true,
            material_only: false,
            selection_group: None,
            radius_scale: 1.,
            bond_scale: Some(1.),
        };
        layer.add_representation(Style::Sticks);
        layer.add_representation(Style::Sticks);
        assert_eq!(layer.additional_representations.len(), 1);
        let mut sticks = layer.representation(1);
        sticks.colour = Some([210, 120, 40]);
        sticks.material.opacity = 0.4;
        sticks.radius_scale = 0.5;
        layer.set_representation(1, sticks);
        let wire = serde_json::to_string(&layer).unwrap();
        let restored: Layer = serde_json::from_str(&wire).unwrap();
        restored.validate_geometry().unwrap();
        let mut state = State {
            items: vec![restored],
            masks: vec![Mask {
                id: 1,
                indices: vec![0, 1],
            }],
            bonds: vec![[0, 1]],
            ..Default::default()
        };
        assert_eq!(state.specs().len(), 1);
        assert_eq!(state.items[0].active_count(), 2);
        let mesh = state
            .mesh_bounded(
                &protein,
                &ColorScheme::new(C::Chain, protein.residue_count()),
                RenderOptions::default(),
                None,
                10_000,
                None,
            )
            .unwrap();
        assert!(
            mesh.iter()
                .any(|t| t.color == [10, 20, 30] && t.material.as_ref().unwrap().opacity == 1.)
        );
        assert!(
            mesh.iter()
                .any(|t| t.color == [210, 120, 40] && t.material.as_ref().unwrap().opacity == 0.4)
        );
        let layer = &mut state.items[0];
        layer.activate_representation(1);
        assert_eq!(layer.colour, Some([210, 120, 40]));
        assert!(layer.remove_representation(Style::Spheres));
        assert_eq!(layer.style, Style::Sticks);
        assert_eq!(layer.material.opacity, 0.4);
        assert!(!layer.remove_representation(Style::Sticks));
        assert!(layer.additional_representations.is_empty());
        let mut legacy = serde_json::to_value(layer).unwrap();
        legacy
            .as_object_mut()
            .unwrap()
            .remove("additional_representations");
        assert!(
            serde_json::from_value::<Layer>(legacy)
                .unwrap()
                .additional_representations
                .is_empty()
        );
    }

    #[test]
    fn element_styles_use_the_shared_palette_and_exact_style_colours_win() {
        use crate::render::color::ColorSchemeType as C;
        let p = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut entities = crate::appearance::EntityColors::default();
        std::sync::Arc::make_mut(&mut entities.elements).insert("N".into(), [12, 34, 56]);
        let colours = ColorScheme::new(C::Chain, p.residue_count()).with_entity_colors(entities);
        let mut state = State::default();
        state.items.push(Layer {
            id: 1,
            name: "Atom".into(),
            expression: "protein".into(),
            style: Style::Spheres,
            additional_representations: Vec::new(),
            material: Material::MATTE,
            inherit_material: false,
            colour_scheme: None,
            colour: None,
            element_colours: true,
            visible: true,
            material_only: false,
            selection_group: None,
            radius_scale: 1.,
            bond_scale: None,
        });
        state.masks.push(Mask {
            id: 1,
            indices: vec![0],
        });
        assert_eq!(p.chains[0].residues[0].atoms[0].element, "N");
        for kind in [None, Some(C::Element)] {
            state.items[0].colour_scheme = kind;
            let mesh = state.mesh(&p, &colours, RenderOptions::default(), None);
            assert!(!mesh.is_empty());
            assert!(mesh.iter().all(|t| t.color == [12, 34, 56]));
        }
        state.items[0].colour = Some([99, 88, 77]);
        assert!(
            state
                .mesh(&p, &colours, RenderOptions::default(), None)
                .iter()
                .all(|t| t.color == [99, 88, 77])
        );
    }

    #[test]
    fn independent_property_layers_share_sources_and_inherit_materials() {
        use crate::render::color::{ColorSchemeType as C, color_to_rgb};
        let p = crate::parser::pdb::load_structure("examples/4HHB.pdb").unwrap();
        let index_b = p.chains[0]
            .residues
            .iter()
            .map(|r| r.atoms.len())
            .sum::<usize>();
        let global = ColorScheme::new(C::Chain, p.residue_count());
        let mut state = State::default();
        for (id, index, kind) in [(1, 0, C::Hydrophobicity), (2, index_b, C::Electrostatic)] {
            state.items.push(Layer {
                id,
                name: format!("Property {id}"),
                expression: "protein".into(),
                style: Style::Sticks,
                additional_representations: Vec::new(),
                material: Material {
                    opacity: 0.,
                    ..Material::MATTE
                },
                inherit_material: true,
                colour_scheme: Some(kind),
                colour: None,
                element_colours: false,
                visible: true,
                material_only: false,
                selection_group: None,
                radius_scale: 1.,
                bond_scale: Some(1.),
            });
            state.masks.push(Mask {
                id,
                indices: vec![index],
            });
        }
        let mesh = state
            .mesh_bounded(&p, &global, RenderOptions::default(), None, 10_000, None)
            .unwrap();
        let n = crate::render::quality::Quality::Low.sphere_triangles();
        assert_eq!(mesh.len(), 2 * n);
        for (i, kind) in [C::Hydrophobicity, C::Electrostatic]
            .into_iter()
            .enumerate()
        {
            let mut expected = ColorScheme::new(kind, p.residue_count());
            expected.prepare(&p);
            let chain = &p.chains[i];
            let residue = &chain.residues[0];
            let rgb = color_to_rgb(expected.atom_color(&residue.atoms[0], residue, chain));
            assert!(
                mesh[i * n..(i + 1) * n]
                    .iter()
                    .all(|t| t.color == rgb && t.material.is_none())
            );
        }
        let mut value = serde_json::to_value(&state.items[0]).unwrap();
        value.as_object_mut().unwrap().remove("inherit_material");
        value.as_object_mut().unwrap().remove("colour_scheme");
        let old: Layer = serde_json::from_value(value).unwrap();
        assert!(!old.inherit_material && old.colour_scheme.is_none());
        state.items[0].inherit_material = false;
        assert_eq!(
            state
                .mesh_bounded(&p, &global, RenderOptions::default(), None, 10_000, None)
                .unwrap()
                .len(),
            n
        );
    }
    #[test]
    fn sphere_quality_keeps_radius_and_emits_requested_subdivisions() {
        let centre = [1.2, 3.4, 5.6];
        let radius = 2.0;
        let mut previous = 0;
        for quality in [
            crate::render::quality::Quality::Low,
            crate::render::quality::Quality::Medium,
            crate::render::quality::Quality::High,
        ] {
            let mut mesh = Vec::new();
            sphere(&mut mesh, centre, radius, [20, 30, 40], quality);
            assert_eq!(mesh.len(), quality.sphere_triangles());
            assert!(mesh.len() > previous);
            previous = mesh.len();
            for vertex in mesh.iter().flat_map(|t| t.verts) {
                assert!((norm(sub(vertex, centre)) - radius).abs() < 1e-10);
            }
        }
    }
    #[test]
    fn layer_radius_resizes_mesh_without_changing_atoms_or_polygon_count() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Element,
            protein.residue_count(),
        );
        let mut selected = vec![false; protein.atom_count()];
        selected[0] = true;
        let centre = position(&protein.chains[0].residues[0].atoms[0]);
        let mut small = Vec::new();
        let mut big = Vec::new();
        for (scale, output) in [(1.0, &mut small), (2.0, &mut big)] {
            atoms_and_bonds(
                output,
                &protein,
                &colours,
                &selected,
                &[],
                Style::Spheres,
                RenderOptions::default(),
                scale,
                None,
                10_000,
            )
            .unwrap();
        }
        assert_eq!(small.len(), big.len());
        for (a, b) in small
            .iter()
            .flat_map(|t| t.verts)
            .zip(big.iter().flat_map(|t| t.verts))
        {
            assert!((norm(sub(b, centre)) - 2.0 * norm(sub(a, centre))).abs() < 1e-10);
        }
        assert_eq!(position(&protein.chains[0].residues[0].atoms[0]), centre);
    }

    #[test]
    fn layer_bond_width_is_independent_and_legacy_layers_keep_inherited_width() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Element,
            protein.residue_count(),
        );
        let mut state = State {
            items: vec![Layer {
                inherit_material: false,
                colour_scheme: None,
                id: 1,
                name: "sticks".into(),
                expression: "protein".into(),
                style: Style::Sticks,
                additional_representations: Vec::new(),
                material: Material::MATTE,
                colour: None,
                element_colours: true,
                material_only: false,
                selection_group: None,
                visible: true,
                radius_scale: 0.1,
                bond_scale: Some(1.0),
            }],
            masks: vec![Mask {
                id: 1,
                indices: vec![0, 1],
            }],
            bonds: vec![[0, 1]],
            ..Default::default()
        };
        let small = state.mesh(&protein, &colours, RenderOptions::default(), None);
        let wide_options = RenderOptions {
            bond_scale: 2.4,
            ..Default::default()
        };
        let unchanged = state.mesh(&protein, &colours, wide_options, None);
        assert_eq!(
            small.iter().map(|t| t.verts).collect::<Vec<_>>(),
            unchanged.iter().map(|t| t.verts).collect::<Vec<_>>()
        );
        state.items[0].bond_scale = None;
        let legacy = state.mesh(&protein, &colours, wide_options, None);
        assert_ne!(
            small.iter().map(|t| t.verts).collect::<Vec<_>>(),
            legacy.iter().map(|t| t.verts).collect::<Vec<_>>()
        );
    }

    #[test]
    fn scene_budget_rejects_atom_mesh_before_emitting_and_bounds_surfaces() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let mut state = State::default();
        for id in 1..=4 {
            state.items.push(Layer {
                inherit_material: false,
                colour_scheme: None,
                id,
                name: format!("{id}"),
                expression: "protein".into(),
                style: Style::Surface,
                additional_representations: Vec::new(),
                material: Material::MATTE,
                colour: None,
                element_colours: false,
                radius_scale: 1.0,
                bond_scale: Some(1.0),
                material_only: false,
                selection_group: None,
                visible: true,
            });
            state.masks.push(Mask {
                id,
                indices: (0..protein.atom_count()).collect(),
            });
        }
        let mesh = state
            .mesh_bounded(
                &protein,
                &colours,
                RenderOptions::default(),
                None,
                8000,
                None,
            )
            .unwrap();
        assert!(!mesh.is_empty());
        assert!(mesh.len() <= 8000);
        state.items[0].style = Style::Spheres;
        assert!(
            state
                .mesh_bounded(
                    &protein,
                    &colours,
                    RenderOptions::default(),
                    None,
                    8000,
                    None
                )
                .is_err()
        );
    }
    #[test]
    fn cartoon_layer_must_append_without_losing_previous_geometry() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let colours = ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        let layer = |id, style| Layer {
            inherit_material: false,
            colour_scheme: None,
            id,
            name: format!("Layer {id}"),
            material_only: false,
            selection_group: None,
            expression: "all".into(),
            style,
            additional_representations: Vec::new(),
            material: Material::MATTE,
            colour: None,
            element_colours: false,
            radius_scale: 1.0,
            bond_scale: Some(1.0),
            visible: true,
        };
        let mask = |id| Mask {
            id,
            indices: (0..protein.atom_count()).collect(),
        };
        let mut state = State {
            items: vec![layer(1, Style::Spheres)],
            masks: vec![mask(1), mask(2)],
            ..Default::default()
        };
        let first = state
            .mesh(&protein, &colours, RenderOptions::default(), None)
            .len();
        state.items = vec![layer(2, Style::Cartoon)];
        let second = state
            .mesh(&protein, &colours, RenderOptions::default(), None)
            .len();
        state.items = vec![layer(1, Style::Spheres), layer(2, Style::Cartoon)];
        let combined = state.mesh(&protein, &colours, RenderOptions::default(), None);
        assert_eq!(combined.len(), first + second);
        let first_colour = [10, 20, 30];
        let second_colour = [40, 50, 60];
        state.items[0].colour = Some(first_colour);
        state.items[1].colour = Some(second_colour);
        for reverse in [false, true] {
            if reverse {
                state.items.reverse();
            }
            let mesh = state.mesh(&protein, &colours, RenderOptions::default(), None);
            let split = if reverse { second } else { first };
            assert!(
                mesh[..split]
                    .iter()
                    .all(|t| t.color == if reverse { second_colour } else { first_colour })
            );
            assert!(
                mesh[split..]
                    .iter()
                    .all(|t| t.color == if reverse { first_colour } else { second_colour })
            );
        }
        state.items = vec![layer(1, Style::Cartoon), layer(2, Style::Cartoon)];
        assert_eq!(
            state
                .mesh(&protein, &colours, RenderOptions::default(), None)
                .len(),
            second * 2
        );
        state.masks[0].indices.clear();
        assert_eq!(
            state
                .mesh(&protein, &colours, RenderOptions::default(), None)
                .len(),
            second
        );
    }
    #[test]
    fn masks_remap_and_single_colour_sidechains_preserve_the_source() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let first = protein.chains[0].residues[0].atoms[0].x;
        let count = protein.chains[0].residues[0].atoms.len();
        let mut state = State::default();
        state.items.push(Layer {
            inherit_material: false,
            colour_scheme: None,
            id: 1,
            name: "Site".into(),
            expression: "resid 1".into(),
            style: Style::Sidechains,
            additional_representations: Vec::new(),
            material: Material::MATTE,
            colour: Some([210, 40, 70]),
            element_colours: false,
            radius_scale: 1.0,
            bond_scale: Some(1.0),
            material_only: false,
            selection_group: None,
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
