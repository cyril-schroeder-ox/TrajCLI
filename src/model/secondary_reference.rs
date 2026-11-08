// Test-only oracle: original dense secondary-structure algorithm.
use super::*;

pub(super) fn infer_chain_ss(residues: &[Residue]) -> Vec<SecondaryStructure> {
    let mut assignments = vec![SecondaryStructure::Coil; residues.len()];
    let torsions = compute_torsion_angles(residues);
    let hbonds = compute_hbond_map(residues);

    assign_helices(&mut assignments, &hbonds, &torsions);
    assign_sheets(&mut assignments, &hbonds, &torsions);

    // Post-processing: fill single-residue gaps and enforce minimum run lengths
    fill_single_gaps(&mut assignments, &torsions, SecondaryStructure::Helix);
    fill_single_gaps(&mut assignments, &torsions, SecondaryStructure::Sheet);
    enforce_min_run(&mut assignments, SecondaryStructure::Helix, 3);
    enforce_min_run(&mut assignments, SecondaryStructure::Sheet, 2);

    assignments
}

pub(super) fn compute_hbond_map(residues: &[Residue]) -> Vec<Vec<bool>> {
    let n = residues.len();
    let mut hbonds = vec![vec![false; n]; n];

    // Pre-extract backbone atom positions for efficiency
    let c_atoms: Vec<Option<[f64; 3]>> = residues.iter().map(|r| atom_pos(r, "C")).collect();
    let o_atoms: Vec<Option<[f64; 3]>> = residues.iter().map(|r| atom_pos(r, "O")).collect();
    let n_atoms: Vec<Option<[f64; 3]>> = residues.iter().map(|r| atom_pos(r, "N")).collect();
    let ca_atoms: Vec<Option<[f64; 3]>> = residues.iter().map(|r| atom_pos(r, "CA")).collect();

    for acceptor in 0..n {
        let (Some(c_acc), Some(o_acc)) = (c_atoms[acceptor], o_atoms[acceptor]) else {
            continue;
        };

        for donor in 0..n {
            // Skip self and immediate neighbors
            if donor == acceptor || donor.abs_diff(acceptor) <= 1 {
                continue;
            }

            let (Some(n_don), Some(ca_don)) = (n_atoms[donor], ca_atoms[donor]) else {
                continue;
            };

            // N...O distance pre-filter: skip pairs where N...O > 5.2 A
            if distance(n_don, o_acc) > 5.2 {
                continue;
            }

            let Some(h_don) = estimate_amide_h(&c_atoms, n_don, ca_don, donor) else {
                continue;
            };

            let energy = hbond_energy(o_acc, c_acc, n_don, h_don);
            if energy < -0.5 {
                hbonds[acceptor][donor] = true;
            }
        }
    }

    hbonds
}

pub(super) fn assign_helices(
    assignments: &mut [SecondaryStructure],
    hbonds: &[Vec<bool>],
    torsions: &[Option<(f64, f64)>],
) {
    let n = assignments.len();
    let mut support = vec![0usize; n];

    // Check alpha (i->i+4), 3_10 (i->i+3), and pi (i->i+5) turns
    for turn in [4usize, 3, 5] {
        for i in 0..n.saturating_sub(turn) {
            if !hbonds[i][i + turn] {
                continue;
            }

            // Check that at least half the interior residues have helix-compatible torsions
            let span = i + 1..=i + turn;
            let span_len = turn;
            let compatible = span
                .clone()
                .filter(|&idx| torsions_match(torsions[idx], SecondaryStructure::Helix))
                .count();
            if compatible * 2 < span_len {
                continue;
            }

            for idx in span {
                support[idx] += 1;
            }
        }
    }

    for (idx, s) in assignments.iter_mut().enumerate() {
        if support[idx] > 0 {
            *s = SecondaryStructure::Helix;
        }
    }
}

pub(super) fn assign_sheets(
    assignments: &mut [SecondaryStructure],
    hbonds: &[Vec<bool>],
    torsions: &[Option<(f64, f64)>],
) {
    let n = assignments.len();
    let mut support = vec![0usize; n];

    for i in 1..n.saturating_sub(1) {
        for j in (i + 2)..n.saturating_sub(1) {
            // Both residues should have sheet-compatible torsion angles
            if !torsions_match(torsions[i], SecondaryStructure::Sheet)
                || !torsions_match(torsions[j], SecondaryStructure::Sheet)
            {
                continue;
            }

            let antiparallel =
                (hbonds[i][j] && hbonds[j][i]) || (hbonds[i - 1][j + 1] && hbonds[j - 1][i + 1]);
            let parallel =
                (hbonds[i - 1][j] && hbonds[j][i + 1]) || (hbonds[j - 1][i] && hbonds[i][j + 1]);

            if antiparallel || parallel {
                support[i] += 1;
                support[j] += 1;
            }
        }
    }

    // Only assign Sheet to residues currently marked as Coil (helix takes priority)
    for idx in 0..n {
        if assignments[idx] == SecondaryStructure::Coil
            && support[idx] > 0
            && torsions_match(torsions[idx], SecondaryStructure::Sheet)
        {
            assignments[idx] = SecondaryStructure::Sheet;
        }
    }
}
