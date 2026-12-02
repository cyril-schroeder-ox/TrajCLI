use std::collections::HashSet;

use crate::model::interface::InterfaceAnalysis;
use crate::model::protein::{Atom, Chain, Ligand, LigandType, Residue, SecondaryStructure};
use crate::model::selection::ResidueColorOverrides;
use ratatui::style::Color;

/// Available color schemes
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ColorSchemeType {
    Structure,
    Chain,
    Element,
    BFactor,
    Rainbow,
    Interface,
    Plddt,
    Hydrophobicity,
    ResidueCharge,
    Electrostatic,
    Nucleotide,
    ResidueType,
    Sasa,
    Rmsf,
}

impl ColorSchemeType {
    pub fn next(&self, has_plddt: bool) -> Self {
        match self {
            Self::Structure => Self::Element,
            Self::Element => Self::Chain,
            Self::Chain => Self::BFactor,
            Self::BFactor => Self::Rainbow,
            Self::Rainbow => {
                if has_plddt {
                    Self::Plddt
                } else {
                    Self::Hydrophobicity
                }
            }
            Self::Plddt => Self::Hydrophobicity,
            Self::Hydrophobicity => Self::ResidueType,
            Self::ResidueCharge => Self::Electrostatic,
            Self::Electrostatic => Self::Nucleotide,
            Self::Nucleotide => Self::Sasa,
            Self::Sasa => Self::Rmsf,
            Self::Rmsf => Self::Structure,
            Self::ResidueType => Self::ResidueCharge,
            // Interface is toggled separately via 'f' key
            Self::Interface => Self::Structure,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Structure => "Structure",
            Self::Chain => "Chain",
            Self::Element => "Element",
            Self::BFactor => "B-Factor",
            Self::Sasa => "Relative accessibility",
            Self::Rmsf => "RMSF",
            Self::Rainbow => "Rainbow",
            Self::Interface => "Interface",
            Self::Plddt => "pLDDT",
            Self::Hydrophobicity => "Hydrophobicity",
            Self::ResidueCharge => "Residue charge",
            Self::Electrostatic => "Potential",
            Self::Nucleotide => "Nucleotide",
            Self::ResidueType => "Residue type (VMD)",
        }
    }
}

/// Color scheme for rendering
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ColorScheme {
    pub scheme_type: ColorSchemeType,
    #[serde(default)]
    computed: std::sync::Arc<
        std::collections::BTreeMap<ColorSchemeType, std::sync::Arc<super::scalar::Scalar>>,
    >,
    #[serde(skip)]
    field: Option<std::sync::Arc<super::properties::Field>>,
    #[serde(skip)]
    field_cache: Option<FieldCache>,
    #[serde(skip)]
    groups: Option<std::sync::Arc<crate::group_materials::Index>>,
    total_residues: usize,
    chain_palette: usize,
    #[serde(default)]
    colormap: Option<crate::colours::Map>,
    #[serde(default)]
    property_colormaps: std::collections::BTreeMap<ColorSchemeType, crate::colours::Map>,
    /// For Interface mode: chain ID of the "focus" (antibody) chain
    focus_chain_id: String,
    /// For Interface mode: exact (chain, sequence number, insertion code) IDs.
    interface_residues_by_id: HashSet<(String, i32, Option<String>)>,
    /// Exact residue colors layered above every regular and interface scheme.
    residue_colors: ResidueColorOverrides,
    entity_colors: crate::appearance::EntityColors,
}

fn map_defaults_path() -> Option<std::path::PathBuf> {
    crate::keybindings::KeyBindings::default_path()
        .map(|p| p.with_file_name("colour-defaults.json"))
}
fn read_map_defaults(
    path: &std::path::Path,
) -> anyhow::Result<std::collections::BTreeMap<ColorSchemeType, crate::colours::Map>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(65537)
        .read_to_end(&mut data)?;
    anyhow::ensure!(data.len() <= 65536, "Colour defaults exceed 64 KiB");
    Ok(serde_json::from_slice(&data)?)
}

pub(crate) type FieldCache =
    std::sync::Arc<std::sync::OnceLock<std::sync::Arc<super::properties::Field>>>;

impl ColorScheme {
    pub fn new(scheme_type: ColorSchemeType, total_residues: usize) -> Self {
        Self {
            scheme_type,
            computed: Default::default(),
            field: None,
            field_cache: None,
            groups: None,
            total_residues,
            chain_palette: 0,
            colormap: None,
            property_colormaps: Default::default(),
            focus_chain_id: String::new(),
            interface_residues_by_id: HashSet::new(),
            residue_colors: ResidueColorOverrides::default(),
            entity_colors: crate::appearance::EntityColors::default(),
        }
    }

    pub fn new_interface(
        total_residues: usize,
        focus_chain: usize,
        analysis: &InterfaceAnalysis,
        protein: &crate::model::protein::Protein,
    ) -> Self {
        let focus_chain_id = protein
            .chains
            .get(focus_chain)
            .map(|c| c.id.clone())
            .unwrap_or_default();
        Self {
            scheme_type: ColorSchemeType::Interface,
            computed: Default::default(),
            field: None,
            field_cache: None,
            groups: None,
            total_residues,
            chain_palette: 0,
            colormap: None,
            property_colormaps: Default::default(),
            focus_chain_id,
            interface_residues_by_id: analysis.interface_residues_by_id_with_protein(protein),
            residue_colors: ResidueColorOverrides::default(),
            entity_colors: crate::appearance::EntityColors::default(),
        }
    }

