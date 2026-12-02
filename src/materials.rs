//! Small Blinn–Phong material library, independent of entity colours and geometry.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub ambient: f64,
    pub diffuse: f64,
    pub specular: f64,
    pub shininess: f64,
    pub opacity: f64,
    #[serde(default)]
    pub glow: f64,
}
impl Material {
    pub const MATTE: Self = Self {
        ambient: 0.5,
        diffuse: 0.5,
        specular: 0.0,
        shininess: 32.0,
        opacity: 1.0,
        glow: 0.0,
    };
    pub fn unlit(self) -> Self {
        Self {
            ambient: 1.0,
            diffuse: 0.0,
            specular: 0.0,
            ..self
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [
                self.ambient,
                self.diffuse,
                self.specular,
                self.opacity,
                self.glow
            ]
            .iter()
            .all(|x| x.is_finite() && (0.0..=1.0).contains(x))
                && self.shininess.is_finite()
                && (1.0..=256.0).contains(&self.shininess),
            "Material strengths must be 0..1; shininess must be 1..256"
        );
        Ok(())
    }
    pub fn values(&self) -> [f64; 6] {
        [
            self.ambient,
            self.diffuse,
            self.specular,
            self.shininess,
            self.opacity,
            self.glow,
        ]
    }
    pub fn set(&mut self, index: usize, value: f64) -> Result<()> {
        let mut next = *self;
        match index {
            0 => next.ambient = value,
            1 => next.diffuse = value,
            2 => next.specular = value,
            3 => next.shininess = value,
            4 => next.opacity = value,
            5 => next.glow = value,
            _ => unreachable!(),
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn shader(&self) -> Shader {
        let light = crate::render::framebuffer::default_light_dir();
        let light = [light[0], light[1], -light[2]];
        let half = [light[0], light[1], light[2] - 1.0];
        let length = half.iter().map(|v| v * v).sum::<f64>().sqrt();
        Shader {
            material: *self,
            light,
            half: half.map(|v| v / length),
        }
    }
    pub fn shade(&self, color: [u8; 3], normal: [f64; 3], two_sided: bool) -> [u8; 3] {
        self.shader().shade(color, normal, two_sided)
    }
}
/// Prepared once per primitive/frame; no light normalization per covered pixel.
pub struct Shader {
    material: Material,
    light: [f64; 3],
    half: [f64; 3],
}
impl Shader {
    #[inline]
    pub fn shade(&self, color: [u8; 3], mut normal: [f64; 3], two_sided: bool) -> [u8; 3] {
        if two_sided && normal[2] > 0.0 {
            normal = normal.map(|v| -v);
        }
        let dot = |other: [f64; 3]| {
            normal
                .iter()
                .zip(other)
                .map(|(a, b)| a * b)
                .sum::<f64>()
                .max(0.0)
        };
        let intensity = self.material.ambient + self.material.diffuse * dot(self.light);
        // Lift shaded midtones without clipping the base colour or flattening normals.
        let intensity = if intensity < 1.0 {
            intensity.sqrt()
        } else {
            intensity
        };
        let specular = if self.material.specular > 0.0 {
            dot(self.half).powf(self.material.shininess) * self.material.specular
        } else {
            0.0
        };
        color.map(|c| {
            let shaded = (f64::from(c) * intensity + 255.0 * specular).clamp(0.0, 255.0);
            (shaded + (255.0 - shaded) * self.material.glow * 0.18).clamp(0.0, 255.0) as u8
        })
    }
}
impl Default for Material {
    fn default() -> Self {
        Self::MATTE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Materials {
    pub protein: Material,
    pub ligands: Material,
    pub ions: Material,
    pub surface: Material,
}
impl Materials {
    pub fn get(&self, target: usize) -> Material {
        match target {
            0 => self.protein,
            1 => self.ligands,
            2 => self.ions,
            3 => self.surface,
            _ => unreachable!(),
        }
    }
    pub fn set(&mut self, target: usize, material: Material) {
        match target {
            0 => self.protein = material,
            1 => self.ligands = material,
            2 => self.ions = material,
            3 => self.surface = material,
            _ => unreachable!(),
        }
    }
    pub fn key(&self) -> [u64; 24] {
        let mut key = [0; 24];
        for target in 0..4 {
            for (i, value) in self.get(target).values().iter().enumerate() {
                key[target * 6 + i] = value.to_bits();
            }
        }
        key
    }
}
impl Default for Materials {
    fn default() -> Self {
        Self {
            protein: Material::MATTE,
            ligands: Material::MATTE,
            ions: Material::MATTE,
            surface: Material::MATTE,
        }
    }
}
pub fn presets() -> Vec<(String, Material)> {
    vec![
        ("Matte".into(), Material::MATTE),
        (
            "Translucent matte".into(),
            Material {
                opacity: 0.35,
                ..Material::MATTE
            },
        ),
        (
            "Soft matte".into(),
            Material {
                ambient: 0.8,
                diffuse: 0.2,
                ..Material::MATTE
            },
        ),
        (
            "Satin".into(),
            Material {
                ambient: 0.45,
                diffuse: 0.55,
                specular: 0.08,
                shininess: 24.0,
                opacity: 1.0,
                glow: 0.0,
            },
        ),
        (
            "Glossy".into(),
            Material {
                ambient: 0.3,
                diffuse: 0.7,
                specular: 0.35,
                shininess: 96.0,
                opacity: 1.0,
                glow: 0.0,
            },
        ),
        (
            "Neon".into(),
            Material {
                ambient: 0.65,
                diffuse: 0.35,
                glow: 0.7,
                ..Material::MATTE
            },
        ),
        (
            "Unlit".into(),
            Material {
                ambient: 1.0,
                diffuse: 0.0,
                ..Material::MATTE
            },
        ),
    ]
}
pub fn config_path() -> PathBuf {
    crate::branding::directory("XDG_CONFIG_HOME", ".config").join("materials.json")
}
pub fn default_scale() -> f64 {
    1.0
}
pub fn default_bond_scale() -> f64 {
    0.8
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    version: u32,
    pub active: Materials,
    pub selected: [String; 4],
    pub helix_width: f64,
    pub sheet_width: f64,
    pub surface_spacing: f64,
    #[serde(default = "crate::materials::default_scale")]
    pub ion_radius_scale: f64,
    #[serde(default = "crate::materials::default_scale")]
    pub ligand_radius_scale: f64,
    #[serde(default = "default_bond_scale")]
    pub bond_scale: f64,
    #[serde(default = "default_scale")]
    pub tube_radius_scale: f64,
    #[serde(default)]
    pub silhouette: crate::render::silhouette::Silhouette,
    #[serde(default)]
    pub flat_colours: bool,
    #[serde(default = "crate::materials::default_scale")]
    pub brightness: f64,
    #[serde(default)]
    pub axes: crate::render::axes::Axes,
    pub custom: BTreeMap<String, Material>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 1,
            active: Materials::default(),
            selected: [
                "Matte".into(),
                "Matte".into(),
                "Matte".into(),
                "Matte".into(),
            ],
            helix_width: 1.0,
            sheet_width: 1.0,
            surface_spacing: 2.0,
            ion_radius_scale: 1.0,
            ligand_radius_scale: 1.0,
            bond_scale: 0.8,
            tube_radius_scale: 1.0,
            silhouette: Default::default(),
            flat_colours: false,
            brightness: 1.0,
            axes: Default::default(),
            custom: BTreeMap::new(),
        }
    }
}
impl Library {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        ensure!(
            std::fs::metadata(path)?.len() <= 1_048_576,
            "Material library exceeds 1 MiB"
        );
        let library: Self = serde_json::from_slice(&std::fs::read(path)?)
            .with_context(|| format!("Read material library {}", path.display()))?;
        library.validate()?;
        Ok(library)
    }
    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "Unsupported material library version");
        ensure!(
            [self.helix_width, self.sheet_width]
                .iter()
                .all(|v| v.is_finite() && (0.1..=3.0).contains(v))
                && self.surface_spacing.is_finite()
                && (0.75..=4.0).contains(&self.surface_spacing),
            "Widths must be 0.1..3; surface spacing 0.75..4 Å"
        );
        ensure!(
            [self.ion_radius_scale, self.ligand_radius_scale]
                .iter()
                .all(|v| v.is_finite() && (0.1..=5.0).contains(v))
                && self.bond_scale.is_finite()
                && (0.1..=3.0).contains(&self.bond_scale),
            "Atom radii must be 0.1..5; bond width 0.1..3"
        );
        ensure!(
            (0.1..=5.0).contains(&self.tube_radius_scale),
            "Tube radius must be 0.1..5"
        );
        ensure!(
            (0.25..=3.0).contains(&self.brightness),
            "Brightness must be 0.25..3"
        );
        self.silhouette.validate()?;
        ensure!(self.custom.len() <= 128, "At most 128 custom materials");
        for target in 0..4 {
            self.active.get(target).validate()?;
        }
        for (name, material) in &self.custom {
            Self::validate_name(name)?;
            material.validate()?;
        }
        ensure!(
            self.selected
                .iter()
                .all(|n| n.len() <= 256 && !n.chars().any(char::is_control)),
            "Invalid selected material label"
        );
        Ok(())
    }
    fn validate_name(name: &str) -> Result<()> {
        ensure!(
            !name.trim().is_empty() && name.len() <= 128 && !name.chars().any(char::is_control),
            "Use a material name of 1..128 bytes without control characters"
        );
        ensure!(
            !presets().iter().any(|(n, _)| n == name),
            "Choose a new name; built-in presets are preserved"
        );
        Ok(())
    }
    pub fn sync_options(&mut self, o: crate::render::hd::RenderOptions) {
        self.active = o.materials;
        self.helix_width = o.helix_width;
        self.sheet_width = o.sheet_width;
        self.surface_spacing = o.surface_spacing;
        self.ion_radius_scale = o.ion_radius_scale;
        self.ligand_radius_scale = o.ligand_radius_scale;
        self.bond_scale = o.bond_scale;
        self.tube_radius_scale = o.tube_radius_scale;
        self.silhouette = o.silhouette;
        self.flat_colours = o.flat_colours;
        self.brightness = o.brightness;
        self.axes = o.axes;
    }
    pub fn choices(&self) -> Vec<(String, Material)> {
        let mut items = presets();
        items.extend(self.custom.iter().map(|(n, m)| (n.clone(), *m)));
        items
    }
    pub fn copy(&mut self, name: &str, material: Material) -> Result<()> {
        Self::validate_name(name)?;
        material.validate()?;
        ensure!(
            !self.custom.contains_key(name),
            "That material name already exists"
        );
        ensure!(self.custom.len() < 128, "At most 128 custom materials");
        self.custom.insert(name.into(), material);
        Ok(())
    }
    pub fn update(&mut self, name: &str, material: Material) -> Result<()> {
        material.validate()?;
        ensure!(
            self.custom.contains_key(name),
            "Choose a custom material or duplicate a preset first"
        );
        self.custom.insert(name.into(), material);
        for target in 0..4 {
            if self.selected[target] == name {
                self.active.set(target, material);
            }
        }
        Ok(())
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let parent = path
            .parent()
            .context("Material library has no parent directory")?;
        std::fs::create_dir_all(parent)?;
        let file = tempfile::NamedTempFile::new_in(parent)?;
        std::fs::write(file.path(), serde_json::to_vec_pretty(self)?)?;
        file.as_file().sync_all()?;
        file.persist(path)
            .map_err(|e| e.error)
            .context("Save material library")?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn shaded_colours_keep_visibility_without_changing_unlit_colours() {
        let colour = [230, 159, 0];
        let dark_face = super::Material::MATTE.shade(colour, [0.0, -1.0, 0.0], false);
        assert!(dark_face[0] >= 160 && dark_face[1] >= 110);
        assert_eq!(dark_face[2], 0);
        assert_eq!(
            super::Material::MATTE
                .unlit()
                .shade(colour, [0.0, -1.0, 0.0], false),
            colour
        );
        assert_eq!(
            super::Material::MATTE.shade([0; 3], [0.0, -1.0, 0.0], false),
            [0; 3]
        );
    }
    #[test]
    fn display_brightness_is_optional_bounded_and_persistent() {
        let path = tempfile::tempdir().unwrap();
        let path = path.path().join("materials.json");
        let mut library = Library {
            brightness: 1.75,
            ..Library::default()
        };
        library.save(&path).unwrap();
        assert_eq!(Library::load(&path).unwrap().brightness, 1.75);
        let mut old = serde_json::to_value(&library).unwrap();
        old.as_object_mut().unwrap().remove("brightness");
        assert_eq!(
            serde_json::from_value::<Library>(old).unwrap().brightness,
            1.0
        );
        for value in [0.0, 3.1, f64::NAN, f64::INFINITY] {
            library.brightness = value;
            assert!(library.validate().is_err());
        }
    }

    use super::*;
    #[test]
    fn glow_is_optional_validated_and_persistent() {
        let mut material = Material::MATTE;
        let mut old = serde_json::to_value(material).unwrap();
        old.as_object_mut().unwrap().remove("glow");
        assert_eq!(serde_json::from_value::<Material>(old).unwrap().glow, 0.);
        assert!(material.set(5, 1.1).is_err());
        assert_eq!(material.glow, 0.);
        material.set(5, 0.7).unwrap();
        let mut library = Library::default();
        library.active.ions = material;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("materials.json");
        library.save(&path).unwrap();
        assert_eq!(Library::load(&path).unwrap().active.ions.glow, 0.7);
        assert_ne!(library.active.key(), Materials::default().key());
    }

    #[test]
    fn size_settings_persist_and_old_libraries_keep_existing_sizes() {
        let mut library = Library {
            ion_radius_scale: 2.5,
            ligand_radius_scale: 1.4,
            bond_scale: 1.2,
            ..Default::default()
        };
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("materials.json");
        library.save(&path).unwrap();
        let restored = Library::load(&path).unwrap();
        assert_eq!(restored.ion_radius_scale, 2.5);
        assert_eq!(restored.ligand_radius_scale, 1.4);
        assert_eq!(restored.bond_scale, 1.2);
        let mut legacy = serde_json::to_value(&library).unwrap();
        for name in ["ion_radius_scale", "ligand_radius_scale", "bond_scale"] {
            legacy.as_object_mut().unwrap().remove(name);
        }
        std::fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let restored = Library::load(&path).unwrap();
        assert_eq!(restored.ion_radius_scale, 1.0);
        assert_eq!(restored.ligand_radius_scale, 1.0);
        assert_eq!(restored.bond_scale, 0.8);
        library.ion_radius_scale = f64::NAN;
        assert!(library.validate().is_err());
    }
    #[test]
    fn matte_has_no_highlight_and_custom_copies_do_not_mutate_presets() {
        assert_eq!(Material::default().specular, 0.0);
        assert_eq!(
            Material::MATTE.shade([0, 0, 0], [0.0, 0.0, -1.0], false),
            [0, 0, 0]
        );
        let mut library = Library::default();
        let mut custom = presets()
            .into_iter()
            .find(|(n, _)| n == "Glossy")
            .unwrap()
            .1;
        custom.specular = 0.15;
        library.copy("My satin", custom).unwrap();
        assert_eq!(
            presets()
                .into_iter()
                .find(|(n, _)| n == "Glossy")
                .unwrap()
                .1
                .specular,
            0.35
        );
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("materials.json");
        library.active.ions = custom;
        library.selected[2] = "My satin".into();
        library.save(&path).unwrap();
        let loaded = Library::load(&path).unwrap();
        assert_eq!(loaded.custom["My satin"], custom);
        assert_eq!(loaded.active.ions, custom);
        assert!(library.copy("Matte", custom).is_err());
        assert!(library.copy("My satin", custom).is_err());
        for value in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            assert!(custom.set(2, value).is_err());
        }
    }
}
