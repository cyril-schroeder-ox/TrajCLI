"""Bundled mmCIF selection path and documented default group memberships."""
import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest
import numpy as np
import MDAnalysis as mda

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from proteinview_cif import read_universe, tokens
spec = importlib.util.spec_from_file_location("reader_cif", ROOT / "src/trajectory_reader.py")
reader = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reader)

COLUMNS = "group_PDB id type_symbol label_atom_id label_alt_id label_comp_id label_asym_id label_seq_id Cartn_x Cartn_y Cartn_z occupancy B_iso_or_equiv auth_seq_id auth_comp_id auth_asym_id auth_atom_id pdbx_PDB_ins_code pdbx_PDB_model_num".split()

class CifTests(unittest.TestCase):
    def test_first_model_author_ids_altloc_insertion_and_unitary_cell(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "mixed.cif"
            data = "data_TEST\n_note.text\n;multiline\nmetadata\n;\n" + "\n".join(
                "_cell." + key + " " + value for key, value in zip(
                    ["length_a", "length_b", "length_c", "angle_alpha", "angle_beta", "angle_gamma"],
                    ["1", "1", "1", "90", "90", "90"]))
            data += "\nloop_\n" + "\n".join("_atom_site." + c for c in COLUMNS) + "\n"
            rows = [
                "ATOM 10 C CA A ALA X 1 1 2 3 0.5 12 7 ALA AA CA B 1",
                "ATOM 11 C CA B ALA X 1 4 5 6 0.5 13 7 ALA AA CA B 1",
                'ATOM 20 C "O5\'" . A Y 1 7 8 9 1 14 3 A BB "O5\'" ? 1',
                "HETATM 30 O O . HOH Z . 10 11 12 1 15 99 HOH W O ? 1",
                "ATOM 10 C CA A ALA X 1 100 200 300 1 12 7 ALA AA CA B 2",
            ]
            path.write_text(data + "\n".join(rows) + "\n#\n")
            universe = read_universe(path)
            self.assertEqual(universe.atoms.names.tolist(), ["CA", "CA", "O5'", "O"])
            self.assertEqual(universe.atoms.ids.tolist(), [10, 11, 20, 30])
            self.assertEqual(universe.atoms.chainIDs.tolist(), ["AA", "AA", "BB", "W"])
            self.assertEqual(universe.atoms.icodes.tolist(), ["B", "B", "", ""])
            self.assertEqual(universe.atoms.altLocs.tolist(), ["A", "B", "", ""])
            np.testing.assert_array_equal(universe.atoms.positions, [[1,2,3],[4,5,6],[7,8,9],[10,11,12]])
            self.assertIsNone(universe.dimensions)
            r = reader.Reader(str(path), str(path), "not water", pbc="none", water_cache=False, static_scene=True, native_chains=True)
            groups = {g["label"]: g for g in r.metadata()["catalog"]}
            self.assertEqual(groups["System"]["count"], 4)
            self.assertEqual(groups["System"]["selected"], 3)
            self.assertEqual(groups["Chain BB"]["count"], 1)
            self.assertEqual(groups["RNA"]["count"], 1)
            r, _ = r.reselect("water", "add", 0)
            self.assertEqual(r.metadata()["catalog"][1]["selected"], 4)
            path.write_text(path.read_text().replace("_cell.length_a 1", "_cell.length_a 20.0(2)"))
            self.assertEqual(read_universe(path).dimensions[0], 20)

    def test_cif_quotes_comments_and_malformed_text_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "test.cif"
            path.write_text("data_X\n_note.value 'an embedded 'quote' # comment\n_note.other C5'\n")
            self.assertEqual([s for s,_ in tokens(path)], ["data_X", "_note.value", "an embedded 'quote", "_note.other", "C5'"])
            for text in ("data_X\n_note.x 'broken", "data_X\n_note.x\n;broken\n", "data_X\nloop_\n_atom_site.id\n_atom_site.name\n1\n"):
                path.write_text(text)
                with self.assertRaises(ValueError):
                    read_universe(path)

    def test_gromacs_group_atom_definitions_and_empty_groups(self):
        names = ["N", "CA", "C", "O", "OXT", "CB", "H", "1H", "H2", "HA", "HB1", "MN1"]
        u = mda.Universe.empty(len(names), n_residues=1, atom_resindex=[0]*len(names), trajectory=True)
        u.add_TopologyAttr("names", names)
        u.add_TopologyAttr("resnames", ["ALA"])
        u.add_TopologyAttr("resids", [1])
        u.add_TopologyAttr("segids", ["A"])
        r = reader.Reader.__new__(reader.Reader)
        r.original_u = u
        catalogue = r._catalog()
        for label, expression, indices in catalogue:
            np.testing.assert_array_equal(indices, u.select_atoms(expression).indices, err_msg=label)
            self.assertEqual(indices.dtype, np.uint32)
        groups = {label: set(indices.tolist()) for label, _, indices in catalogue}
        self.assertEqual(groups["Backbone"], {0,1,2})
        self.assertEqual(groups["MainChain"], {0,1,2,3,4})
        self.assertEqual(groups["MainChain+Cb"], {0,1,2,3,4,5})
        self.assertEqual(groups["MainChain+H"], {0,1,2,3,4,6,7,8})
        self.assertEqual(groups["SideChain"], {5,9,10,11})
        self.assertEqual(groups["SideChain-H"], {5,11})
        self.assertEqual(groups["Prot-Masses"], set(range(11)))
        self.assertNotIn("Water", groups)
        self.assertNotIn("Ion", groups)
        self.assertTrue(all(group for group in groups.values()))

if __name__ == "__main__":
    unittest.main()