    pub fn describe(&self) -> serde_json::Value {
        let mut settings = self.clone();
        settings.clear_calculated();
        let mut value = serde_json::to_value(settings).expect("finite colour settings");
        value["computed"]=serde_json::json!(self.computed.iter().map(|(kind,data)|{let mut details=data.details.clone();if let Some(v)=details.as_object_mut(){v.remove("absolute_sasa_angstrom2");}serde_json::json!({"kind":kind,"label":data.label,"units":data.units,"low":data.low,"high":data.high,"details":details,"residues":data.values.values().map(|r|r.values().map(|c|c.len()).sum::<usize>()).sum::<usize>()})}).collect::<Vec<_>>());
        value
    }
    pub fn property_page(&self, start: usize, count: usize) -> anyhow::Result<serde_json::Value> {
        let data = self
            .computed
            .get(&self.scheme_type)
            .ok_or_else(|| anyhow::anyhow!("Select a calculated sasa or rmsf property first"))?;
        anyhow::ensure!(count <= 10000, "At most 10000 values per page");
        let rows=data.values.iter().flat_map(|(chain,residues)|residues.iter().flat_map(move |(resid,codes)|codes.iter().map(move |(icode,value)|serde_json::json!({"chain":chain,"residue":resid,"insertion_code":icode,"value":value})))).skip(start).take(count).collect::<Vec<_>>();
        Ok(serde_json::json!({"label":data.label,"units":data.units,"start":start,"values":rows}))
    }
    pub fn calculated(&self) -> impl Iterator<Item = &std::sync::Arc<super::scalar::Scalar>> {
        self.computed.values()
    }
    pub fn with_calculated_from(mut self, previous: &Self) -> Self {
        self.computed = previous.computed.clone();
        self
    }
    pub fn clear_calculated(&mut self) {
        self.computed = Default::default();
    }
    pub fn history_value(&self) -> serde_json::Value {
        let mut settings = self.clone();
        settings.clear_calculated();
        let mut value = serde_json::to_value(settings).expect("finite colour settings");
        value["calculated_revision"] = serde_json::json!(
            self.computed
                .iter()
                .map(|(kind, data)| (*kind, std::sync::Arc::as_ptr(data) as usize))
                .collect::<Vec<_>>()
        );
        value
    }
    pub fn set_calculated(&mut self, data: super::scalar::Scalar) -> anyhow::Result<()> {
        data.validate()?;
        let kind = data.kind;
        std::sync::Arc::make_mut(&mut self.computed).insert(kind, std::sync::Arc::new(data));
        self.set_scheme_type(kind);
        Ok(())
    }
    fn scalar_color(&self, residue: &Residue, chain: &Chain) -> Color {
        let Some(data) = self.computed.get(&self.scheme_type) else {
            return Color::Rgb(160, 160, 160);
        };
        let Some(value) = data.value(
            &chain.id,
            residue.seq_num,
            residue.insertion_code.as_deref(),
        ) else {
            return Color::Rgb(160, 160, 160);
        };
        static DEFAULT: std::sync::LazyLock<crate::colours::Map> =
            std::sync::LazyLock::new(|| crate::colours::Map::find("viridis").unwrap());
        let map = self.colormap.unwrap_or(*DEFAULT);
        let [r, g, b] = map.sample(((value - data.low) / (data.high - data.low)).clamp(0.0, 1.0));
        Color::Rgb(r, g, b)
    }
    pub fn chain_palette(&self) -> usize {
        self.chain_palette
    }

    pub fn with_chain_palette(mut self, palette: usize) -> Self {
        self.chain_palette = palette % 7;
        self
    }

    pub fn colormap(&self) -> Option<crate::colours::Map> {
        self.colormap
    }

