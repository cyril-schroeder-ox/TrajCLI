//! Molecular property colours and bounded-memory Coulombic field.
//! No charge parameterisation is guessed: incomplete topologies use an explicitly
//! labelled formal side-chain approximation, excluding termini/unknown chemistry.
use crate::model::protein::{Atom, Protein};

pub fn residue_charge(name: &str) -> f64 {
    match name {
        "ASP" | "GLU" | "CYM" => -1.,
        "ARG" | "LYS" | "HIP" | "HSP" => 1.,
        _ => 0.,
    }
}
pub fn hydrophobicity(name: &str) -> Option<f64> {
    Some(match name {
        "ILE" => 4.5,
        "VAL" => 4.2,
        "LEU" => 3.8,
        "PHE" => 2.8,
        "CYS" | "CYM" | "CYX" => 2.5,
        "MET" | "MSE" => 1.9,
        "ALA" => 1.8,
        "GLY" => -0.4,
        "THR" => -0.7,
        "SER" => -0.8,
        "TRP" => -0.9,
        "TYR" => -1.3,
        "PRO" => -1.6,
        "HIS" | "HID" | "HIE" | "HIP" | "HSD" | "HSE" | "HSP" => -3.2,
        "GLU" | "GLH" | "GLN" | "ASP" | "ASH" | "ASN" => -3.5,
        "LYS" | "LYN" => -3.9,
        "ARG" => -4.5,
        _ => return None,
    })
}
fn diverging(value: f64, negative: [u8; 3], positive: [u8; 3]) -> [u8; 3] {
    let end = if value < 0. { negative } else { positive };
    let t = value.abs().clamp(0., 1.);
    end.map(|v| (255. + (f64::from(v) - 255.) * t).round() as u8)
}
pub fn charge_rgb(value: f64) -> [u8; 3] {
    diverging(value, [255, 0, 0], [0, 0, 255])
}
pub fn hydrophobic_rgb(value: f64) -> [u8; 3] {
    diverging(value / 4.5, [0, 139, 139], [183, 134, 11])
}
#[derive(Clone, Copy, Debug)]
struct Source {
    p: [f64; 3],
    q: f64,
}
#[derive(Debug)]
struct Node {
    size: f64,
    // Separate signs avoid cancellation and unstable centres of charge.
    poles: [Source; 2],
    children: Vec<Node>,
    atoms: Vec<Source>,
}
fn distance2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}
impl Node {
    fn new(atoms: Vec<Source>, depth: usize) -> Self {
        let low = std::array::from_fn::<_, 3, _>(|i| {
            atoms.iter().map(|a| a.p[i]).fold(f64::INFINITY, f64::min)
        });
        let high = std::array::from_fn::<_, 3, _>(|i| {
            atoms
                .iter()
                .map(|a| a.p[i])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        let size = (0..3).map(|i| high[i] - low[i]).fold(0., f64::max);
        let centre = std::array::from_fn::<_, 3, _>(|i| (low[i] + high[i]) * 0.5);
        let mut poles = [Source { p: [0.; 3], q: 0. }; 2];
        for a in &atoms {
            let pole = &mut poles[usize::from(a.q > 0.)];
            pole.q += a.q;
            for i in 0..3 {
                pole.p[i] += a.p[i] * a.q;
            }
        }
        for pole in &mut poles {
            if pole.q != 0. {
                for v in &mut pole.p {
                    *v /= pole.q;
                }
            }
        }
        if atoms.len() <= 16 || size < 1e-6 || depth >= 32 {
            return Self {
                size,
                poles,
                children: vec![],
                atoms,
            };
        }
        let mut bins: [Vec<Source>; 8] = std::array::from_fn(|_| Vec::new());
        for a in atoms {
            let index = (0..3).fold(0, |n, i| n | ((usize::from(a.p[i] > centre[i])) << i));
            bins[index].push(a);
        }
        Self {
            size,
            poles,
            children: bins
                .into_iter()
                .filter(|b| !b.is_empty())
                .map(|b| Self::new(b, depth + 1))
                .collect(),
            atoms: vec![],
        }
    }
    fn value(&self, p: [f64; 3]) -> f64 {
        let far = self.children.is_empty()
            || self
                .poles
                .iter()
                .filter(|a| a.q != 0.)
                .all(|a| self.size * self.size < 0.09 * distance2(a.p, p));
        if !self.children.is_empty() && far {
            return self
                .poles
                .iter()
                .filter(|a| a.q != 0.)
                .map(|a| a.q / distance2(a.p, p).max(0.25))
                .sum();
        }
        if self.children.is_empty() {
            return self
                .atoms
                .iter()
                .filter_map(|a| {
                    let d = distance2(a.p, p);
                    (d > 1e-12).then(|| a.q / d.max(0.25))
                })
                .sum();
        }
        self.children.iter().map(|n| n.value(p)).sum()
    }
}
#[derive(Debug)]
pub struct Field {
    pub partial: bool,
    root: Option<Node>,
}
fn position(a: &Atom) -> [f64; 3] {
    [a.x, a.y, a.z]
}
impl Field {
    pub fn new(protein: &Protein) -> Self {
        let atoms: Vec<_> = protein
            .chains
            .iter()
            .flat_map(|c| &c.residues)
            .flat_map(|r| &r.atoms)
            .chain(protein.ligands.iter().flat_map(|l| &l.atoms))
            .collect();
        let partial =
            !atoms.is_empty() && atoms.iter().all(|a| a.charge.is_some_and(f64::is_finite));
        let mut sources = Vec::new();
        if partial {
            for a in atoms {
                let q = a.charge.unwrap();
                if q != 0. {
                    sources.push(Source { p: position(a), q });
                }
            }
        } else {
            for r in protein.chains.iter().flat_map(|c| &c.residues) {
                let q = residue_charge(&r.name);
                if q == 0. {
                    continue;
                }
                let names: &[&str] = match r.name.as_str() {
                    "ASP" => &["OD1", "OD2"],
                    "GLU" => &["OE1", "OE2"],
                    "LYS" => &["NZ"],
                    "ARG" => &["NE", "NH1", "NH2"],
                    "CYM" => &["SG"],
                    _ => &["ND1", "NE2"],
                };
                let mut sites: Vec<_> = r
                    .atoms
                    .iter()
                    .filter(|a| names.contains(&a.name.as_str()))
                    .collect();
                if sites.is_empty() {
                    sites.extend(
                        r.atoms
                            .iter()
                            .find(|a| a.is_backbone)
                            .or_else(|| r.atoms.first()),
                    );
                }
                let count = sites.len().max(1) as f64;
                sources.extend(sites.into_iter().map(|a| Source {
                    p: position(a),
                    q: q / count,
                }));
            }
        }
        sources.retain(|s| s.p.iter().all(|v| v.is_finite()) && s.q.is_finite());
        Self {
            partial,
            root: (!sources.is_empty()).then(|| Node::new(sources, 0)),
        }
    }
    /// kcal/(mol e), Angstrom, dielectric epsilon=4*r. No PBC sum or PB solvent.
    pub fn value(&self, p: [f64; 3]) -> f64 {
        self.root
            .as_ref()
            .map_or(0., |n| 332.06371 / 4. * n.value(p))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palettes_and_scale() {
        assert_eq!(charge_rgb(-1.), [255, 0, 0]);
        assert_eq!(charge_rgb(0.), [255; 3]);
        assert_eq!(charge_rgb(1.), [0, 0, 255]);
        assert_eq!(hydrophobic_rgb(4.5), [183, 134, 11]);
        assert_eq!(hydrophobic_rgb(0.0), [255, 255, 255]);
        assert_eq!(hydrophobic_rgb(-4.5), [0, 139, 139]);
        assert_eq!(hydrophobicity("ILE"), Some(4.5));
        assert_eq!(hydrophobicity("HOH"), None);
        assert_eq!(residue_charge("ASH"), 0.);
        assert_eq!(residue_charge("HIP"), 1.);
    }
    #[test]
    fn octree_matches_direct_signed_sum_and_handles_coincident_atoms() {
        let sources: Vec<_> = (0..300)
            .map(|i| Source {
                p: [(i % 13) as f64, (i % 17) as f64, (i % 23) as f64],
                q: if i % 2 == 0 { 0.4 } else { -0.3 },
            })
            .collect();
        let tree = Node::new(sources.clone(), 0);
        for p in [[1.2, 2.4, 3.6], [100., -70., 45.], [0., 0., 0.]] {
            let exact: f64 = sources
                .iter()
                .filter_map(|s| {
                    let d = distance2(s.p, p);
                    (d > 1e-12).then(|| s.q / d.max(0.25))
                })
                .sum();
            assert!(
                (tree.value(p) - exact).abs() < 0.002,
                "{} vs {}",
                tree.value(p),
                exact
            );
        }
    }
    #[test]
    fn partial_charges_and_formal_fallback_are_distinct() {
        let mut protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        assert!(!Field::new(&protein).partial);
        for a in protein
            .chains
            .iter_mut()
            .flat_map(|c| &mut c.residues)
            .flat_map(|r| &mut r.atoms)
        {
            a.charge = Some(0.);
        }
        let field = Field::new(&protein);
        assert!(field.partial);
        assert_eq!(field.value([1., 2., 3.]), 0.);
        let a = &mut protein.chains[0].residues[0].atoms[0];
        a.charge = Some(1.);
        let p = [a.x + 2., a.y, a.z];
        assert!((Field::new(&protein).value(p) - 332.06371 / 16.).abs() < 1e-9);
    }
}
