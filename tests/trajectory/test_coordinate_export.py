"""Scientific format/export contracts, including failure cleanup and fixed identity."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
import warnings

import MDAnalysis as mda
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
def load(name, file):
    spec=importlib.util.spec_from_file_location(name, file); module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module
exporter=load('coordinate_export', ROOT/'src/coordinate_export.py')
reader=load('format_reader', ROOT/'src/trajectory_reader.py')


class CoordinateExportTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.root=Path(self.temp.name)
        self.u=mda.Universe.empty(12,n_residues=3,atom_resindex=np.repeat(np.arange(3),4),trajectory=True,velocities=True,forces=True)
        for key, values in dict(names=['N','CA','C','O']*3,elements=['N','C','C','O']*3,resnames=['ALA','GLY','LIG'],resids=[1,2,3],segids=['A'],chainIDs=['A']*12).items(): self.u.add_TopologyAttr(key,values)
        self.top=self.root/'input.pdb';self.trr=self.root/'input.trr';self.frames=[]
        with warnings.catch_warnings():
            warnings.simplefilter('ignore')
            with mda.Writer(str(self.trr),n_atoms=12) as w:
                for i in range(7):
                    self.u.atoms.positions=np.arange(36,dtype=np.float32).reshape(12,3)*.17+i*.31
                    self.u.atoms.velocities=np.ones((12,3),np.float32)*(i+1)
                    self.u.atoms.forces=np.ones((12,3),np.float32)*(i+2)
                    self.u.dimensions=[30,31,32,85,90,95];self.u.trajectory.ts.time=2.5+i*1.5
                    self.frames.append(self.u.atoms.positions.copy());w.write(self.u.atoms)
            with mda.Writer(str(self.top),bonds=None) as w:w.write(self.u.atoms)
    def tearDown(self):self.temp.cleanup()
    def request(self,path,**kw):return dict(topology=str(self.top),trajectories=[str(self.trr)],path=str(self.root/path),first=1,last=5,stride=2,selection='all',**kw)
    def test_roundtrip_all_trajectory_formats_and_mapping(self):
        for suffix in ('xtc','trr','dcd'):
            with self.subTest(suffix=suffix),warnings.catch_warnings():
                warnings.simplefilter('ignore')
                req=self.request('subset.'+suffix,indices=[9,1,6]);result=exporter.export(req)
                manifest=json.loads(Path(result['mapping']).read_text());self.assertEqual(manifest['atom_indices_zero_based'],[1,6,9]);self.assertEqual(result['frames'],3)
                out=mda.Universe(result['topology'],result['path'],to_guess=())
                try:
                    for j,i in enumerate((1,3,5)):
                        ts=out.trajectory[j]
                        np.testing.assert_allclose(ts.positions,self.frames[i][[1,6,9]],atol=.00051 if suffix=='pdb' else 1e-5,rtol=0)
                        np.testing.assert_allclose(ts.dimensions,self.u.dimensions,atol=.0051 if suffix=='pdb' else .0001,rtol=0)
                        if suffix!='pdb':self.assertAlmostEqual(ts.time,2.5+i*1.5,places=5)
                        if suffix=='trr':
                            np.testing.assert_allclose(ts.velocities,i+1,atol=1e-6,rtol=0);np.testing.assert_allclose(ts.forces,i+2,atol=1e-6,rtol=0)
                    self.assertEqual(out.atoms.names.tolist(),['CA','C','CA'])
                finally:out.trajectory.close()
    def test_pdb_given_frame_roundtrip(self):
        req=self.request('frame.pdb');req.update(first=3,last=3)
        result=exporter.export(req);out=mda.Universe(result['path'],to_guess=())
        np.testing.assert_allclose(out.atoms.positions,self.frames[3],atol=.00051,rtol=0)
        np.testing.assert_allclose(out.dimensions,self.u.dimensions,atol=.0051,rtol=0)
        out.trajectory.close()
    def test_gro_standalone_without_masses_preserves_elements_and_units(self):
        path=self.root/'single.gro'
        with mda.Writer(str(path)) as w:w.write(self.u.atoms)
        r=reader.Reader(str(path),str(path),selection='all',pbc='none',water_cache=False,static_scene=True)
        try:
            self.assertEqual([a['element'] for a in r.metadata()['atoms']],['N','C','C','O']*3)
            np.testing.assert_allclose(r.frame(0,arrays=True)['positions'],self.frames[-1]-self.frames[-1].mean(axis=0),atol=.006,rtol=0)
        finally:r.u.trajectory.close()
    def test_gro_single_frame_and_pdb_limits_fail_closed(self):
        req=self.request('one.gro');req.update(first=2,last=2)
        result=exporter.export(req);out=mda.Universe(result['path'],to_guess=())
        np.testing.assert_allclose(out.atoms.positions,self.frames[2],atol=.0051,rtol=0);out.trajectory.close()
        with self.assertRaisesRegex(ValueError,'one frame'):exporter.export(self.request('bad.gro'))
        self.u.residues.resids=[10000,2,3]
        gro=self.root/'large-resid.gro'
        with mda.Writer(str(gro)) as w:w.write(self.u.atoms)
        with self.assertRaisesRegex(ValueError,'PDB field limits'):exporter.export(dict(topology=str(gro),path=str(self.root/'bad.pdb'),selection='all'))
    def test_existing_destination_or_companion_never_changes(self):
        for name in ('exists.xtc','exists.xtc.mapping.json','exists.xtc.atoms.gro'):
            p=self.root/name;p.write_bytes(b'original')
            with self.assertRaises(FileExistsError):exporter.export(self.request('exists.xtc'))
            self.assertEqual(p.read_bytes(),b'original');p.unlink()
    def test_invalid_membership_ranges_cancel_and_cleanup(self):
        for values in (dict(indices=[1,1]),dict(indices=[-1]),dict(first=7),dict(stride=0),dict(selection='name MISSING')):
            req=self.request('bad.xtc');req.update(values)
            with self.assertRaises((ValueError,IndexError)):exporter.export(req)
            self.assertFalse(list(self.root.glob('bad*')))
        cancel=self.root/'cancel';cancel.touch()
        with self.assertRaises(InterruptedError):exporter.export(self.request('cancelled.xtc',cancel=str(cancel)))
        self.assertFalse(list(self.root.glob('cancelled*')))
    def test_sampling_keeps_source_indices_and_times(self):
        req=self.request('sampled.trr',load_stride=2);req.update(first=0,last=3,stride=2)
        result=exporter.export(req);mapping=json.loads(Path(result['mapping']).read_text())
        self.assertEqual([v['source_frame_zero_based'] for v in mapping['frames']],[0,4]);self.assertEqual([v['time_ps'] for v in mapping['frames']],[2.5,8.5])
    def test_reordered_coordinate_input_is_rejected(self):
        path=self.root/'reordered.pdb'
        with mda.Writer(str(path),bonds=None) as w:w.write(self.u.atoms[::-1])
        req=self.request('bad.xtc');req.update(trajectories=[str(path)],first=0,last=0)
        with self.assertRaisesRegex(ValueError,'identities/order'):exporter.export(req)
        self.assertFalse(list(self.root.glob('bad*')))

    def test_nonuniform_dcd_times_leave_no_output(self):
        second=self.root/'second.trr'
        with mda.Writer(str(second),12) as w:
            for i in range(2):self.u.trajectory.ts.time=0+i;w.write(self.u.atoms)
        req=self.request('bad.dcd');req.update(trajectories=[str(self.trr),str(second)],first=0,last=8,stride=1)
        with self.assertRaisesRegex(ValueError,'nonuniform'):exporter.export(req)
        self.assertFalse(list(self.root.glob('bad*')))
    def test_compact_metadata_has_identical_values_and_finite_fallbacks(self):
        r=reader.Reader(str(self.top),str(self.trr),selection='all',pbc='none',water_cache=False)
        try:
            compact=r.metadata(compact=True);expanded=r.metadata()
            self.assertEqual([dict(zip(reader.ATOM_FIELDS,row)) for row in compact['atoms']],expanded['atoms'])
            self.assertLess(len(json.dumps(compact)),len(json.dumps(expanded)))
        finally:r.u.trajectory.close()