    pub fn with_colormap(mut self, map: Option<crate::colours::Map>) -> Self {
        self.colormap = map;
        if let Some(map) = map {
            self.property_colormaps.insert(self.scheme_type, map);
        } else {
            self.property_colormaps.remove(&self.scheme_type);
        }
        self
    }
    pub fn with_property_maps_from(mut self, previous: &Self) -> Self {
        self.computed = previous.computed.clone();
        self.property_colormaps = previous.property_colormaps.clone();
        if let Some(map) = previous.colormap {
            self.property_colormaps.insert(previous.scheme_type, map);
        }
        self.colormap = self.property_colormaps.get(&self.scheme_type).copied();
        self
    }
    pub fn set_scheme_type(&mut self, kind: ColorSchemeType) {
        if self.scheme_type == kind {
            return;
        }
        if let Some(map) = self.colormap {
            self.property_colormaps.insert(self.scheme_type, map);
        }
        self.scheme_type = kind;
        self.colormap = self.property_colormaps.get(&kind).copied();
    }
    pub fn with_map_defaults(mut self) -> Self {
        if let Some(path) = map_defaults_path()
            && let Ok(maps) = read_map_defaults(&path)
        {
            self.property_colormaps = maps;
            self.colormap = self.property_colormaps.get(&self.scheme_type).copied();
        }
        self
    }
    pub fn save_map_default(&self) -> anyhow::Result<()> {
        use anyhow::Context;
        use std::io::Write;
        let path = map_defaults_path().context("Cannot locate colour preferences")?;
        let mut maps = if path.exists() {
            read_map_defaults(&path)?
        } else {
            Default::default()
        };
        if let Some(map) = self.colormap {
            maps.insert(self.scheme_type, map);
        } else {
            maps.remove(&self.scheme_type);
        }
        let parent = path
            .parent()
            .context("Cannot locate colour preferences folder")?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(&serde_json::to_vec_pretty(&maps)?)?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    fn mapped(&self, value: f64) -> Option<Color> {
        self.colormap.map(|map| {
            let [r, g, b] = map.sample(value);
            Color::Rgb(r, g, b)
        })
    }

    fn chain_id_color(&self, id: &str) -> Color {
        if let Some(map) = self.colormap {
            let [r, g, b] = map.category(chain_index(id), self.chain_palette);
            Color::Rgb(r, g, b)
        } else {
            chain_palette_color(id, self.chain_palette)
        }
    }

    pub fn with_residue_colors(mut self, residue_colors: ResidueColorOverrides) -> Self {
        self.residue_colors = residue_colors;
        self
    }

    pub fn with_entity_colors(mut self, colors: crate::appearance::EntityColors) -> Self {
        self.entity_colors = colors;
        self
    }

    /// App owns this cache's immutable coordinate/topology lifetime. Standalone
    /// schemes without that owner always rebuild on prepare, as before.
    pub(crate) fn set_field_cache(&mut self, cache: Option<FieldCache>) {
        self.field = None;
        self.field_cache = cache;
    }
    pub fn prepare(&mut self, protein: &crate::model::protein::Protein) {
        self.field = (self.scheme_type == ColorSchemeType::Electrostatic).then(|| {
            let build = || std::sync::Arc::new(super::properties::Field::new(protein));
            self.field_cache
                .as_ref()
                .map_or_else(build, |cache| cache.get_or_init(build).clone())
        });
    }
    pub fn prepare_groups(
        &mut self,
        protein: &crate::model::protein::Protein,
        layers: &crate::layers::State,
    ) {
        self.groups = crate::group_materials::Index::new(protein, layers).map(std::sync::Arc::new);
    }
    pub fn group_material(
        &self,
        p: [f64; 3],
    ) -> Option<std::sync::Arc<crate::materials::Material>> {
        self.groups.as_ref().and_then(|g| g.material(p))
    }
    pub fn group_glow(&self) -> bool {
        self.groups.as_ref().is_some_and(|g| g.glow)
    }
    pub fn label(&self) -> &str {
        if matches!(
            self.scheme_type,
            ColorSchemeType::Sasa | ColorSchemeType::Rmsf
        ) {
            return self.computed.get(&self.scheme_type).map_or(
                if self.scheme_type == ColorSchemeType::Sasa {
                    "Accessibility · run / property sasa"
                } else {
                    "RMSF · run / property rmsf FIRST LAST STRIDE"
                },
                |data| data.label.as_str(),
            );
        }

        if self.scheme_type == ColorSchemeType::Electrostatic {
            if self.field.as_ref().is_some_and(|f| f.partial) {
                "Potential (partial charges)"
            } else {
                "Potential (formal approximation)"
            }
        } else {
            self.scheme_type.name()
        }
    }
    pub fn potential_color(&self, p: [f64; 3]) -> Option<[u8; 3]> {
        self.field.as_ref().map(|f| {
            let value = f.value(p) / 10.0;
            self.colormap.map_or_else(
                || super::properties::charge_rgb(value),
                |map| map.sample((value + 1.) * 0.5),
            )
        })
    }
    /// Get color for a residue based on current scheme
    pub fn residue_color(&self, residue: &Residue, chain: &Chain) -> Color {
        if let Some([red, green, blue]) = self.residue_colors.color_for(residue, chain) {
            return Color::Rgb(red, green, blue);
        }
        if let Some([r, g, b]) = self.entity_colors.chains.get(&chain.id) {
            return Color::Rgb(*r, *g, *b);
        }
        match self.scheme_type {
            ColorSchemeType::Structure => self.structure_color(residue),
            ColorSchemeType::Nucleotide => self
                .nucleotide_color(&residue.name)
                .unwrap_or_else(|| self.chain_color(chain)),
            ColorSchemeType::Chain => self.chain_color(chain),
            ColorSchemeType::Element => {
                let [r, g, b] = self
                    .entity_colors
                    .elements
                    .get("C")
                    .copied()
                    .unwrap_or_else(|| {
                        self.colormap
                            .map_or([144, 144, 144], |map| map.category(5, self.chain_palette))
                    });
                Color::Rgb(r, g, b)
            }
            ColorSchemeType::Sasa | ColorSchemeType::Rmsf => self.scalar_color(residue, chain),
            ColorSchemeType::BFactor => self.bfactor_color(residue),
            ColorSchemeType::Rainbow => self.rainbow_color(residue),
            ColorSchemeType::Interface => self.interface_color(residue, chain),
            ColorSchemeType::Plddt => self.plddt_residue_color(residue),
            ColorSchemeType::ResidueType => super::properties::residue_type(&residue.name)
                .map(|class| {
                    let [r, g, b] = self.colormap.map_or_else(
                        || super::properties::residue_type_rgb(class),
                        |map| map.category(class, self.chain_palette),
                    );
                    Color::Rgb(r, g, b)
                })
                .unwrap_or(Color::Rgb(160, 160, 160)),
            ColorSchemeType::Hydrophobicity => super::properties::hydrophobicity(&residue.name)
                .map(|value| {
                    self.mapped((value / 4.5 + 1.) * 0.5).unwrap_or_else(|| {
                        let [r, g, b] = super::properties::hydrophobic_rgb(value);
                        Color::Rgb(r, g, b)
                    })
                })
                .unwrap_or(Color::Rgb(160, 160, 160)),
            ColorSchemeType::ResidueCharge => {
                let value = super::properties::residue_charge(&residue.name);
                self.mapped((value + 1.) * 0.5).unwrap_or_else(|| {
                    let [r, g, b] = super::properties::charge_rgb(value);
                    Color::Rgb(r, g, b)
                })
            }
            ColorSchemeType::Electrostatic => {
                let p = residue
                    .atoms
                    .iter()
                    .find(|a| a.is_backbone)
                    .or_else(|| residue.atoms.first());
                let [r, g, b] = p
                    .and_then(|a| self.potential_color([a.x, a.y, a.z]))
                    .unwrap_or([160; 3]);
                Color::Rgb(r, g, b)
            }
        }
    }

    /// Get color for an individual atom, respecting the current scheme.
    pub fn atom_color(&self, atom: &Atom, residue: &Residue, chain: &Chain) -> Color {
        if self.entity_colors.chains.contains_key(&chain.id) {
            return self.residue_color(residue, chain);
        }
        if let Some([red, green, blue]) = self.residue_colors.color_for(residue, chain) {
            return Color::Rgb(red, green, blue);
        }
        match self.scheme_type {
            ColorSchemeType::Electrostatic => {
                let [r, g, b] = self
                    .potential_color([atom.x, atom.y, atom.z])
                    .unwrap_or([160; 3]);
                Color::Rgb(r, g, b)
            }
            ColorSchemeType::Element => self.palette_element_color(atom),
            _ => self.residue_color(residue, chain),
        }
    }

    /// Interface color scheme:
    /// - Focus chain (antibody): green tones
    ///   - Interface residues: bright green
    ///   - Non-interface: dim green
    /// - Other chains (antigen): orange tones
    ///   - Interface residues: bright orange
    ///   - Non-interface: dim gray-brown
    fn interface_color(&self, residue: &Residue, chain: &Chain) -> Color {
        let is_contact = self.interface_residues_by_id.contains(&(
            chain.id.clone(),
            residue.seq_num,
            residue.insertion_code.clone(),
        ));
        let is_focus = chain.id == self.focus_chain_id;

        match (is_focus, is_contact) {
            (true, true) => Color::Rgb(0, 255, 100), // Bright green — antibody interface
            (true, false) => Color::Rgb(40, 100, 60), // Dim green — antibody non-interface
            (false, true) => Color::Rgb(255, 165, 0), // Bright orange — antigen interface
            (false, false) => Color::Rgb(100, 80, 60), // Dim brown — antigen non-interface
        }
    }

    /// CPK-style element coloring
    pub fn element_color(atom: &Atom) -> Color {
        let [r, g, b] = crate::elements::default_rgb(&atom.element);
        Color::Rgb(r, g, b)
    }
    pub fn element_palette(&self) -> crate::elements::Palette {
        self.entity_colors.elements.clone()
    }
    pub fn with_element_palette(mut self, palette: crate::elements::Palette) -> Self {
        self.entity_colors.elements = palette;
        self
    }
    pub fn element_scheme(&self) -> Self {
        let mut scheme = self.clone();
        scheme.set_scheme_type(ColorSchemeType::Element);
        scheme
    }
    fn palette_element_color(&self, atom: &Atom) -> Color {
        if let Some(map) = self.colormap
            && !self
                .entity_colors
                .elements
                .keys()
                .any(|s| s.eq_ignore_ascii_case(&atom.element))
        {
            let index = crate::elements::ELEMENTS
                .iter()
                .position(|(s, _)| s.eq_ignore_ascii_case(&atom.element))
                .unwrap_or(118);
            let [r, g, b] = map.category(index, self.chain_palette);
            return Color::Rgb(r, g, b);
        }
        if self.entity_colors.elements.is_empty() {
            return Self::element_color(atom);
        }
        let [r, g, b] = crate::elements::rgb(&self.entity_colors.elements, &atom.element);
        Color::Rgb(r, g, b)
    }

    /// Get base color for a ligand based on current scheme.
    pub fn ligand_color(&self, ligand: &Ligand) -> Color {
        if let Some([r, g, b]) = self.entity_colors.ligand(ligand) {
            return Color::Rgb(r, g, b);
        }
        match self.scheme_type {
            ColorSchemeType::Nucleotide | ColorSchemeType::Structure => match ligand.ligand_type {
                LigandType::Ligand => Color::Rgb(255, 0, 255), // magenta for ligands
                LigandType::Ion | LigandType::NearbyIon => Color::Rgb(0, 255, 255), // cyan for ions
            },
            ColorSchemeType::Element => {
                let [r, g, b] = self
                    .entity_colors
                    .elements
                    .get("C")
                    .copied()
                    .unwrap_or_else(|| {
                        self.colormap
                            .map_or([144, 144, 144], |map| map.category(5, self.chain_palette))
                    });
                Color::Rgb(r, g, b)
            } // overridden per-atom
            ColorSchemeType::BFactor => {
                let avg_b = if ligand.atoms.is_empty() {
                    0.0
                } else {
                    ligand.atoms.iter().map(|a| a.b_factor).sum::<f64>() / ligand.atoms.len() as f64
                };
                let t = ((avg_b - 5.0) / 75.0).clamp(0.0, 1.0);
                if let Some(color) = self.mapped(t) {
                    return color;
                }
                let r = (t * 255.0) as u8;
                let b = ((1.0 - t) * 255.0) as u8;
                Color::Rgb(r, 0, b)
            }
            ColorSchemeType::Chain => self.chain_id_color(&if matches!(
                ligand.ligand_type,
                LigandType::Ion | LigandType::NearbyIon
            ) {
                format!(
                    "species:{}",
                    ligand
                        .atoms
                        .first()
                        .map(|a| a.element.to_ascii_uppercase())
                        .unwrap_or_else(|| ligand.name.clone())
                )
            } else {
                ligand.chain_id.clone()
            }),
            ColorSchemeType::Sasa
            | ColorSchemeType::Rmsf
            | ColorSchemeType::ResidueType
            | ColorSchemeType::Hydrophobicity
            | ColorSchemeType::ResidueCharge
            | ColorSchemeType::Electrostatic => Color::Rgb(160, 160, 160),
            ColorSchemeType::Rainbow => Color::Rgb(255, 0, 255),
            ColorSchemeType::Interface => Color::Rgb(255, 255, 255), // bright white to stand out
            // pLDDT mode: fall back to Structure-mode colors for ligands
            ColorSchemeType::Plddt => match ligand.ligand_type {
                LigandType::Ligand => Color::Rgb(255, 0, 255), // magenta for ligands
                LigandType::Ion | LigandType::NearbyIon => Color::Rgb(0, 255, 255), // cyan for ions
            },
        }
    }

    /// Get color for a specific atom within a ligand.
    pub fn ligand_atom_color(&self, atom: &Atom, ligand: &Ligand) -> Color {
        if let Some([r, g, b]) = self.entity_colors.ligand(ligand) {
            return Color::Rgb(r, g, b);
        }
        match self.scheme_type {
            ColorSchemeType::Electrostatic => {
                let [r, g, b] = self
                    .potential_color([atom.x, atom.y, atom.z])
                    .unwrap_or([160; 3]);
                Color::Rgb(r, g, b)
            }
            ColorSchemeType::Element => self.palette_element_color(atom),
            // pLDDT mode: fall back to Element-mode (CPK) colors for ligand atoms
            ColorSchemeType::Plddt => self.palette_element_color(atom),
            _ => self.ligand_color(ligand),
        }
    }

    fn nucleotide_color(&self, name: &str) -> Option<Color> {
        let native = nucleotide_base_color(name)?;
        Some(self.colormap.map_or(native, |map| {
            let index = ["A", "U", "G", "C", "I"]
                .iter()
                .position(|base| nucleotide_base_color(base) == Some(native))
                .unwrap_or(4);
            let [r, g, b] = map.category(index, self.chain_palette);
            Color::Rgb(r, g, b)
        }))
    }
    fn structure_color(&self, residue: &Residue) -> Color {
        if let Some(map) = self.colormap {
            let index = match residue.secondary_structure {
                SecondaryStructure::Helix => 0,
                SecondaryStructure::Sheet => 1,
                SecondaryStructure::Turn => 2,
                SecondaryStructure::Coil => 3,
            };
            let [r, g, b] = map.category(index, self.chain_palette);
            return Color::Rgb(r, g, b);
        }
        // Nucleotide residues get base-type coloring
        if let Some(color) = nucleotide_base_color(&residue.name) {
            return color;
        }

        match residue.secondary_structure {
            SecondaryStructure::Helix => Color::Rgb(255, 0, 128),
            SecondaryStructure::Sheet => Color::Rgb(255, 200, 0),
            SecondaryStructure::Turn => Color::Rgb(96, 128, 255),
            SecondaryStructure::Coil => Color::Rgb(0, 204, 0),
        }
    }

    fn chain_color(&self, chain: &Chain) -> Color {
        self.chain_id_color(&chain.id)
    }

    fn bfactor_color(&self, residue: &Residue) -> Color {
        let avg_b: f64 = if residue.atoms.is_empty() {
            0.0
        } else {
            residue.atoms.iter().map(|a| a.b_factor).sum::<f64>() / residue.atoms.len() as f64
        };
        let t = ((avg_b - 5.0) / 75.0).clamp(0.0, 1.0);
        if let Some(color) = self.mapped(t) {
            return color;
        }
        let r = (t * 255.0) as u8;
        let b = ((1.0 - t) * 255.0) as u8;
        Color::Rgb(r, 0, b)
    }

    fn rainbow_color(&self, residue: &Residue) -> Color {
        if self.total_residues == 0 {
            return Color::White;
        }
        let t = residue.seq_num as f64 / self.total_residues as f64;
        if let Some(color) = self.mapped(t) {
            return color;
        }
        let hue = (1.0 - t) * 300.0;
        let (r, g, b) = hsv_to_rgb(hue, 1.0, 1.0);
        Color::Rgb(r, g, b)
    }

    /// AlphaFold pLDDT confidence color for a raw B-factor value.
    ///
    /// Uses the standard AlphaFold color bands:
    /// - >= 90: dark blue  (very high confidence)
    /// - >= 70: light blue (confident)
    /// - >= 50: yellow     (low confidence)
    /// - <  50: orange     (very low confidence)
    pub fn plddt_color(b_factor: f64) -> Color {
        if b_factor >= 90.0 {
            Color::Rgb(0, 83, 214)
        } else if b_factor >= 70.0 {
            Color::Rgb(101, 203, 243)
        } else if b_factor >= 50.0 {
            Color::Rgb(255, 219, 19)
        } else {
            Color::Rgb(255, 125, 69)
        }
    }

    /// pLDDT color for a residue, using the average B-factor of its atoms.
    fn plddt_residue_color(&self, residue: &Residue) -> Color {
        let avg_b = if residue.atoms.is_empty() {
            0.0
        } else {
            residue.atoms.iter().map(|a| a.b_factor).sum::<f64>() / residue.atoms.len() as f64
        };
        self.mapped(avg_b / 100.0)
            .unwrap_or_else(|| Self::plddt_color(avg_b))
    }
}

/// Prefer the topology molecule number when present; otherwise use the full
/// identifier. The first-letter rule makes PROA and PROB indistinguishable.
fn chain_palette_color(id: &str, palette: usize) -> Color {
    // Wong (2011), crediting Okabe & Ito; black omitted for dark terminals.
    // https://doi.org/10.1038/nmeth.1618 (attribution correction 2023)
    let colors = [
        Color::Rgb(230, 159, 0),   // orange #E69F00
        Color::Rgb(86, 180, 233),  // sky blue #56B4E9
        Color::Rgb(0, 158, 115),   // bluish green #009E73
        Color::Rgb(240, 228, 66),  // yellow #F0E442
        Color::Rgb(0, 114, 178),   // blue #0072B2
        Color::Rgb(213, 94, 0),    // vermilion #D55E00
        Color::Rgb(204, 121, 167), // reddish purple #CC79A7
    ];
    let index = chain_index(id);
    colors[(index % colors.len() + palette % colors.len()) % colors.len()]
}

fn chain_index(id: &str) -> usize {
    id.rsplit_once(':')
        .and_then(|(_, n)| n.parse::<usize>().ok())
        .unwrap_or_else(|| {
            if id.len() == 1 && id.as_bytes()[0].is_ascii_alphabetic() {
                (id.as_bytes()[0].to_ascii_uppercase() - b'A') as usize
            } else {
                id.bytes()
                    .fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize))
            }
        })
}

