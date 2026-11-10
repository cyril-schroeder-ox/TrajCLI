//! Materials are selection masks, not duplicate geometry. Later assignments win.
use crate::{layers::State, materials::Material, model::protein::Protein};
use std::sync::Arc;
#[derive(Debug)]
struct Node {
    p: [f64; 3],
    material: Option<Arc<Material>>,
    axis: usize,
    left: Option<Box<Node>>,
    right: Option<Box<Node>>,
}
type Site = ([f64; 3], Option<Arc<Material>>);
impl Node {
    fn build(mut sites: Vec<Site>, depth: usize) -> Option<Box<Self>> {
        if sites.is_empty() {
            return None;
        }
        let axis = depth % 3;
        let mid = sites.len() / 2;
        sites.select_nth_unstable_by(mid, |a, b| a.0[axis].total_cmp(&b.0[axis]));
        let right = sites.split_off(mid + 1);
        let (p, material) = sites.pop().unwrap();
        Some(Box::new(Self {
            p,
            material,
            axis,
            left: Self::build(sites, depth + 1),
            right: Self::build(right, depth + 1),
        }))
    }
    fn nearest<'a>(&'a self, p: [f64; 3], best: &mut (f64, Option<&'a Arc<Material>>)) {
        let d: f64 = (0..3).map(|i| (self.p[i] - p[i]).powi(2)).sum();
        if d < best.0 {
            *best = (d, self.material.as_ref());
        }
        let delta = p[self.axis] - self.p[self.axis];
        let (near, far) = if delta < 0. {
            (&self.left, &self.right)
        } else {
            (&self.right, &self.left)
        };
        if let Some(n) = near {
            n.nearest(p, best);
        }
        if delta * delta <= best.0
            && let Some(n) = far
        {
            n.nearest(p, best);
        }
    }
}
#[derive(Debug)]
pub struct Index {
    root: Option<Box<Node>>,
    pub glow: bool,
}
impl Index {
    pub fn new(protein: &Protein, state: &State) -> Option<Self> {
        if !state.items.iter().any(|l| l.material_only && l.visible) {
            return None;
        }
        let atoms: Vec<_> = protein
            .chains
            .iter()
            .flat_map(|c| &c.residues)
            .flat_map(|r| &r.atoms)
            .chain(protein.ligands.iter().flat_map(|l| &l.atoms))
            .collect();
        let mut materials = vec![None; atoms.len()];
        let mut glow = false;
        for layer in state.items.iter().filter(|l| l.material_only && l.visible) {
            let material = Arc::new(layer.material);
            glow |= material.glow > 0.;
            if let Some(mask) = state.masks.iter().find(|m| m.id == layer.id) {
                for &i in &mask.indices {
                    if let Some(m) = materials.get_mut(i) {
                        *m = Some(material.clone());
                    }
                }
            }
        }
        let sites = atoms
            .into_iter()
            .zip(materials)
            .filter_map(|(a, m)| {
                let p = [a.x, a.y, a.z];
                p.iter().all(|v| v.is_finite()).then_some((p, m))
            })
            .collect();
        Some(Self {
            root: Node::build(sites, 0),
            glow,
        })
    }
    pub fn material(&self, p: [f64; 3]) -> Option<Arc<Material>> {
        let mut best = (f64::INFINITY, None);
        self.root.as_ref()?.nearest(p, &mut best);
        best.1.cloned()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assignments_do_not_spill_to_unassigned_atoms_or_create_geometry() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let material = Material {
            glow: 0.7,
            ..Material::MATTE
        };
        let mut layer = crate::layers::Layer {
            inherit_material: false,
            colour_scheme: None,
            id: 1,
            name: "first".into(),
            expression: "all".into(),
            style: crate::layers::Style::Cartoon,
            additional_representations: Vec::new(),
            material,
            colour: None,
            element_colours: false,
            visible: true,
            material_only: true,
            selection_group: None,
            radius_scale: 1.,
            bond_scale: None,
        };
        let count = protein.chains[0].residues[0].atoms.len();
        let mut state = State::default();
        state.items.push(layer.clone());
        state.masks.push(crate::layers::Mask {
            id: 1,
            indices: (0..count).collect(),
        });
        let index = Index::new(&protein, &state).unwrap();
        assert!(index.glow);
        let first = &protein.chains[0].residues[0].atoms[0];
        let other = &protein.chains[0].residues[1].atoms[0];
        assert_eq!(
            index.material([first.x, first.y, first.z]).as_deref(),
            Some(&material)
        );
        assert!(index.material([other.x, other.y, other.z]).is_none());
        layer.id = 2;
        layer.material.opacity = 0.2;
        state.items.push(layer);
        state.masks.push(crate::layers::Mask {
            id: 2,
            indices: vec![0],
        });
        let index = Index::new(&protein, &state).unwrap();
        assert_eq!(
            index.material([first.x, first.y, first.z]).unwrap().opacity,
            0.2
        );
        let colours = crate::render::color::ColorScheme::new(
            crate::render::color::ColorSchemeType::Chain,
            protein.residue_count(),
        );
        assert!(
            state
                .mesh_bounded(&protein, &colours, Default::default(), None, 10_000, None)
                .unwrap()
                .is_empty()
        );
    }
}
