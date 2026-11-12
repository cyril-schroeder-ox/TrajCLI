"""Custom initial groups are validated before transferring trajectory atoms."""
import io
import json
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'experiments/local_render'))
from groups import prompt, discovery_source

GROUPS = [dict(label='Protein', expression='protein', count=8, water_atoms=0),
          dict(label='Water', expression='water', count=2, water_atoms=2)]


class PromptTests(unittest.TestCase):
    def test_named_custom_group_combines_with_standard_groups(self):
        seen = []
        def validate(expression):
            seen.append(expression)
            return dict(expression=expression, count=2, water_atoms=0)
        output = io.StringIO()
        result = prompt(GROUPS, validate, io.StringIO('c\nMy atoms\nindex 2 7\n1 3\n'), output)
        self.assertEqual(result, ('(protein) or (index 2 7)', ['Protein', 'My atoms']))
        self.assertEqual(seen, ['index 2 7'])
        self.assertIn('My atoms', output.getvalue())
        self.assertIn('2 atoms', output.getvalue())
        self.assertEqual(len(GROUPS), 2)

    def test_invalid_selection_retries_without_adding_group(self):
        def validate(expression):
            raise ValueError('Selection matches no atoms')
        output = io.StringIO()
        result = prompt(GROUPS, validate, io.StringIO('c\nEmpty\nresname NONE\n1\n'), output)
        self.assertEqual(result, ('(protein)', ['Protein']))
        self.assertIn('Invalid selection', output.getvalue())
        self.assertNotIn('Created Empty', output.getvalue())

    def test_duplicate_name_does_not_validate_or_shadow_standard_group(self):
        def validate(expression):
            self.fail('duplicate name must not reach remote validation')
        result = prompt(GROUPS, validate, io.StringIO('c\nprotein\n\n'), io.StringIO())
        self.assertEqual(result, ('(protein)', ['Protein']))

    def test_cancellation_and_eof(self):
        for answer in ('q\n', '', 'c\n', 'c\nCustom\nq\n'):
            self.assertIsNone(prompt(GROUPS, None, io.StringIO(answer), io.StringIO()))

    def test_numeric_list_cannot_be_used_as_an_unselectable_custom_name(self):
        def validate(expression):
            self.fail('A numeric list is reserved for group numbers')
        result = prompt(GROUPS, validate, io.StringIO('c\n1 2\n1\n'), io.StringIO())
        self.assertEqual(result, ('(protein)', ['Protein']))

    def test_multiple_custom_groups_are_selectable_by_name_without_duplicate_atoms(self):
        def validate(expression):
            return dict(expression=expression, count=1, water_atoms=0)
        result = prompt(GROUPS, validate,
                        io.StringIO('c\nFirst\nindex 0\nc\nSecond\nindex 1\nFirst, Second, First\n'), io.StringIO())
        self.assertEqual(result, ('(index 0) or (index 1)', ['First', 'Second']))


class RemoteValidationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from test_reader import ReaderTests
        cls.fixture = ReaderTests
        cls.fixture.setUpClass()

    @classmethod
    def tearDownClass(cls):
        cls.fixture.tearDownClass()

    def validate(self, expression):
        output = subprocess.check_output([sys.executable, '-c', discovery_source(expression),
                                          str(ROOT), json.dumps([self.fixture.top])], text=True)
        return json.loads(output)

    def test_selection_is_checked_against_actual_topology(self):
        result = self.validate('protein or index 2')
        self.assertEqual(result['custom']['count'], 9)
        self.assertEqual(result['custom']['water_atoms'], 1)
        self.assertEqual(result['custom']['expression'], 'protein or index 2')

    def test_invalid_and_empty_selection_report_errors(self):
        for expression in ('invalid_keyword', 'resname NONEXISTENT'):
            result = self.validate(expression)
            self.assertIn('error', result)
            self.assertNotIn('custom', result)

    def test_custom_selection_loads_only_requested_atoms_with_original_indices(self):
        import numpy as np
        from test_reader import reader
        expression = self.validate('protein or index 2')['custom']['expression']
        selected = reader.Reader(self.fixture.top, self.fixture.xtc, selection=expression, water_cache=False)
        full = reader.Reader(self.fixture.top, self.fixture.xtc, selection='all', water_cache=False, origin=selected.origin)
        expected = [0, 1, 2, 3, 4, 5, 6, 8, 9]
        self.assertEqual(selected.original_indices[selected.selected.indices].tolist(), expected)
        self.assertEqual(len(selected.metadata()['atoms']), len(expected))
        for frame in (0, 15, 5, 0):
            np.testing.assert_allclose(selected.frame(frame)['positions'], np.array(full.frame(frame)['positions'])[expected], atol=1e-6)


if __name__ == '__main__':
    unittest.main()
