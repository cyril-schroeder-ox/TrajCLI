import importlib.util
from pathlib import Path
import tempfile
import unittest
import numpy as np
import MDAnalysis as mda

module = Path(__file__).resolve().parents[2] / "src/trajectory_reader.py"
spec = importlib.util.spec_from_file_location("reader", module)
reader = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reader)


class ReaderTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.root = Path(cls.temp.name)
        # Original solvent indices interrupt polymer atoms: no contiguous-subset assumption.
        u = mda.Universe.empty(
            14,
            n_residues=11,
            n_segments=4,
            atom_resindex=[0, 1, 8, 2, 3, 4, 5, 9, 6, 7, 10, 10, 10, 10],
            residue_segindex=[0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3],
            trajectory=True,
        )
        u.add_TopologyAttr(
            "names",
            [
                "CA",
                "CA",
                "OW",
                "CA",
                "CA",
                "CA",
                "CA",
                "OW",
                "CA",
                "CA",
                "C1",
                "C2",
                "C3",
                "C4",
            ],
        )
        u.add_TopologyAttr(
            "elements",
            ["C", "C", "O", "C", "C", "C", "C", "O", "C", "C", "C", "C", "C", "C"],
        )
        u.add_TopologyAttr("resnames", ["ALA"] * 8 + ["HOH"] * 2 + ["LIG"])
        u.add_TopologyAttr("resids", list(range(1, 12)))
        u.add_TopologyAttr("segids", ["A", "B", "W", "L"])
        u.add_TopologyAttr(
            "chainIDs",
            ["A", "A", "W", "A", "A", "B", "B", "W", "B", "B", "L", "L", "L", "L"],
        )
        u.add_TopologyAttr(
            "bonds",
            [
                (0, 1),
                (1, 3),
                (3, 4),
                (5, 6),
                (6, 8),
                (8, 9),
                (10, 11),
                (11, 12),
                (12, 13),
            ],
        )
        offsets = np.array([[0, 0, 0], [0.8, 0, 0], [0, 0.8, 0], [0, 0, 0.8]])
        cls.a = np.array([0, 1, 3, 4])
        cls.b = np.array([5, 6, 8, 9])
        cls.l = np.arange(10, 14)
        cls.expected = []
        with mda.Writer(str(cls.root / "test.xtc"), 14) as writer:
            for frame in range(16):
                x = np.zeros((14, 3), np.float32)
                x[cls.a] = offsets + [8, 2, 2]
                x[cls.b] = offsets + [9 + 0.8 * frame, 2.5, 2.5]
                x[cls.l] = offsets + [4, 6, 6]
                x[[2, 7]] = [[5, 5, 5], [7, 7, 7]]
                cls.expected.append(x.copy())
                u.atoms.positions = x % 10
                u.dimensions = [10, 10, 10, 90, 90, 90]
                u.trajectory.ts.time = frame * 100
                if frame == 0:
                    with mda.Writer(str(cls.root / "test.pdb"), bonds="all") as pdb:
                        pdb.write(u.atoms)
                writer.write(u.atoms)
        cls.top = str(cls.root / "test.pdb")
        cls.xtc = str(cls.root / "test.xtc")

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def open(self, **kwargs):
        return reader.Reader(self.top, self.xtc, **kwargs)

    def test_sampling_preserves_raw_source_indices_pbc_selections_and_state(self):
        import json
        full = self.open(water_cache=False)
        sampled = self.open(load_stride=3)
        self.assertIsNone(sampled.cache_path)  # Never build an all-frame cache for sampled inputs.
        self.assertEqual(sampled.metadata()["frames"], 6)
        self.assertEqual(sampled.metadata()["trajectories"][0]["load_stride"], 3)
        for logical in (5, 2, 0, 4, 1):
            value = sampled.frame(logical)
            reference = full.frame(logical * 3)
            self.assertEqual(value["frame"], logical)
            self.assertEqual(value["source_frame"], logical * 3)
            self.assertEqual(value["time_ps"], reference["time_ps"])
            np.testing.assert_allclose(value["positions"], reference["positions"], atol=.02)
            np.testing.assert_array_equal(sampled._query("prop x > 5", logical), full._query("prop x > 5", logical * 3))
        saved = json.loads(json.dumps(sampled.capture_state()))
        restored, frame = full.restore_state(saved)
        self.assertEqual(frame["frame"], 1)
        self.assertEqual(restored.capture_state(), saved)
        with self.assertRaises(ValueError): sampled.frame(6)
        with self.assertRaises(ValueError): self.open(load_stride=0)
        with self.assertRaises(ValueError): self.open(load_stride=True)
        # Applying settings retains the target session's own sampling.
        applied, frame = full.restore_state(saved, settings=True, target=7)
        self.assertEqual(applied.metadata()["frames"], 16)
        self.assertEqual(frame["source_frame"], 7)

    def test_append_can_use_a_different_sampling_interval_without_resampling_old_frames(self):
        import shutil
        second = self.root / 'sampled-replicate-2.xtc'; shutil.copyfile(self.xtc, second)
        first = self.open(load_stride=3)
        first.frame(5)
        updated, frame = first.append_trajectories([str(second)], 5, load_stride=5)
        self.assertEqual(first.metadata()["frames"], 6)
        self.assertEqual(updated.metadata()["frames"], 10)
        self.assertEqual(frame["source_frame"], 15)
        self.assertEqual([p["frames"] for p in updated.metadata()["trajectories"]], [6, 4])
        for logical, raw in ((6,0),(9,15),(7,5),(0,0)):
            frame=updated.frame(logical)
            self.assertEqual(frame["source_frame"], raw)
            reference=self.open(water_cache=False).frame(raw)
            np.testing.assert_allclose(frame["positions"], reference["positions"], atol=.02)
        saved=updated.capture_state()
        restored,frame=updated.restore_state(saved)
        self.assertEqual(restored.capture_state(),saved)
        # Legacy saved reader configurations still open with their original 1:1 mapping.
        legacy=self.open(water_cache=False).capture_state()
        legacy["config"].pop("load_stride"); legacy["config"].pop("trajectory_steps")
        restored,_=self.open(water_cache=False).restore_state(legacy)
        self.assertEqual(restored.metadata()["frames"],16)

    def test_append_preserves_groups_and_restarts_pbc_history_at_file_boundaries(self):
        import shutil
        second = self.root / "replicate-2.xtc"
        shutil.copyfile(self.xtc, second)
        r = self.open(water_cache=False)
        r, _ = r.reselect("resid 1", "replace", 0, name="Frozen", recompute=False)
        first = np.array(r.frame(0)["positions"])
        r.frame(15)
        updated, _ = r.append_trajectories([str(second)], 15)
        self.assertEqual(r.metadata()["frames"], 16)  # Old reader untouched until commit.
        self.assertEqual(updated.metadata()["frames"], 32)
        self.assertEqual(updated.custom_groups["Frozen"]["indices"].tolist(), r.custom_groups["Frozen"]["indices"].tolist())
        for frame in (16, 31, 0, 20, 16):
            value = updated.frame(frame)
            self.assertEqual(value["source"], str(second.resolve()) if frame >= 16 else str(Path(self.xtc).resolve()))
            if frame == 16:
                np.testing.assert_allclose(value["positions"], first, atol=.02)
        self.assertEqual(updated.frame(16)["source_frame"], 0)

    def test_multi_file_cache_reuses_existing_file_and_preserves_coordinate_order(self):
        import shutil
        second = self.root / 'cache-replicate-2.xtc';shutil.copyfile(self.xtc,second)
        r = self.open()
        cache = Path(r.cache_path); before = cache.stat().st_mtime_ns
        expected = np.array(r.frame(0)["positions"])
        updated, _ = r.append_trajectories([str(second)], 0)
        self.assertEqual(len(updated.cache_paths),2)
        self.assertEqual(Path(updated.cache_paths[0]),cache)
        self.assertEqual(cache.stat().st_mtime_ns,before)
        np.testing.assert_allclose(updated.frame(16)["positions"],expected,atol=.02)

    def test_append_invalid_atoms_empty_matches_and_cancel_leave_original_reader_usable(self):
        r = self.open(water_cache=False)
        before = np.array(r.frame(7)["positions"])
        u = mda.Universe.empty(13, trajectory=True)
        bad = self.root / "bad-count.xtc"
        with mda.Writer(str(bad), 13) as w: w.write(u.atoms)
        with self.assertRaises(ValueError): r.append_trajectories([str(bad)], 7)
        with self.assertRaises(ValueError): r.append_trajectories([str(self.root / 'missing*.xtc')], 7)
        token = self.root / 'cancel-load'; token.write_text('cancel')
        with self.assertRaises(InterruptedError): r.append_trajectories([str(bad)], 7, cancel=str(token))
        np.testing.assert_allclose(r.frame(7)["positions"], before, atol=.02)
        self.assertEqual(r.metadata()["frames"], 16)

    def test_single_pdb_trajectory_checks_atom_identity_order_before_append(self):
        u = mda.Universe(self.top)
        path = self.root/'reordered.pdb'
        with mda.Writer(str(path), bonds=None) as writer:
            writer.write(u.atoms[::-1])
        with self.assertRaisesRegex(ValueError, 'identities/order'):
            reader.Reader(self.top, str(path), water_cache=False)

    def test_large_group_edit_and_restore_do_not_build_internal_expression_strings(self):
        n = 14000
        u = mda.Universe.empty(n, n_residues=1, trajectory=True)
        u.add_TopologyAttr("names", ["CA"] * n)
        u.add_TopologyAttr("elements", ["C"] * n)
        u.add_TopologyAttr("resnames", ["ALA"])
        u.add_TopologyAttr("resids", [1])
        u.add_TopologyAttr("segids", ["A"])
        u.add_TopologyAttr("chainIDs", ["A"] * n)
        u.atoms.positions = np.arange(n * 3, dtype=np.float32).reshape(n, 3) * .001
        top, xtc = self.root / "large-group.pdb", self.root / "large-group.xtc"
        with mda.Writer(str(top), bonds=None) as writer: writer.write(u.atoms)
        with mda.Writer(str(xtc), n) as writer: writer.write(u.atoms)
        r = reader.Reader(str(top), str(xtc), pbc="none", water_cache=False)
        r, _ = r.reselect("all", "replace", 0, name="Large", recompute=False)
        r, _ = r.edit_group("index 100:13999", "Edited", "Large", False, False, 0)
        self.assertEqual(len(r.selected), n - 100)
        self.assertEqual(r.selection_text, "all")
        state = r.capture_state()
        restored, _ = r.restore_state(state)
        self.assertEqual(restored.original_name, str(top))
        self.assertEqual(restored.capture_state(), state)

    def test_deferred_cache_handover_keeps_images_mapping_origin_and_reference(self):
        import shutil, threading
        folder=self.root/'deferred-handover';folder.mkdir(exist_ok=True)
        top=folder/'input.pdb';xtc=folder/'input.xtc'
        shutil.copy2(self.top,top);shutil.copy2(self.xtc,xtc)
        r=reader.Reader(str(top),str(xtc),selection='protein',fit='name CA',defer_cache=True)
        baseline=reader.Reader(str(top),str(xtc),selection='protein',fit='name CA',water_cache=False)
        try:
            self.assertIsNone(r.cache_path);self.assertIsNotNone(r.pending_cache)
            before=r.frame(10,arrays=True);origin=r.origin.copy();reference=r.reference.copy()
            history={i:v.copy() for i,v in r.history.items()}
            r.prepare_pending_cache(threading.Event())
            self.assertTrue(r.activate_pending_cache());self.assertIsNotNone(r.cache_path)
            self.assertFalse(r.activate_pending_cache())
            np.testing.assert_array_equal(r.origin,origin);np.testing.assert_array_equal(r.reference,reference)
            for i,v in history.items():np.testing.assert_array_equal(r.history[i],v)
            self.assertLess(len(r.u.atoms),r.original_count)
            self.assertEqual(r.metadata()['atoms'],baseline.metadata()['atoms'])
            for i in (10,3,0,15,4,15):
                actual=r.frame(i,arrays=True);expected=baseline.frame(i,arrays=True)
                # Reduced XTC uses 1e-5 Å quantisation, the existing cache contract.
                np.testing.assert_allclose(actual['positions'],expected['positions'],atol=1e-5,rtol=0)
                np.testing.assert_allclose(actual['display_box'],expected['display_box'],atol=1e-5,rtol=0)
        finally:
            r.u.trajectory.close();r.original_u.trajectory.close();baseline.u.trajectory.close()
        self.assertFalse(list((folder/'.proteinview-cache').glob('trajcli-cache-*.xtc')))

    def test_cancel_during_deferred_encoding_removes_partial_cache(self):
        import shutil, threading
        from unittest.mock import patch
        folder=self.root/'deferred-mid-write';folder.mkdir(exist_ok=True)
        top=folder/'input.pdb';xtc=folder/'input.xtc';shutil.copy2(self.top,top);shutil.copy2(self.xtc,xtc)
        r=reader.Reader(str(top),str(xtc),selection='protein',defer_cache=True)
        stop=threading.Event()
        try:
            with patch.object(reader,'loading_progress',side_effect=lambda done,total,path='':stop.set() if done>=1 else None):
                r.prepare_pending_cache(stop)
            self.assertFalse(r.activate_pending_cache());self.assertIsNone(r.cache_path)
            self.assertFalse(list((folder/'.proteinview-cache').glob('*.xtc')))
            self.assertTrue(np.isfinite(r.frame(15,arrays=True)['positions']).all())
        finally:r.u.trajectory.close()

    def test_deferred_cache_rejects_a_source_changed_before_handover(self):
        import shutil,threading,os
        folder=self.root/'deferred-changed';folder.mkdir(exist_ok=True)
        top=folder/'input.pdb';xtc=folder/'input.xtc';shutil.copy2(self.top,top);shutil.copy2(self.xtc,xtc)
        r=reader.Reader(str(top),str(xtc),selection='protein',defer_cache=True)
        try:
            r.prepare_pending_cache(threading.Event())
            stat=xtc.stat();os.utime(xtc,ns=(stat.st_atime_ns,stat.st_mtime_ns+1_000_000))
            self.assertFalse(r.activate_pending_cache());self.assertIsNone(r.cache_path)
        finally:r.u.trajectory.close()

    def test_deferred_cache_never_adopts_invalid_future_or_hidden_coordinates(self):
        import shutil, threading
        folder=self.root/'deferred-invalid';folder.mkdir(exist_ok=True)
        top=folder/'input.pdb';path=folder/'invalid.trr';shutil.copy2(self.top,top)
        source=mda.Universe(self.top,self.xtc,to_guess=())
        try:
            with mda.Writer(str(path),n_atoms=len(source.atoms)) as writer:
                source.trajectory[0];writer.write(source.atoms)
                source.trajectory[1];positions=source.atoms.positions.copy()
                positions[2,0]=np.nan  # Hidden water must still be validated.
                source.atoms.positions=positions;writer.write(source.atoms)
        finally:source.trajectory.close()
        r=reader.Reader(str(top),str(path),selection='protein',defer_cache=True)
        try:
            self.assertIsNotNone(r.pending_cache)
            r.prepare_pending_cache(threading.Event())
            self.assertFalse(r.activate_pending_cache())
            self.assertFalse(list((folder/'.proteinview-cache').glob('*.xtc')))
            with self.assertRaisesRegex(ValueError,'Non-finite'):r.frame(1,arrays=True)
            self.assertTrue(np.isfinite(r.frame(0,arrays=True)['positions']).all())
        finally:r.u.trajectory.close();r.original_u.trajectory.close()

    def test_cancelled_deferred_cache_keeps_original_streaming(self):
        import shutil, threading
        folder=self.root/'deferred-cancel';folder.mkdir(exist_ok=True)
        top=folder/'input.pdb';xtc=folder/'input.xtc';shutil.copy2(self.top,top);shutil.copy2(self.xtc,xtc)
        r=reader.Reader(str(top),str(xtc),selection='protein',defer_cache=True)
        try:
            stop=threading.Event();stop.set();r.prepare_pending_cache(stop)
            self.assertFalse(r.activate_pending_cache());self.assertIsNone(r.cache_path)
            self.assertTrue(np.isfinite(r.frame(15,arrays=True)['positions']).all())
        finally:r.u.trajectory.close()

    def test_capture_rejects_oversized_shared_groups_before_expanding_lists(self):
        r = self.open()
        r.custom_groups["Huge"] = dict(expression="all", recompute=False,
            indices=np.broadcast_to(np.array([0], dtype=np.uint32), (64 * 1024 * 1024,)))
        with self.assertRaisesRegex(ValueError, "serialization budget"):
            r.capture_state()

    def test_duplicate_and_edit_groups_preserve_frozen_membership_and_rename_references(self):
        r = self.open(water_cache=False)
        r, _ = r.reselect("prop x < 5", "add", 0, name="Frozen", recompute=False)
        expected = r.custom_groups["Frozen"]["indices"].copy()
        visible = r.original_indices[r.selected.indices].copy()
        r.frame(3)
        r, _ = r.edit_group("prop x < 5", "Frozen copy", "Frozen", True, False, 3)
        np.testing.assert_array_equal(r.custom_groups["Frozen copy"]["indices"], expected)
        np.testing.assert_array_equal(r.original_indices[r.selected.indices], visible)
        r, _ = r.edit_group("index 10 11 12 13", "Renamed", "Frozen", False, False, 3)
        self.assertNotIn("Frozen", r.custom_groups)
        self.assertTrue(any(s.get("group") == "Renamed" for s in r.selection_steps))
        self.assertFalse(any(s.get("group") == "Frozen" for s in r.selection_steps))
        np.testing.assert_array_equal(r.custom_groups["Renamed"]["indices"], [10,11,12,13])
        before = r.capture_state()
        with self.assertRaisesRegex(ValueError,"already exists"):
            r.edit_group("all", "Renamed", "Frozen copy", True, False, 3)
        self.assertEqual(r.capture_state(),before)
        r, _ = r.restore_state(before)
        self.assertEqual(r.capture_state(),before)

    def test_static_and_hidden_layers_do_not_decode_full_frames(self):
        from unittest.mock import patch
        r = self.open(selection="segid A")
        r, _ = r.set_layers([dict(id=1, expression="protein"), dict(id=2, expression="around 4 protein", visible=False)], 0)
        with patch.object(r.original_u.trajectory, "_read_frame", side_effect=AssertionError("unnecessary full decode")):
            for frame in (1, 8, 0, 15):
                result = r.frame(frame)
                self.assertEqual(result["layer_masks"][1]["indices"], [])
                self.assertEqual(result["layer_masks"][0]["indices"], [0,1,2,3])

    def test_group_toggle_history_uses_references_and_compacts(self):
        r = self.open()
        r, _ = r.reselect("protein", "replace", 0, name="Large")
        for _ in range(100):
            r, _ = r.reselect("protein", "toggle", 0, name="Large")
        self.assertLessEqual(len(r.selection_steps), 2)
        self.assertTrue(all(step["indices"] is None for step in r.selection_steps))
        saved = r.capture_state()
        restored, _ = self.open().restore_state(saved)
        self.assertEqual(restored.capture_state(), saved)
        # Legacy version-1 files can still contain redundant group snapshots.
        for step in saved["selection_steps"]:
            step["indices"] = saved["custom_groups"]["Large"]["indices"]
        restored, _ = self.open().restore_state(saved)
        self.assertTrue(all(step["indices"] is None for step in restored.selection_steps))
        r.selection_history_limit = 1
        with self.assertRaisesRegex(ValueError, "budget"):
            r.reselect("protein", "add", 0, name="Other")
        self.assertNotIn("Other", r.custom_groups)

    def test_queries_share_topology_and_one_raw_read_across_groups(self):
        from unittest.mock import patch
        r = self.open(selection="segid A")
        with patch.object(r.original_u.trajectory, "_read_frame", wraps=r.original_u.trajectory._read_frame) as reads:
            r._query("around 4 protein", 5)
            r._query("prop x > 0", 5)
            self.assertEqual(reads.call_count, 1)
        self.assertIs(r.query_u._topology, r.original_u._topology)
        raw = r._query("prop x > 0", 15)
        r, _ = r.reselect("all", "add", 15)
        r.frame(15)
        np.testing.assert_array_equal(r._query("prop x > 0", 15), raw)

    def test_runtime_selection_expands_cache_without_changing_existing_images_or_fit(
        self,
    ):
        r = self.open(selection="segid A", fit="segid A")
        before = np.array(r.frame(15)["positions"])
        origin = r.origin.copy()
        reference = r.reference.copy()
        r, frame = r.reselect("resname LIG", "add", 15)
        self.assertEqual(
            [a["index"] for a in r.metadata()["atoms"]], list(self.a) + list(self.l)
        )
        np.testing.assert_allclose(frame["positions"][:4], before, atol=1e-5)
        np.testing.assert_array_equal(r.origin, origin)
        np.testing.assert_array_equal(r.reference, reference)
        r, frame = r.reselect("segid B", "add", 15)
        np.testing.assert_allclose(frame["positions"][:4], before, atol=1e-5)
        # Added B retains its no-jump separation, rather than a forced close image.
        self.assertGreater(frame["positions"][4, 0] - frame["positions"][0, 0], 12.5)
        r.frame(0)
        again = r.frame(15)
        np.testing.assert_allclose(again["positions"], frame["positions"], atol=1e-5)

    def test_runtime_remove_empty_restore_and_bad_query_are_transactional(self):
        r = self.open()
        before = np.array(r.frame(7)["positions"])
        u = r.u
        r, frame = r.reselect("all", "remove", 7)
        self.assertEqual(len(frame["positions"]), 0)
        self.assertIs(r.u, u)
        r, frame = r.reselect("protein", "add", 7)
        np.testing.assert_allclose(frame["positions"], before, atol=1e-5)
        with self.assertRaises(Exception):
            r.reselect("this is not a valid selection", "replace", 7)
        np.testing.assert_allclose(r.frame(7)["positions"], before, atol=1e-5)
        r, frame = r.reselect("bynum 1 4 6", "replace", 7)
        self.assertEqual([a["index"] for a in r.metadata()["atoms"]], [0, 3, 5])
        np.testing.assert_allclose(frame["positions"], before[[0, 2, 4]], atol=1e-5)

    def test_runtime_water_loading_and_spatial_queries_are_periodic(self):
        r = self.open(selection="segid A")
        before = np.array(r.frame(0)["positions"])
        r, frame = r.reselect("water", "add", 0)
        self.assertIsNone(r.cache_path)
        np.testing.assert_allclose(frame["positions"][[0, 1, 3, 4]], before, atol=1e-5)
        # At frame 15 B has dissociated beyond one cell in displayed coordinates;
        # its periodic image remains close to A, so a Cartesian query is wrong.
        r.frame(15)
        expected = r.original_u.select_atoms(
            "around 4 (segid A)", periodic=True
        ).indices
        r, frame = r.reselect("around 4 (segid A)", "replace", 15)
        self.assertEqual([a["index"] for a in r.metadata()["atoms"]], expected.tolist())
        self.assertTrue(set(self.b).intersection(expected))

    def test_within_defaults_to_angstrom_accepts_nm_and_includes_reference(self):
        for expression in [
            "within 4 of (segid A)",
            "within 4 Å of (segid A)",
            "within 0.4 nm of (segid A)",
        ]:
            r = self.open(selection="segid A")
            r.frame(15)
            u = r.original_u
            u.trajectory[15]
            expected = u.select_atoms(
                "(around 4 (segid A)) or segid A", periodic=True
            ).indices
            r, frame = r.reselect(expression, "replace", 15)
            self.assertEqual(
                [a["index"] for a in r.metadata()["atoms"]], expected.tolist()
            )
            self.assertTrue(set(self.a).issubset(expected))
        r = self.open()
        r, frame = r.reselect("water and within 0.5 nm of (protein)", "replace", 0)
        self.assertTrue(all(a["resname"] == "HOH" for a in r.metadata()["atoms"]))
        for expression in [
            "within -1 of (protein)",
            "within 0 of (protein)",
            "within 5 of (protein",
        ]:
            with self.assertRaises(ValueError):
                reader.selection_expression(expression)

    def test_frozen_custom_group_is_not_requeried_on_frames_metadata_or_toggle(self):
        r = self.open(selection="segid A", fit="segid A")
        r.frame(0)
        expression = "segid B and within 2 of (segid A)"
        r, _ = r.reselect(expression, "add", 0, name="Nearby")
        indices = r.custom_groups["Nearby"]["indices"].copy()
        self.assertGreater(len(indices), 0)
        def forbidden(*args):
            raise AssertionError("Frozen group expression was recomputed")
        r._query = forbidden
        for target in (5, 15, 0):
            r, frame, changed = r.update_frame(target)
            self.assertFalse(changed)
            group = next(g for g in r.metadata()["catalog"] if g["label"] == "Custom: Nearby")
            self.assertFalse(group["recompute"])
            self.assertEqual(group["count"], len(indices))
            np.testing.assert_array_equal(r.custom_groups["Nearby"]["indices"], indices)
        r, _ = r.reselect(expression, "toggle", 5, name="Nearby")
        self.assertEqual([a["index"] for a in r.metadata()["atoms"]], list(self.a))

    def test_recomputed_group_updates_cache_membership_and_backward_seeks(self):
        expression = "segid B and within 2 of (segid A)"
        original = reader.mda.Universe(self.top, self.xtc, to_guess=())
        r = self.open(selection="segid A", fit="segid A")
        reference_frame = np.array(r.frame(0)["positions"])
        r, _ = r.reselect(expression, "add", 0, name="Nearby", recompute=True)
        seen = set()
        for target in (5, 10, 15, 0):
            original.trajectory[target]
            expected = original.select_atoms(reader.selection_expression(expression), periodic=True).indices
            seen.add(tuple(expected))
            r, frame, _ = r.update_frame(target)
            np.testing.assert_array_equal(r.custom_groups["Nearby"]["indices"], expected)
            self.assertEqual([a["index"] for a in r.metadata()["atoms"]], list(np.union1d(self.a, expected)))
            if target == 0:
                np.testing.assert_allclose(np.array(frame["positions"])[:4], reference_frame, atol=1e-5)
        self.assertGreater(len(seen), 1)
        r, _ = r.reselect(expression, "recompute", 0, name="Nearby", recompute=False)
        frozen = r.custom_groups["Nearby"]["indices"].copy()
        r, _, _ = r.update_frame(5)
        np.testing.assert_array_equal(r.custom_groups["Nearby"]["indices"], frozen)
        r, _ = r.reselect(expression, "recompute", 5, name="Nearby", recompute=True)
        original.trajectory[5]
        np.testing.assert_array_equal(r.custom_groups["Nearby"]["indices"], original.select_atoms(reader.selection_expression(expression), periodic=True).indices)

    def test_saved_reader_roundtrip_preserves_frozen_and_live_groups_fit_and_layers(self):
        r = self.open(selection="segid A", fit="segid A")
        r.frame(0)
        expression = "segid B and within 2 of (segid A)"
        r, _ = r.reselect(expression, "add", 0, name="Frozen")
        r, _ = r.reselect(expression, "add", 0, name="Live", recompute=True)
        r, frame, _ = r.update_frame(5)
        r, frame = r.set_layers([dict(id=1, expression="segid A"),dict(id=2, expression=expression)], 5)
        import json
        saved = json.loads(json.dumps(r.capture_state()))
        original_indices = r.metadata()["atoms"]
        fresh = self.open(selection="segid A", fit="segid A")
        restored, result = fresh.restore_state(saved, aligned=True)
        np.testing.assert_allclose(result["positions"], frame["positions"], atol=1e-5)
        self.assertEqual(restored.metadata()["atoms"], original_indices)
        self.assertEqual(restored.capture_state(), saved)
        self.assertFalse(restored.custom_groups["Frozen"]["recompute"])
        self.assertTrue(restored.custom_groups["Live"]["recompute"])
        self.assertEqual(result["layer_masks"], frame["layer_masks"])
        restored, backward, _ = restored.update_frame(0)
        np.testing.assert_array_equal(restored.custom_groups["Frozen"]["indices"], saved["custom_groups"]["Frozen"]["indices"])
        self.assertEqual(backward["frame"], 0)

    def test_apply_settings_uses_current_frame_and_resolves_frozen_groups_again(self):
        expression = "segid B and within 2 of (segid A)"
        original = self.open(selection="segid A")
        original.frame(0)
        original, _ = original.reselect(expression, "add", 0, name="Frozen")
        saved = original.capture_state()
        self.assertGreater(len(saved["custom_groups"]["Frozen"]["indices"]), 0)
        current = self.open(selection="segid A")
        current.frame(5)
        applied, frame = current.restore_state(saved, settings=True)
        self.assertEqual(frame["frame"], 5)
        expected = current._query(expression, 5)
        np.testing.assert_array_equal(applied.custom_groups["Frozen"]["indices"], expected)
        self.assertEqual([a["index"] for a in applied.metadata()["atoms"]], list(np.union1d(self.a, expected)))
        saved["identity"] = "different topology"
        with self.assertRaisesRegex(ValueError, "identities/order"):
            current.restore_state(saved)
        # Portable settings resolve expressions instead of trusting that identity.
        applied, _ = current.restore_state(saved, settings=True)
        self.assertEqual(applied.current, 5)

    def test_saved_reader_rejects_bad_indices_without_replacing_current_scene(self):
        r = self.open(selection="segid A")
        before = np.array(r.frame(7)["positions"])
        saved = r.capture_state()
        saved["indices"] = [99999]
        with self.assertRaisesRegex(ValueError, "index outside"):
            r.restore_state(saved)
        np.testing.assert_allclose(r.frame(7)["positions"], before, atol=1e-5)

    def test_named_groups_survive_expansion_and_use_periodic_expression_membership(
        self,
    ):
        r = self.open(selection="segid A", fit="segid A")
        r, _ = r.reselect("resname LIG", "add", 15, name="Ligand site")
        r, _ = r.reselect("water and within 0.5 nm of (protein)", "add", 15, name="")
        metadata = r.metadata()
        groups = {g["label"]: g for g in metadata["catalog"]}
        self.assertIn("Custom: Ligand site", groups)
        default = "Custom: water and within 0.5 nm of (protein)"
        original = reader.mda.Universe(self.top, self.xtc, to_guess=())
        original.trajectory[15]
        expected = original.select_atoms(
            "water and around 5 (protein)", periodic=True
        ).indices
        self.assertEqual(groups[default]["count"], len(expected))
        self.assertEqual(groups[default]["selected"], len(expected))
        r, _ = r.reselect("resname LIG", "toggle", 15)
        self.assertEqual(
            next(
                g
                for g in r.metadata()["catalog"]
                if g["label"] == "Custom: Ligand site"
            )["selected"],
            0,
        )
        before = r.custom_groups.copy()
        with self.assertRaises(Exception):
            r.reselect("protein and (", "add", 15, name="Invalid")
        self.assertEqual(r.custom_groups, before)
        for name in ("bad\nname", "x" * 257):
            with self.assertRaisesRegex(ValueError, "group name"):
                r.reselect("protein", "add", 15, name=name)

    def test_selection_protocol_reports_errors_then_keeps_serving_frames(self):
        import contextlib
        import io
        import json
        from unittest.mock import patch

        r = self.open()
        requests = [
            dict(selection="protein and (", mode="replace", frame=0),
            dict(frame=1),
            dict(selection="resname LIG", mode="add", frame=1),
            dict(frame=2),
        ]
        output = io.StringIO()
        with (
            patch.object(
                reader.sys,
                "stdin",
                io.StringIO("".join(json.dumps(q) + "\n" for q in requests)),
            ),
            contextlib.redirect_stdout(output),
        ):
            reader.serve(r, binary=False)
        messages = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(
            [m["type"] for m in messages],
            ["topology", "error", "frame", "topology", "frame", "frame"],
        )
        self.assertEqual(len(messages[2]["positions"]), 8)
        self.assertEqual(len(messages[-1]["positions"]), 12)

    def test_missing_cell_never_silently_changes_an_md_spatial_query_to_cartesian(self):
        r = self.open(pbc="none", water_cache=False)
        r.u.trajectory.ts.dimensions = None
        with self.assertRaisesRegex(ValueError, "periodic cell"):
            r.reselect("within 5 of (protein)", "replace", 0)

    def test_layers_are_visual_subsets_with_periodic_membership_and_atomic_validation(
        self,
    ):
        r = self.open(selection="segid A B")
        before = np.array(r.frame(15)["positions"])
        indices = [a["index"] for a in r.metadata()["atoms"]]
        original = mda.Universe(self.top, self.xtc, to_guess=())
        original.trajectory[15]
        expected = original.select_atoms("around 4 (segid A)", periodic=True).indices
        specs = [
            {"id": 1, "expression": "around 4 (segid A)"},
            {"id": 2, "expression": "resid 1:4"},
        ]
        updated, frame = r.set_layers(specs, 15)
        self.assertIs(updated, r)
        np.testing.assert_allclose(frame["positions"], before, atol=1e-5)
        self.assertEqual([a["index"] for a in r.metadata()["atoms"]], indices)
        selected_original = np.array(indices)[frame["layer_masks"][0]["indices"]]
        self.assertEqual(
            selected_original.tolist(), [int(i) for i in expected if int(i) in indices]
        )
        self.assertIn("name", r.metadata()["completion_values"])
        self.assertIn("CA", r.metadata()["completion_values"]["name"])
        self.assertTrue(r.metadata()["bonds"])
        with self.assertRaises(Exception):
            r.set_layers([{"id": 3, "expression": "INVALID selector"}], 15)
        self.assertEqual(r.layer_specs, specs)
        r, frame = r.reselect("segid A B L", "replace", 7)
        self.assertEqual(len(frame["layer_masks"]), 2)
        self.assertEqual(r.layer_specs, specs)
        self.assertNotIn(1, r.layer_static)
        self.assertIn(2, r.layer_static)
        r.frame(0)
        self.assertEqual(len(r.frame(15)["layer_masks"]), 2)

    def test_partial_charge_metadata_is_optional_and_preserves_topology_values(self):
        r = self.open(selection="all")
        self.assertTrue(all(a["charge"] is None for a in r._atom_metadata(r.original_u.atoms, original=True)))
        charges = np.linspace(-0.8, 0.8, len(r.original_u.atoms))
        r.original_u.add_TopologyAttr("charges", charges)
        np.testing.assert_allclose([a["charge"] for a in r._atom_metadata(r.original_u.atoms, original=True)], charges)

    def test_material_assignments_follow_frozen_custom_group_membership(self):
        r = self.open(selection="all")
        r, _ = r.reselect("around 4 (segid A)", "add", 0, name="shell", recompute=False)
        frozen = r.custom_groups["shell"]["indices"].copy()
        spec = {"id": 1, "expression": "around 4 (segid A)", "group": "shell", "visible": True}
        r, _ = r.set_layers([spec], 0)
        frame = r.frame(15)
        original = r.original_indices[r.selected.indices][frame["layer_masks"][0]["indices"]]
        np.testing.assert_array_equal(original, frozen)

    def test_selection_number_aliases_have_explicit_index_bases(self):
        r = self.open(selection="all")
        self.assertEqual(reader.selection_expression("atomnr 1:3"), "bynum 1:3")
        self.assertEqual(reader.selection_expression("resnr 1:3"), "resnum 1:3")
        r, _ = r.reselect("atomnr 1 4", "replace", 0)
        self.assertEqual([a["index"] for a in r.metadata()["atoms"]], [0, 3])

    def test_nm_conversion_and_original_indices(self):
        r = self.open()
        self.assertEqual(
            [a["index"] for a in r.metadata()["atoms"]], sorted([*self.a, *self.b])
        )
        f = r.frame(0)
        np.testing.assert_allclose(
            f["positions"][1], self.expected[0][1] - r.origin, atol=0.011
        )
        from MDAnalysis.lib.formats.libmdaxdr import XTCFile

        with XTCFile(self.xtc) as raw:
            np.testing.assert_allclose(
                raw.read().x[0] * 10, self.expected[0][0], atol=0.011
            )

    def test_whole_nojump_dissociation_and_seek(self):
        r = self.open()
        last = np.array(r.frame(15)["positions"])
        # True separation may exceed the box: NEVER force chains together each frame.
        self.assertGreater(last[4, 0] - last[0, 0], 12.5)
        for k in [3, 15, 0, 10, 15]:
            pos = np.array(r.frame(k)["positions"])
            np.testing.assert_allclose(
                pos[4] - pos[0], self.expected[k][5] - self.expected[k][0], atol=0.02
            )
            self.assertLess(np.linalg.norm(pos[3] - pos[2]), 1.2)
        np.testing.assert_allclose(r.frame(15)["positions"], last, atol=1e-5)

    def test_periodic_contacts(self):
        r = self.open(group_a="segid A", group_b="segid B", cutoff=2)
        f = r.frame(0)
        a = self.expected[0][self.a]
        b = self.expected[0][self.b]
        delta = a[:, None, :] - b[None, :, :]
        delta -= np.round(delta / 10) * 10
        d = np.linalg.norm(delta, axis=-1)
        self.assertEqual(f["metrics"]["pairs"], int((d <= 2).sum()))
        self.assertAlmostEqual(
            f["metrics"]["minimum_angstrom"], float(d.min()), places=4
        )

    def test_display_box_uses_the_same_global_transform_as_selected_atoms(self):
        r = self.open(selection="not resname HOH", fit="segid A")
        for aligned in (False, True):
            frame = r.frame(5, aligned=aligned)
            box = np.array(frame["display_box"])
            self.assertEqual(box.shape, (8, 3))
            source = r.selected.positions.astype(np.float64)
            target = np.array(frame["positions"])
            transform = reader.rotation(source, target)
            expected = (np.zeros(3) - source.mean(axis=0)) @ transform + target.mean(
                axis=0
            )
            np.testing.assert_allclose(box[0], expected, atol=1e-5)
            for index, length in [(4, 10), (2, 10), (1, 10)]:
                self.assertAlmostEqual(
                    float(np.linalg.norm(box[index] - box[0])), length, places=5
                )
            np.testing.assert_allclose(
                box, r.frame(5, aligned=aligned)["display_box"], atol=1e-6
            )

    def test_fit_and_ligand_scene(self):
        r = self.open(selection="not resname HOH", fit="segid A")
        first = np.array(r.frame(0)["positions"])
        last = np.array(r.frame(15)["positions"])
        np.testing.assert_allclose(first[:4], last[:4], atol=0.02)
        self.assertGreater(last[4, 0] - last[0, 0], 12.5)
        self.assertEqual(len(last), 12)
        self.assertEqual(len(r.metadata()["atoms"]), 12)

    def test_water_cache_preserves_mapping_coordinates_metrics_and_sources(self):
        import hashlib

        top_hash = hashlib.sha256(Path(self.top).read_bytes()).hexdigest()
        xtc_hash = hashlib.sha256(Path(self.xtc).read_bytes()).hexdigest()
        args = dict(group_a="index 0 1 3 4", group_b="index 5 6 8 9")
        original = self.open(water_cache=False, **args)
        cached = self.open(**args)
        self.assertEqual(len(cached.u.atoms), 8)
        self.assertEqual(cached.metadata()["atom_count"], 14)
        self.assertEqual(cached.metadata()["atoms"], original.metadata()["atoms"])
        cache_mtime = Path(cached.cache_path).stat().st_mtime_ns
        for frame in (0, 15, 3, 15):
            a, b = original.frame(frame), cached.frame(frame)
            np.testing.assert_allclose(a["positions"], b["positions"], atol=0.00001)
            self.assertEqual(a["metrics"]["pairs"], b["metrics"]["pairs"])
            self.assertEqual(a["time_ps"], b["time_ps"])
        reused = self.open(**args)
        self.assertEqual(Path(reused.cache_path).stat().st_mtime_ns, cache_mtime)
        self.assertEqual(
            hashlib.sha256(Path(self.top).read_bytes()).hexdigest(), top_hash
        )
        self.assertEqual(
            hashlib.sha256(Path(self.xtc).read_bytes()).hexdigest(), xtc_hash
        )

    def test_requested_water_is_never_stripped(self):
        for args in (dict(selection="all"), dict(group_a="index 2", group_b="index 0")):
            r = self.open(**args)
            self.assertIsNone(r.cache_path)
            self.assertEqual(len(r.u.atoms), 14)

    def test_nearby_ions_periodic_placement_alignment_and_default_off(self):
        top, xtc = self.root / "ions.pdb", self.root / "ions.xtc"
        u = mda.Universe.empty(
            7,
            n_residues=7,
            n_segments=3,
            atom_resindex=list(range(7)),
            residue_segindex=[0, 0, 0, 1, 1, 2, 2],
            trajectory=True,
        )
        for attr, values in [
            ("names", ["CA"] * 3 + ["NA", "CL", "OW", "OW"]),
            ("elements", ["C"] * 3 + ["Na", "Cl", "O", "O"]),
            ("resnames", ["ALA"] * 3 + ["NA", "CL", "HOH", "HOH"]),
            ("resids", list(range(1, 8))),
            ("segids", ["P", "I", "W"]),
            ("chainIDs", ["P"] * 3 + ["I", "I", "W", "W"]),
            ("bonds", [(0, 1), (1, 2)]),
        ]:
            u.add_TopologyAttr(attr, values)
        with mda.Writer(str(xtc), 7) as writer:
            for k in range(3):
                x = np.array(
                    [
                        [0.2, 1, 1],
                        [1, 1, 1],
                        [0.2, 1.8, 1],
                        [9.8, 1, 1],
                        [5, 5, 5],
                        [4, 4, 4],
                        [3, 3, 3],
                    ]
                )
                x[:4] += [k, 0, 0]
                if k == 2:
                    x[3] = [5, 5, 5]
                u.atoms.positions = x % 10
                u.dimensions = [10, 10, 10, 90, 90, 90]
                u.trajectory.ts.time = k * 100
                if k == 0:
                    with mda.Writer(str(top), bonds="all") as out:
                        out.write(u.atoms)
                writer.write(u.atoms)
        plain = reader.Reader(str(top), str(xtc))
        self.assertEqual(plain.frame(0)["ions"], [])
        r = reader.Reader(str(top), str(xtc), ions_cutoff=0.6, fit="segid P")
        first = r.frame(0)
        self.assertEqual([i["index"] for i in first["ions"]], [3])
        self.assertLess(
            np.linalg.norm(
                np.array(first["ions"][0]["position"]) - first["positions"][0]
            ),
            0.41,
        )
        np.testing.assert_allclose(
            first["ions"][0]["position"], r.frame(1)["ions"][0]["position"], atol=0.0001
        )
        self.assertEqual(r.frame(2)["ions"], [])
        np.testing.assert_allclose(
            first["ions"][0]["position"], r.frame(0)["ions"][0]["position"], atol=0.0001
        )
        for bad in (-1, float("nan")):
            with self.assertRaises(ValueError):
                reader.Reader(str(top), str(xtc), ions_cutoff=bad)

    def test_bulk_metadata_matches_scalar_contract_for_reordered_duplicate_atoms(self):
        r = self.open(water_cache=False, pbc="none")
        u = r.u
        u.add_TopologyAttr("charges", np.arange(len(u.atoms), dtype=float))
        u.atoms[2].charge = float("nan")
        u.add_TopologyAttr("masses", [1.008 if i == 2 else 12.01 for i in range(len(u.atoms))])
        u.add_TopologyAttr("molnums", np.arange(len(u.residues)) + 10)
        u.atoms[0].chainID = ""
        r.original_indices = np.arange(len(u.atoms))[::-1]
        group = u.atoms[[6, 2, 0, 6]]

        def scalar(original):
            kind = np.zeros(len(u.atoms), dtype=np.uint8)
            kind[u.select_atoms("protein").indices] = 1
            kind[u.select_atoms("nucleic").indices] = 2
            result = []
            for atom in group:
                chain = str(getattr(atom, "chainID", "") or atom.segid or "system")
                molecule = int(getattr(atom, "molnum", atom.segindex))
                result.append(dict(
                    index=int(atom.index if original else r.original_indices[atom.index]),
                    name=atom.name,
                    element=str(getattr(atom, "element", "") or ("H" if atom.mass < 2.1 else atom.name[0])),
                    chain=chain if r.native_chains else f"{chain}:{molecule}",
                    b_factor=float(getattr(atom, "tempfactor", 0.0)),
                    charge=float(atom.charge) if hasattr(atom, "charge") and np.isfinite(atom.charge) else None,
                    insertion_code=str(getattr(atom, "icode", "")).strip() or None,
                    residue=int(atom.resindex), resid=int(atom.resid), resname=atom.resname,
                    kind="nucleic" if kind[atom.index] == 2 else "protein" if kind[atom.index] == 1 else "ligand",
                ))
            return result

        for elements in (True, False):
            if not elements:
                u.del_TopologyAttr("elements")
            for native in (True, False):
                r.native_chains = native
                for original in (True, False):
                    self.assertEqual(r._atom_metadata(group, original=original), scalar(original))
        for attribute in ("charges", "molnums", "tempfactors", "icodes", "chainIDs"):
            u.del_TopologyAttr(attribute)
        self.assertEqual(r._atom_metadata(group), scalar(False))

    def test_fragment_index_matches_mdanalysis_for_interleaved_graphs_and_subsets(self):
        random=np.random.default_rng(20261110)
        for n in (1,14,127,2048):
            u=mda.Universe.empty(n,trajectory=True)
            edges=[(int(i),int(j)) for i,j in random.integers(0,n,size=(n*2,2)) if i!=j]
            # Include cycles, isolated nodes, branching and noncontiguous indices.
            u.add_TopologyAttr('bonds',edges)
            r=object.__new__(reader.Reader);r._fragment_source=None;r._fragment_indices=None
            for indices in (np.arange(n),np.arange(0,n,3),np.array([n-1,0,n-1])):
                group=u.atoms[indices]
                actual=[g.indices.tolist() for g in r._required_fragments(group)]
                expected=[g.indices.tolist() for g in group.fragments]
                self.assertEqual(actual,expected)
            # A new topology/Universe cannot reuse the previous component cache.
            other=mda.Universe.empty(n,trajectory=True);other.add_TopologyAttr('bonds',[])
            self.assertEqual([g.indices.tolist() for g in r._required_fragments(other.atoms)],[[i] for i in range(n)])

    def test_sparse_bfs_forest_has_exact_scalar_parents_coordinates_and_centers(self):
        random=np.random.default_rng(6042)
        for n in (1,17,128,2048):
            u=mda.Universe.empty(n,trajectory=True)
            edges=[(int(i),int(j)) for i,j in random.integers(0,max(1,n*3//4),size=(n*2,2)) if i!=j]
            u.add_TopologyAttr('bonds',edges+edges[::-1])
            r=object.__new__(reader.Reader);r._fragment_source=None;r._fragment_indices=None
            for selection in (np.arange(n),np.arange(0,n,3),np.array([n-1])):
                fragments=r._required_fragments(u.atoms[selection])
                scalar=reader.BondForest(u,[reader.BondTree(fragment) for fragment in fragments])
                fast=reader.BondForest.from_fragments(u,fragments,r._bonds_for(u))
                np.testing.assert_array_equal(fast.parent,scalar.parent)
                np.testing.assert_array_equal(fast.group,scalar.group)
                np.testing.assert_array_equal(fast.roots,scalar.roots)
                self.assertEqual(len(fast.ancestors),len(scalar.ancestors))
                for a,b in zip(fast.ancestors,scalar.ancestors):np.testing.assert_array_equal(a,b)
                for box in ([30,31,32,90,90,90],[30,31,32,70,85,105]):
                    u.dimensions=box;raw=(random.random((n,3))*30).astype(np.float32)
                    u.atoms.positions=raw;expected_centers=scalar.whole(u.dimensions);expected=u.atoms.positions.copy()
                    u.atoms.positions=raw;actual_centers=fast.whole(u.dimensions)
                    np.testing.assert_array_equal(u.atoms.positions,expected)
                    np.testing.assert_array_equal(actual_centers,expected_centers)

    def test_canonical_bond_arrays_match_decoder_wire_order_and_are_bounded(self):
        r=object.__new__(reader.Reader)
        for n in (9,10,11,12):
            u=mda.Universe.empty(n,trajectory=True)
            u.add_TopologyAttr('bonds',[(5,2),(2,5),(0,2),(8,5),(1,1)])
            np.testing.assert_array_equal(r._bonds_for(u),u.bonds.indices)
            self.assertLessEqual(len(r._bond_arrays),2)
        r.original_u=u;r.original_count=n;r.original_indices=np.arange(n)
        r.selected=u.atoms[[8,2,0,5]]
        r.hidden_indices=np.array([],dtype=np.uint32);r._display_cache=None
        lookup={int(index):i for i,index in enumerate(r.selected.indices)}
        expected=[[lookup[int(a)],lookup[int(b)]] for a,b in u.bonds.indices if int(a) in lookup and int(b) in lookup]
        self.assertEqual(r._selected_bonds(),expected)

    def test_batched_forest_matches_independent_whole_fragments(self):
        r = self.open(water_cache=False)
        for frame in (0, 7, 15):
            r.u.trajectory[frame]
            for fragment in r.fragments:
                reader.BondTree(fragment).whole(r.u.dimensions)
            expected = r.forest.atoms.positions.copy()
            r.u.trajectory[frame]
            r.forest.whole(r.u.dimensions)
            np.testing.assert_allclose(r.forest.atoms.positions, expected, atol=0.00001)

    def test_reverse_uses_recorded_images_without_checkpoint_replay(self):
        r = self.open()
        last = r.frame(15)
        expected = {i: r.frame(i)["positions"] for i in range(16)}
        calls = []
        whole = r._whole

        def counted(ts):
            calls.append(ts.frame)
            return whole(ts)

        r._whole = counted
        for i in range(15, -1, -1):
            np.testing.assert_allclose(
                r.frame(i)["positions"], expected[i], atol=0.00001
            )
            self.assertEqual(r.u.trajectory.ts.frame, i)
        self.assertEqual(len(calls), 16)
        r.history_limit = 96
        for i in range(16):
            r.frame(i)
        self.assertLessEqual(sum(v.nbytes for v in r.history.values()), r.history_limit)
        np.testing.assert_allclose(
            r.frame(15)["positions"], last["positions"], atol=0.00001
        )

    def test_errors(self):
        for kwargs in [
            dict(selection="name DOESNOTEXIST"),
            dict(fit="index 0"),
            dict(group_a="segid A"),
            dict(group_a="segid A", group_b="segid A"),
        ]:
            with self.assertRaises(ValueError):
                self.open(**kwargs)
        r = self.open()
        with self.assertRaises(ValueError):
            r.frame(16)

    def write_variant(self, name, frames):
        path = self.root / name
        u = mda.Universe(self.top, to_guess=())
        with mda.Writer(str(path), 14) as out:
            for k, (coords, box) in enumerate(frames):
                u.atoms.positions = coords
                u.dimensions = box
                u.trajectory.ts.time = k * 100
                out.write(u.atoms)
        return str(path)

    def test_triclinic_variable_box_and_checkpoint_seek(self):
        from MDAnalysis.lib.mdamath import triclinic_vectors

        frames = []
        expected = []
        for k in range(205):
            dim = np.array([10 + 0.001 * k, 11 + 0.001 * k, 12, 90, 90, 60])
            box = triclinic_vectors(dim)
            coords = self.expected[0].copy()
            coords[self.a] = (
                np.array(
                    [
                        [0.2, 0.2, 0.2],
                        [0.24, 0.2, 0.2],
                        [0.2, 0.24, 0.2],
                        [0.2, 0.2, 0.24],
                    ]
                )
                @ box
            )
            coords[self.b] = (
                np.array(
                    [
                        [0.3 + 0.008 * k, 0.2, 0.2],
                        [0.34 + 0.008 * k, 0.2, 0.2],
                        [0.3 + 0.008 * k, 0.24, 0.2],
                        [0.3 + 0.008 * k, 0.2, 0.24],
                    ]
                )
                @ box
            )
            expected.append(coords[5] - coords[0])
            fractional = coords @ np.linalg.inv(box)
            frames.append(((fractional - np.floor(fractional)) @ box, dim))
        trajectory = self.write_variant("triclinic.xtc", frames)
        r = reader.Reader(self.top, trajectory)
        for k in [204, 110, 204, 100, 101, 0, 204]:
            pos = np.array(r.frame(k)["positions"])
            np.testing.assert_allclose(pos[4] - pos[0], expected[k], atol=0.025)

    def test_alignment_rotates_entire_scene_and_can_be_disabled(self):
        turn = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]], float)
        reference = self.expected[0]
        trajectory = self.write_variant(
            "rotation.xtc",
            [
                (reference, [100, 100, 100, 90, 90, 90]),
                (reference @ turn + 20, [100, 100, 100, 90, 90, 90]),
            ],
        )
        r = reader.Reader(
            self.top, trajectory, selection="not resname HOH", fit="segid A", pbc="none"
        )
        first = np.array(r.frame(0)["positions"])
        aligned = np.array(r.frame(1)["positions"])
        raw = np.array(r.frame(1, aligned=False)["positions"])
        np.testing.assert_allclose(first, aligned, atol=0.025)
        self.assertGreater(np.max(np.abs(raw - first)), 10)

    def test_cached_bonds_match_reference_on_branch_and_ring(self):
        from MDAnalysis.lib.mdamath import make_whole, triclinic_vectors

        u = mda.Universe.empty(6, trajectory=True)
        u.add_TopologyAttr("bonds", [(0, 1), (1, 2), (1, 3), (3, 4), (4, 5), (5, 1)])
        fragment = u.atoms.fragments[0]
        tree = reader.BondTree(fragment)
        local = np.array(
            [
                [0, 0, 0],
                [0.5, 0, 0],
                [0.5, 0.7, 0],
                [0.5, 0, 0.7],
                [1, 0, 0.7],
                [1, 0, 0],
            ]
        )
        for gamma in [90, 60, 110]:
            dim = np.array([10, 11, 12, 90, 90, gamma])
            box = triclinic_vectors(dim)
            for shift in [np.array([9.8, 10.8, 11.8]), np.array([-1, 2, 13])]:
                fractional = (local + shift) @ np.linalg.inv(box)
                raw = (fractional - np.floor(fractional)) @ box
                u.dimensions = dim
                u.atoms.positions = raw
                make_whole(fragment, inplace=True)
                expected = fragment.positions.copy()
                fragment.positions = raw
                tree.whole(dim)
                np.testing.assert_allclose(fragment.positions, expected, atol=0.001)

    def test_reference_identity_check_handles_repartitioned_hydrogen_masses(self):
        path = Path(__file__).with_name("validate_reference.py")
        spec = importlib.util.spec_from_file_location("validator", path)
        validator = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(validator)
        u = mda.Universe.empty(
            4, n_residues=1, n_segments=1, atom_resindex=[0] * 4, residue_segindex=[0]
        )
        u.add_TopologyAttr("names", ["CA", "HN", "CB", "HB"])
        u.add_TopologyAttr("masses", [10.0, 3.024, 10.0, 3.024])
        u.add_TopologyAttr("segids", ["A"])
        verified = validator.check_reference_groups(u, {"heavy": [0, 2]}, ["heavy"])
        self.assertEqual(verified[0]["heavy_atoms"], 2)
        with self.assertRaises(AssertionError):
            validator.check_reference_groups(u, {"heavy": [0, 1, 2, 3]}, ["heavy"])

    def test_rotation(self):
        mobile = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], float)
        turn = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]], float)
        ref = mobile @ turn + 3
        rot = reader.rotation(mobile, ref)
        np.testing.assert_allclose(
            (mobile - mobile.mean(0)) @ rot, ref - ref.mean(0), atol=1e-10
        )
        self.assertAlmostEqual(np.linalg.det(rot), 1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
