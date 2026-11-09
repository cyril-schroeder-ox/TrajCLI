import importlib.util
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('inputs', ROOT/'scripts/proteinview_inputs.py')
inputs = importlib.util.module_from_spec(spec); spec.loader.exec_module(inputs)

class InputPathTests(unittest.TestCase):
    def test_recursive_wildcards_question_marks_natural_order_and_canonical_deduplication(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)
            for name in ('rep10/a.xtc','rep2/a.xtc','rep1/a.xtc','notes.txt'):
                p=root/name;p.parent.mkdir(exist_ok=True);p.write_text('fixture')
            (root/'alias.xtc').symlink_to(root/'rep2/a.xtc')
            expected=[str((root/f'rep{i}/a.xtc').resolve()) for i in (1,2,10)]
            self.assertEqual(inputs.resolve_trajectories([str(root/'rep*/a.xtc')]),expected)
            self.assertEqual(inputs.resolve_trajectories([str(root/'rep2/a.xtc'),str(root/'rep*/a.xtc')]),[expected[1],expected[0],expected[2]])
            self.assertEqual(inputs.resolve_trajectories([str(root/'rep?/a.xtc')]),expected[:2])
            self.assertEqual(set(inputs.resolve_trajectories([str(root/'**/**')])),set(expected))
            self.assertEqual(inputs.resolve_trajectories([str(root/'alias.xtc')],exclude=[expected[1]]),[])
            with self.assertRaises(ValueError):inputs.resolve_trajectories([str(root/'none*.xtc')])