/// Returns a base-type color for nucleotide residues, or `None` for non-nucleotides.
fn nucleotide_base_color(name: &str) -> Option<Color> {
    match name {
        // Okabe–Ito colours; T/U share a colour across DNA and RNA.
        "A" | "DA" | "AMP" => Some(Color::Rgb(230, 159, 0)), // orange
        "U" | "UMP" | "T" | "DT" => Some(Color::Rgb(86, 180, 233)), // sky blue
        "G" | "DG" | "GMP" => Some(Color::Rgb(0, 158, 115)), // bluish green
        "C" | "DC" | "CMP" => Some(Color::Rgb(204, 121, 167)), // reddish purple
        "I" | "DI" => Some(Color::Rgb(240, 228, 66)),        // yellow
        _ => None,
    }
}

/// Convert a ratatui `Color` to an `[u8; 3]` RGB triple.
///
/// Returns `[180, 180, 180]` (light gray) for non-RGB color variants.
pub fn color_to_rgb(color: Color) -> [u8; 3] {
    match color {
        Color::Rgb(r, g, b) => [r, g, b],
        _ => [180, 180, 180],
    }
}

/// Convert HSV to RGB (h: 0-360, s: 0-1, v: 0-1)
fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn property_maps_are_independent_and_preserve_standard_palettes() {
        let p = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let r = &p.chains[0].residues[0];
        let chain = &p.chains[0];
        let mut scheme =
            super::ColorScheme::new(super::ColorSchemeType::Hydrophobicity, p.residue_count());
        let standard = scheme.residue_color(r, chain);
        let map = crate::colours::Map::find("viridis").unwrap();
        scheme = scheme.with_colormap(Some(map));
        assert_ne!(standard, scheme.residue_color(r, chain));
        scheme.set_scheme_type(super::ColorSchemeType::Electrostatic);
        assert!(scheme.colormap().is_none());
        scheme.set_scheme_type(super::ColorSchemeType::Hydrophobicity);
        assert_eq!(scheme.colormap(), Some(map));
        let saved = serde_json::to_vec(&scheme).unwrap();
        let restored: super::ColorScheme = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.colormap(), Some(map));
        scheme = scheme.with_colormap(None);
        assert_eq!(standard, scheme.residue_color(r, chain));
    }
    use super::*;
    use crate::model::protein::{
        LigandType, MoleculeType, Protein, Residue, SecondaryStructure, is_nucleotide,
    };
    use crate::model::selection::{ResidueColorSpec, resolve_residue_colors};

    /// Build a minimal residue for testing color assignment.
    fn make_residue(name: &str, ss: SecondaryStructure) -> Residue {
        Residue {
            name: name.to_string(),
            seq_num: 1,
            insertion_code: None,
            atoms: vec![],
            secondary_structure: ss,
        }
    }

    #[test]
    fn vmd_residue_types_colour_whole_residues_and_atoms_and_keep_aliases_explicit() {
        let p = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let chain = &p.chains[0];
        let atom = &chain.residues[0].atoms[0];
        let mut scheme = ColorScheme::new(ColorSchemeType::ResidueType, p.residue_count());
        for (names, expected) in [
            ("ARG LYS HIS HIP HSP", Color::Rgb(0, 0, 255)),
            ("ASP GLU CYM", Color::Rgb(255, 0, 0)),
            (
                "ASN GLN GLY SER THR TYR HSD HSE HID HIE ASH GLH LYN",
                Color::Rgb(0, 255, 0),
            ),
            (
                "ALA CYS CYX ILE LEU MET MSE PHE PRO TRP VAL LYR",
                Color::Rgb(255, 255, 255),
            ),
            ("UNK HOH DA HEM", Color::Rgb(160, 160, 160)),
        ] {
            for name in names.split_whitespace() {
                let residue = make_residue(name, SecondaryStructure::Coil);
                assert_eq!(scheme.residue_color(&residue, chain), expected, "{name}");
                assert_eq!(scheme.atom_color(atom, &residue, chain), expected, "{name}");
            }
        }
        let residue = make_residue("ASP", SecondaryStructure::Helix);
        let map = crate::colours::Map::find("viridis").unwrap();
        scheme = scheme.with_colormap(Some(map));
        let mapped = scheme.residue_color(&residue, chain);
        assert_ne!(mapped, Color::Rgb(255, 0, 0));
        scheme.set_scheme_type(ColorSchemeType::Hydrophobicity);
        assert!(scheme.colormap().is_none());
        scheme.set_scheme_type(ColorSchemeType::ResidueType);
        assert_eq!(mapped, scheme.residue_color(&residue, chain));
        let restored: ColorScheme =
            serde_json::from_slice(&serde_json::to_vec(&scheme).unwrap()).unwrap();
        assert_eq!(mapped, restored.residue_color(&residue, chain));
        scheme = scheme.with_colormap(None);
        assert_eq!(scheme.residue_color(&residue, chain), Color::Rgb(255, 0, 0));
        let mut entities = crate::appearance::EntityColors::default();
        std::sync::Arc::make_mut(&mut entities.chains).insert(chain.id.clone(), [7, 8, 9]);
        scheme = scheme.with_entity_colors(entities);
        assert_eq!(scheme.residue_color(&residue, chain), Color::Rgb(7, 8, 9));
        assert_eq!(
            scheme.atom_color(atom, &residue, chain),
            Color::Rgb(7, 8, 9)
        );
    }

    // ---- is_nucleotide helper ----

    #[test]
    fn custom_element_colours_follow_schemes_with_entity_overrides_above_them() {
        let mut protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let chain = &protein.chains[0];
        let residue = &chain.residues[0];
        let atom = residue.atoms.iter().find(|a| a.element == "C").unwrap();
        let mut entities = crate::appearance::EntityColors::default();
        std::sync::Arc::make_mut(&mut entities.elements).insert("C".into(), [1, 2, 3]);
        let scheme = ColorScheme::new(ColorSchemeType::Element, protein.residue_count())
            .with_entity_colors(entities.clone());
        assert_eq!(scheme.atom_color(atom, residue, chain), Color::Rgb(1, 2, 3));
        let mut value = serde_json::to_value(&scheme).unwrap();
        let restored: ColorScheme = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(
            restored.atom_color(atom, residue, chain),
            Color::Rgb(1, 2, 3)
        );
        value["entity_colors"]
            .as_object_mut()
            .unwrap()
            .remove("elements");
        let old: ColorScheme = serde_json::from_value(value).unwrap();
        assert_eq!(
            old.atom_color(atom, residue, chain),
            Color::Rgb(144, 144, 144)
        );
        let mut inherited = scheme.clone();
        inherited.scheme_type = ColorSchemeType::Chain;
        assert_eq!(
            inherited.element_scheme().atom_color(atom, residue, chain),
            Color::Rgb(1, 2, 3)
        );
        std::sync::Arc::make_mut(&mut entities.chains).insert(chain.id.clone(), [9, 8, 7]);
        let override_scheme = scheme.with_entity_colors(entities);
        assert_eq!(
            override_scheme.atom_color(atom, residue, chain),
            Color::Rgb(9, 8, 7)
        );
        // Every ligand/ion atom uses the same palette, regardless of symbol case.
        if let Some(ligand) = protein.ligands.first_mut() {
            ligand.atoms[0].element = "c".into();
            assert_eq!(
                restored.ligand_atom_color(&ligand.atoms[0], ligand),
                Color::Rgb(1, 2, 3)
            );
        }
    }
    #[test]
    fn multichar_chain_ids_and_palette_choices_remain_distinct() {
        assert_eq!(chain_palette_color("PROA:0", 0), Color::Rgb(230, 159, 0));
        assert_eq!(chain_palette_color("PROB:1", 0), Color::Rgb(86, 180, 233));
        assert_ne!(
            chain_palette_color("PROA", 0),
            chain_palette_color("PROB", 0)
        );
        for palette in 0..8 {
            assert_ne!(
                chain_palette_color("PROA:0", palette),
                chain_palette_color("PROB:1", palette)
            );
        }
        assert_ne!(
            chain_palette_color("PROA:0", 0),
            chain_palette_color("PROA:0", 1)
        );
    }

    #[test]
    fn is_nucleotide_rna_bases() {
        for name in &["A", "U", "G", "C"] {
            assert!(
                is_nucleotide(name),
                "{name} should be recognized as nucleotide"
            );
        }
    }

    #[test]
    fn is_nucleotide_dna_bases() {
        for name in &["DA", "DT", "DG", "DC"] {
            assert!(
                is_nucleotide(name),
                "{name} should be recognized as nucleotide"
            );
        }
    }

    #[test]
    fn is_nucleotide_modified_forms() {
        for name in &["AMP", "UMP", "GMP", "CMP"] {
            assert!(
                is_nucleotide(name),
                "{name} should be recognized as nucleotide"
            );
        }
    }

    #[test]
    fn is_nucleotide_rejects_amino_acids() {
        for name in &["ALA", "GLY", "CYS", "THR", "TRP", "LEU"] {
            assert!(
                !is_nucleotide(name),
                "{name} should NOT be recognized as nucleotide"
            );
        }
    }

    // ---- structure_color: nucleotide residues ----

    #[test]
    fn structure_color_adenine_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(230, 159, 0);

        for name in &["A", "DA", "AMP"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Adenine variant {name}"
            );
        }
    }

    #[test]
    fn structure_color_uracil_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(86, 180, 233);

        for name in &["U", "UMP"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Uracil variant {name}"
            );
        }
    }

    #[test]
    fn structure_color_thymine_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(86, 180, 233);

        for name in &["T", "DT"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Thymine variant {name}"
            );
        }
    }

    #[test]
    fn structure_color_guanine_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(0, 158, 115);

        for name in &["G", "DG", "GMP"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Guanine variant {name}"
            );
        }
    }

    #[test]
    fn structure_color_cytosine_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(204, 121, 167);

        for name in &["C", "DC", "CMP"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Cytosine variant {name}"
            );
        }
    }

    #[test]
    fn structure_color_inosine_variants() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let expected = Color::Rgb(240, 228, 66);

        for name in &["I", "DI"] {
            let r = make_residue(name, SecondaryStructure::Coil);
            assert_eq!(
                scheme.structure_color(&r),
                expected,
                "Inosine variant {name}"
            );
        }
    }

    #[test]
    fn is_nucleotide_inosine() {
        assert!(is_nucleotide("I"), "I should be recognized as nucleotide");
        assert!(is_nucleotide("DI"), "DI should be recognized as nucleotide");
    }

    // ---- structure_color: protein residues still get secondary-structure colors ----

    #[test]
    fn structure_color_protein_helix() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let r = make_residue("ALA", SecondaryStructure::Helix);
        assert_eq!(scheme.structure_color(&r), Color::Rgb(255, 0, 128));
    }

    #[test]
    fn structure_color_protein_sheet() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let r = make_residue("GLY", SecondaryStructure::Sheet);
        assert_eq!(scheme.structure_color(&r), Color::Rgb(255, 200, 0));
    }

    #[test]
    fn structure_color_protein_turn() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let r = make_residue("CYS", SecondaryStructure::Turn);
        assert_eq!(scheme.structure_color(&r), Color::Rgb(96, 128, 255));
    }

    #[test]
    fn structure_color_protein_coil() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let r = make_residue("LEU", SecondaryStructure::Coil);
        assert_eq!(scheme.structure_color(&r), Color::Rgb(0, 204, 0));
    }

    // ---- ligand coloring ----

    #[test]
    fn ligand_color_structure_magenta() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let ligand = crate::model::protein::Ligand {
            name: "HEM".to_string(),
            chain_id: "A".to_string(),
            seq_num: 1,
            atoms: vec![],
            ligand_type: LigandType::Ligand,
            bonds: None,
        };
        assert_eq!(scheme.ligand_color(&ligand), Color::Rgb(255, 0, 255));
    }

    #[test]
    fn ligand_color_ion_cyan() {
        let scheme = ColorScheme::new(ColorSchemeType::Structure, 100);
        let ligand = crate::model::protein::Ligand {
            name: "ZN".to_string(),
            chain_id: "A".to_string(),
            seq_num: 1,
            atoms: vec![],
            ligand_type: LigandType::Ion,
            bonds: None,
        };
        assert_eq!(scheme.ligand_color(&ligand), Color::Rgb(0, 255, 255));
    }

    #[test]
    fn ligand_atom_color_element_mode() {
        let scheme = ColorScheme::new(ColorSchemeType::Element, 100);
        let atom = Atom {
            name: "FE".to_string(),
            element: "Fe".to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            b_factor: 0.0,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        };
        let ligand = crate::model::protein::Ligand {
            name: "HEM".to_string(),
            chain_id: "A".to_string(),
            seq_num: 1,
            atoms: vec![],
            ligand_type: LigandType::Ligand,
            bonds: None,
        };
        // In Element mode, should use element-based CPK color for Fe
        assert_eq!(
            scheme.ligand_atom_color(&atom, &ligand),
            Color::Rgb(224, 102, 51)
        );
    }

    #[test]
    fn element_color_zinc() {
        let atom = Atom {
            name: "ZN".to_string(),
            element: "Zn".to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            b_factor: 0.0,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        };
        assert_eq!(ColorScheme::element_color(&atom), Color::Rgb(125, 128, 176));
    }

    #[test]
    fn element_color_magnesium() {
        let atom = Atom {
            name: "MG".to_string(),
            element: "Mg".to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            b_factor: 0.0,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        };
        assert_eq!(ColorScheme::element_color(&atom), Color::Rgb(0, 180, 0));
    }

    // ---- pLDDT coloring ----

    #[test]
    fn test_plddt_color_bands() {
        // Very high confidence (>= 90): dark blue
        assert_eq!(ColorScheme::plddt_color(90.0), Color::Rgb(0, 83, 214));
        assert_eq!(ColorScheme::plddt_color(95.0), Color::Rgb(0, 83, 214));
        assert_eq!(ColorScheme::plddt_color(100.0), Color::Rgb(0, 83, 214));

        // Confident (>= 70, < 90): light blue
        assert_eq!(ColorScheme::plddt_color(70.0), Color::Rgb(101, 203, 243));
        assert_eq!(ColorScheme::plddt_color(80.0), Color::Rgb(101, 203, 243));
        assert_eq!(ColorScheme::plddt_color(89.9), Color::Rgb(101, 203, 243));

        // Low confidence (>= 50, < 70): yellow
        assert_eq!(ColorScheme::plddt_color(50.0), Color::Rgb(255, 219, 19));
        assert_eq!(ColorScheme::plddt_color(60.0), Color::Rgb(255, 219, 19));
        assert_eq!(ColorScheme::plddt_color(69.9), Color::Rgb(255, 219, 19));

        // Very low confidence (< 50): orange
        assert_eq!(ColorScheme::plddt_color(49.9), Color::Rgb(255, 125, 69));
        assert_eq!(ColorScheme::plddt_color(30.0), Color::Rgb(255, 125, 69));
        assert_eq!(ColorScheme::plddt_color(0.0), Color::Rgb(255, 125, 69));
    }

    #[test]
    fn test_plddt_next_cycling() {
        for pl in [false, true] {
            assert_eq!(
                ColorSchemeType::Hydrophobicity.next(pl),
                ColorSchemeType::ResidueType
            );
            assert_eq!(
                ColorSchemeType::ResidueType.next(pl),
                ColorSchemeType::ResidueCharge
            );
            assert_eq!(
                ColorSchemeType::ResidueCharge.next(pl),
                ColorSchemeType::Electrostatic
            );
            assert_eq!(
                ColorSchemeType::Electrostatic.next(pl),
                ColorSchemeType::Nucleotide
            );
            assert_eq!(ColorSchemeType::Nucleotide.next(pl), ColorSchemeType::Sasa);
        }

        // pLDDT follows Rainbow when confidence data are available.
        assert_eq!(
            ColorSchemeType::Structure.next(true),
            ColorSchemeType::Element
        );
        assert_eq!(ColorSchemeType::Element.next(true), ColorSchemeType::Chain);
        assert_eq!(ColorSchemeType::Chain.next(true), ColorSchemeType::BFactor);
        assert_eq!(
            ColorSchemeType::BFactor.next(true),
            ColorSchemeType::Rainbow
        );
        assert_eq!(ColorSchemeType::Rainbow.next(true), ColorSchemeType::Plddt);
        assert_eq!(
            ColorSchemeType::Plddt.next(true),
            ColorSchemeType::Hydrophobicity
        );

        // Without pLDDT: Structure -> Element -> Chain -> BFactor -> Rainbow -> Structure
        assert_eq!(
            ColorSchemeType::Structure.next(false),
            ColorSchemeType::Element
        );
        assert_eq!(ColorSchemeType::Element.next(false), ColorSchemeType::Chain);
        assert_eq!(ColorSchemeType::Chain.next(false), ColorSchemeType::BFactor);
        assert_eq!(
            ColorSchemeType::BFactor.next(false),
            ColorSchemeType::Rainbow
        );
        assert_eq!(
            ColorSchemeType::Rainbow.next(false),
            ColorSchemeType::Hydrophobicity
        );

        // Interface always cycles to Structure regardless of pLDDT flag
        assert_eq!(
            ColorSchemeType::Interface.next(true),
            ColorSchemeType::Structure
        );
        assert_eq!(
            ColorSchemeType::Interface.next(false),
            ColorSchemeType::Structure
        );
    }

    #[test]
    fn test_plddt_ligand_fallback() {
        let scheme = ColorScheme::new(ColorSchemeType::Plddt, 100);

        // Ligands should fall back to Structure-mode colors (magenta)
        let ligand = crate::model::protein::Ligand {
            name: "HEM".to_string(),
            chain_id: "A".to_string(),
            seq_num: 1,
            atoms: vec![],
            ligand_type: LigandType::Ligand,
            bonds: None,
        };
        assert_eq!(scheme.ligand_color(&ligand), Color::Rgb(255, 0, 255));

        // Ions should fall back to Structure-mode colors (cyan)
        let ion = crate::model::protein::Ligand {
            name: "ZN".to_string(),
            chain_id: "A".to_string(),
            seq_num: 1,
            atoms: vec![],
            ligand_type: LigandType::Ion,
            bonds: None,
        };
        assert_eq!(scheme.ligand_color(&ion), Color::Rgb(0, 255, 255));

        // Ligand atoms should fall back to Element-mode (CPK) colors
        let fe_atom = Atom {
            name: "FE".to_string(),
            element: "Fe".to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            b_factor: 0.0,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        };
        assert_eq!(
            scheme.ligand_atom_color(&fe_atom, &ligand),
            Color::Rgb(224, 102, 51)
        );
    }

    #[test]
    fn exact_residue_color_overrides_every_polymer_scheme_and_element_atoms() {
        let selected = make_residue("ALA", SecondaryStructure::Helix);
        let unselected = Residue {
            name: "GLY".to_string(),
            seq_num: 2,
            insertion_code: None,
            atoms: vec![],
            secondary_structure: SecondaryStructure::Sheet,
        };
        let chain = Chain {
            id: "A".to_string(),
            residues: vec![selected, unselected],
            molecule_type: MoleculeType::Protein,
        };
        let protein = Protein {
            name: "colors".to_string(),
            chains: vec![chain],
            ligands: vec![],
        };
        let spec = ResidueColorSpec::new("A", 1, None, [12, 34, 56]).unwrap();
        let overrides = resolve_residue_colors(&protein, &[spec]).unwrap();
        let atom = Atom {
            name: "CA".to_string(),
            element: "C".to_string(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            b_factor: 80.0,
            charge: None,
            is_backbone: true,
            is_hetero: false,
        };

        for scheme_type in [
            ColorSchemeType::Structure,
            ColorSchemeType::Chain,
            ColorSchemeType::Element,
            ColorSchemeType::BFactor,
            ColorSchemeType::Rainbow,
            ColorSchemeType::Interface,
            ColorSchemeType::Plddt,
        ] {
            let scheme = ColorScheme::new(scheme_type, 2).with_residue_colors(overrides.clone());
            assert_eq!(
                scheme.residue_color(&protein.chains[0].residues[0], &protein.chains[0]),
                Color::Rgb(12, 34, 56)
            );
            assert_eq!(
                scheme.atom_color(&atom, &protein.chains[0].residues[0], &protein.chains[0]),
                Color::Rgb(12, 34, 56)
            );
        }

        let scheme = ColorScheme::new(ColorSchemeType::Structure, 2).with_residue_colors(overrides);
        assert_eq!(
            scheme.residue_color(&protein.chains[0].residues[1], &protein.chains[0]),
            Color::Rgb(255, 200, 0)
        );
    }
}

#[cfg(test)]
mod wong_tests {
    use super::*;
    #[test]
    fn seven_wong_colours_remain_distinct_in_ansi256() {
        let colours: HashSet<_> = (0..7)
            .map(|i| crate::ui::palette::ansi256(chain_palette_color(&format!("chain:{i}"), 0)))
            .collect();
        assert_eq!(colours.len(), 7);
        assert_eq!(
            chain_palette_color("chain:0", 7),
            chain_palette_color("chain:0", 0)
        );
    }
}
