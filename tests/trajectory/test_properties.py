"""Scientific checks for accessibility geometry and fitted fluctuations."""
import importlib.util
from pathlib import Path
import unittest
import numpy as np

ROOT=Path(__file__).resolve().parents[2]
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
properties=module('properties',ROOT/'src/trajectory_properties.py')
fixture=module('fixture_properties',ROOT/'tests/trajectory/test_reader.py')

class PropertyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):fixture.ReaderTests.setUpClass()
    @classmethod
    def tearDownClass(cls):fixture.ReaderTests.tearDownClass()
    def test_isolated_and_overlapping_spheres(self):
        radius=1.7+1.4
        area=properties.sasa(np.array([[0.,0,0]]),['C'])
        self.assertAlmostEqual(area[0],4*np.pi*radius**2,places=10)
        distance=3.
        pair=properties.sasa(np.array([[0.,0,0],[distance,0,0]]),['C','C'],15360)
        expected=2*np.pi*radius**2+np.pi*radius*distance
        np.testing.assert_allclose(pair,expected,rtol=.002)
        with self.assertRaises(ValueError):properties.sasa(np.zeros((1,3)),['UNSUPPORTED'])
        with self.assertRaises(ValueError):properties.sasa(np.zeros((1,3)),['C'],0)
    def test_full_solute_occludes_hidden_atoms_and_context_is_explicit(self):
        f=fixture.ReaderTests
        r=fixture.reader.Reader(f.top,f.xtc,selection='segid A',water_cache=False)
        narrow=properties.calculate(r,dict(kind='sasa',samples=240),0)
        broad=fixture.reader.Reader(f.top,f.xtc,selection='protein',water_cache=False)
        wide=properties.calculate(broad,dict(kind='sasa',samples=240),0)
        self.assertEqual(narrow['values'],wide['values'])
        self.assertEqual(narrow['details']['frame'],0)
        self.assertEqual(narrow['units'],'fraction')
        self.assertIn('no periodic copies',narrow['details']['environment'])
    def test_visibility_preserves_loaded_atoms_analysis_and_saved_membership(self):
        f=fixture.ReaderTests
        r=fixture.reader.Reader(f.top,f.xtc,selection='protein',water_cache=False)
        initial=r.frame(0,arrays=True)['positions'].copy()
        loaded=r.selected.indices.copy()
        r,hidden=r.set_visibility('segid B',False,0)
        self.assertEqual(len(hidden['positions']),4)
        self.assertEqual(r.metadata()['loaded_atoms'],8)
        self.assertEqual(r.metadata()['hidden_atoms'],4)
        np.testing.assert_array_equal(r.selected.indices,loaded)
        state=r.capture_state()
        result=properties.calculate(r,dict(kind='rmsf',first=0,last=15,stride=1,fit='segid A'),0)
        self.assertTrue(any(c.startswith('B:') for c in result['values']))
        target=properties.calculate(r,dict(kind='rmsf',first=0,last=15,stride=1,fit='segid A',selection='segid A'),0)
        self.assertTrue(all(c.startswith('A:') for c in target['values']))
        self.assertEqual(target['details']['atoms'],4)
        r,empty=r.set_visibility('all',False,0)
        self.assertEqual(len(empty['positions']),0)
        r,full=r.set_visibility('all',True,0)
        np.testing.assert_allclose(full['positions'],initial)
        r,again=r.restore_state(state,target=0)
        self.assertEqual(len(again['positions']),4)
        np.testing.assert_array_equal(r.selected.indices,loaded)
        r,subset=r.reselect('segid B','remove',0)
        self.assertEqual(len(subset['positions']),4)
        r,added=r.reselect('segid B','add',0)
        self.assertEqual(len(added['positions']),4)
        r,shown=r.set_visibility('segid B',True,0)
        self.assertEqual(len(shown['positions']),8)
    def test_fitted_rigid_chain_is_quiet_and_partner_moves(self):
        f=fixture.ReaderTests
        r=fixture.reader.Reader(f.top,f.xtc,selection='protein',water_cache=False)
        result=properties.calculate(r,dict(kind='rmsf',first=0,last=15,stride=1,fit='segid A'),0)
        chains=result['values']
        a=[v for chain,rs in chains.items() if chain.startswith('A:') for codes in rs.values() for v in codes.values()]
        b=[v for chain,rs in chains.items() if chain.startswith('B:') for codes in rs.values() for v in codes.values()]
        self.assertLess(max(a),1e-4)
        self.assertGreater(max(b),.1)
        self.assertEqual(result['details']['frames'],16)
        self.assertEqual(result['units'],'angstrom')
        with self.assertRaises(ValueError):properties.calculate(r,dict(kind='rmsf',first=0,last=0,stride=1),0)
if __name__=='__main__':unittest.main()
