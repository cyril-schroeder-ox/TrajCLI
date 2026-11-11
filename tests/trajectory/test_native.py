"""Exact native/NumPy PBC equivalence, including original fragment ordering."""
import ctypes
import importlib.util
import os
from pathlib import Path
import unittest
from unittest.mock import patch
import numpy as np
import MDAnalysis as mda
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('native_reader_test',ROOT/'src/trajectory_reader.py')
reader=importlib.util.module_from_spec(spec);spec.loader.exec_module(reader)

class NativeTests(unittest.TestCase):
    def test_missing_or_disabled_library_keeps_numpy_available(self):
        with patch.dict(os.environ,{'PROTEINVIEW_NATIVE_PBC':'/nonexistent/proteinview-native'}):
            self.assertIsNone(reader._native_forest_kernel())
        with patch.dict(os.environ,{'PROTEINVIEW_DISABLE_NATIVE':'1'}):
            self.assertIsNone(reader._native_forest_kernel())

    @unittest.skipUnless(os.environ.get('PROTEINVIEW_NATIVE_PBC') and not os.environ.get('PROTEINVIEW_DISABLE_NATIVE'), 'set PROTEINVIEW_NATIVE_PBC to the built library')
    def test_random_forests_triclinic_full_and_interleaved_exact(self):
        rng=np.random.default_rng(412)
        for n in [1,2,17,1025]:
            u=mda.Universe.empty(n,trajectory=True)
            edges=np.array([(i,int(rng.integers(max(0,i-8),i))) for i in range(1,n) if i%37],dtype=np.intp).reshape(-1,2)
            u.add_TopologyAttr('bonds',edges)
            fragments=[u.atoms[f] for f in reader.find_fragments(np.arange(n),edges)]
            # Exercise a forest whose compact order is different from topology order.
            for ordering in [fragments,list(reversed(fragments))]:
                for box in [[30,31,32,90,90,90],[30,31,32,75,83,99]]:
                    forest=reader.BondForest.from_fragments(u,ordering,edges)
                    self.assertIsNotNone(forest.native_kernel)
                    raw=rng.uniform(-90,90,(n,3)).astype(np.float32);u.atoms.positions=raw
                    centers=forest.whole(box);native=u.atoms.positions.copy()
                    forest.native_kernel=None;u.atoms.positions=raw
                    expected=forest.whole(box)
                    np.testing.assert_array_equal(native,u.atoms.positions)
                    np.testing.assert_array_equal(centers,expected)

    @unittest.skipUnless(os.environ.get('PROTEINVIEW_NATIVE_PBC') and not os.environ.get('PROTEINVIEW_DISABLE_NATIVE'), 'set PROTEINVIEW_NATIVE_PBC to the built library')
    def test_invalid_indices_are_rejected_before_writes(self):
        kernel=reader._native_forest_kernel();self.assertIsNotNone(kernel)
        c=ctypes;pointer=c.POINTER(c.c_size_t)
        raw=np.zeros((2,3),np.float64);vectors=np.ones((2,3),np.float64)
        invalid=np.array([0,2],np.intp);roots=np.array([0,0],np.intp)
        pointers=(pointer*1)(invalid.ctypes.data_as(pointer));output=np.full((2,3),87,np.float32)
        status=kernel(2,1,vectors.ctypes.data_as(c.POINTER(c.c_double)),pointers,raw.ctypes.data_as(c.POINTER(c.c_double)),roots.ctypes.data_as(pointer),output.ctypes.data_as(c.POINTER(c.c_float)))
        self.assertEqual(status,-2);np.testing.assert_array_equal(vectors,np.ones((2,3)));self.assertTrue((output==87).all())

    @unittest.skipUnless(os.environ.get('PROTEINVIEW_NATIVE_PBC') and not os.environ.get('PROTEINVIEW_DISABLE_NATIVE'), 'set PROTEINVIEW_NATIVE_PBC to the built library')
    def test_fortran_ordered_timestep_is_canonicalised_without_numerical_changes(self):
        u=mda.Universe.empty(6);u.add_TopologyAttr('bonds',[(i,i+1) for i in range(5)])
        raw=np.arange(18,dtype=np.float32).reshape(6,3)
        u.load_new(np.asfortranarray(raw[None]),format=mda.coordinates.memory.MemoryReader)
        self.assertFalse(u.trajectory.ts.positions.flags.c_contiguous)
        forest=reader.BondForest.from_fragments(u,[u.atoms],u.bonds.indices)
        centers=forest.whole(np.array([30,31,32,75,83,99],np.float32));expected=u.atoms.positions.copy()
        self.assertGreater(forest.native_calls,0)
        u.atoms.positions=raw;forest.native_kernel=None
        reference=forest.whole(np.array([30,31,32,75,83,99],np.float32))
        np.testing.assert_array_equal(u.atoms.positions,expected);np.testing.assert_array_equal(centers,reference)

    def test_sugar_lipid_catalogue_is_exact_and_excludes_ions(self):
        u=mda.Universe.empty(6,n_residues=6,atom_resindex=list(range(6)),trajectory=True)
        u.add_TopologyAttr('names',['C1']*6);u.add_TopologyAttr('resnames',['NAG','BMA','POPC','CLR','CL','CHL'])
        r=object.__new__(reader.Reader);r.original_u=u
        groups={name:atoms for name,expression,atoms in r._catalog()}
        np.testing.assert_array_equal(groups['Sugars'],[0,1]);np.testing.assert_array_equal(groups['Lipids'],[2,3])
        self.assertEqual(len(reader.MOLECULE_NAMES['glycans']['NAG']['colour']),3)

if __name__=='__main__':unittest.main()
