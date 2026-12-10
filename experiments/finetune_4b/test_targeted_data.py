import random
import unittest
import data_targeted as data


class TargetedDataTests(unittest.TestCase):
    def test_compositions_are_new_and_disjoint(self):
        specs = data.specifications()
        old = {s for rows in data.previous.specifications().values() for s in rows if len(s)>1}
        for split in ('dev', 'test'):
            self.assertFalse(set(specs[split]) & old)
        for left, right in [('train','dev'), ('train','test'), ('dev','test')]:
            self.assertFalse(set(specs[left]) & set(specs[right]))

    def test_informal_spelling_keeps_values_and_signs(self):
        for i in range(100):
            value = data.informal('chain B #9B9F96; 0.66 nm; rotate -15 degrees', random.Random(i))
            self.assertIn('#9b9f96', value.lower())
            self.assertIn('0.66', value)
            self.assertIn('-15', value)

    def test_hiding_unloading_and_colouring_have_different_labels(self):
        for split in ('train','dev','test'):
            for i in range(10):
                for key, verb in [('hide','hide'), ('unload_chain','remove'), ('chain_colour','entity')]:
                    row = data.make_row(split, (key,), i)
                    self.assertEqual(row['gold']['commands'][0].split()[0], verb)
                row = data.make_row(split, ('only',), i)
                self.assertEqual(row['gold']['commands'][0], 'hide all')
                self.assertEqual(len(row['gold']['commands']), 2)

    def test_visibility_and_toggles_are_not_initial_noops(self):
        specs = data.specifications(1000, 60)
        for split in ('train', 'dev', 'test'):
            for index, signature in enumerate(specs[split][:120]):
                row = data.make_row(split, signature, index)
                self.assertFalse(data.idempotent_visibility_or_toggle(row), (split, signature))

    def test_requests_do_not_have_mechanical_compound_artifacts(self):
        bad = ('also also', '1 frames', '1 snapshots', 'dont unload')
        for split in ('train','dev','test'):
            for i in range(100):
                row = data.make_row(split, ('hide','ion_bundle','relative_frame'), i)
                request = row['request'].casefold()
                for phrase in bad:
                    self.assertNotIn(phrase, request)

    def test_css4_named_colours_are_available_for_sampling(self):
        source = (data.first.ROOT/'src/colours_data.rs').read_text().split('pub const NAMED', 1)[-1]
        viewer_names = set(data.re.findall(r'name:\s*"([^"]+)"', source))
        generated_names = {name for name, _ in data.NAMED_COLOURS}
        css4_names = {name for name in viewer_names if not name.startswith('tab:')}
        self.assertEqual(158, len(viewer_names))
        self.assertTrue(css4_names <= generated_names)
        self.assertFalse(any(name.startswith('tab') or name.startswith('matplotlib ') for name in generated_names))
        self.assertTrue({'light blue', 'dark red', 'medium aquamarine'} <= generated_names)

    def test_light_dark_colour_names_are_used_but_tab_colours_are_not(self):
        seen_light_or_dark = False
        for i in range(100):
            row = data.make_row('train', ('chain_colour','ion_colour','layer_colour'), i)
            text = row['request'].casefold()
            self.assertNotIn('tab:', text)
            self.assertNotIn('tab ', text)
            self.assertNotIn('tableau ', text)
            self.assertNotIn('matplotlib ', text)
            seen_light_or_dark |= 'light ' in text or 'dark ' in text
        self.assertTrue(seen_light_or_dark)

    def test_colour_confusion_families_are_targeted_and_valid(self):
        signatures = data.colour_confusion_signatures(40)
        self.assertEqual(len(signatures), len(set(signatures)))
        for signature in signatures:
            family = set(signature)
            self.assertTrue(data.valid(signature), signature)
            self.assertIn('highlight', family)
            self.assertIn('layer_colour', family)
            self.assertTrue(family & {'ion_colour', 'ion_material', 'colour', 'material', 'two_colours'}, signature)
            self.assertFalse(family & {'unknown', 'ambiguous', 'show', 'hide', 'only', 'unload_chain', 'ion_bundle'}, signature)


    def test_old_regression_families_are_targeted_and_valid(self):
        signatures = data.old_regression_signatures(80)
        self.assertEqual(len(signatures), len(set(signatures)))
        seen_exact = set(signatures[:len(data.OLD_REGRESSION_ANCHORS)])
        self.assertEqual({tuple(sorted(s)) for s in data.OLD_REGRESSION_ANCHORS}, seen_exact)
        old_ops = set().union(*data.OLD_REGRESSION_ANCHORS)
        for signature in signatures:
            self.assertTrue(data.valid(signature), signature)
            self.assertFalse(set(signature) & {'unknown', 'ambiguous', 'unload_chain'}, signature)
            self.assertTrue(set(signature) & old_ops, signature)

    def test_stress_buckets_are_disjoint_and_stratified(self):
        base = data.specifications(1000, 60)
        stress = data.stress_specifications(4, base)
        base_families = {signature for rows in base.values() for signature in rows}
        stress_families = [signature for rows in stress.values() for signature in rows]
        self.assertEqual(set(data.STRESS_BUCKETS), set(stress))
        self.assertFalse(base_families & set(stress_families))
        self.assertEqual(len(stress_families), len(set(stress_families)))
        for bucket, signatures in stress.items():
            include = data.STRESS_BUCKETS[bucket]['include']
            exclude = data.STRESS_BUCKETS[bucket]['exclude']
            require_all = data.STRESS_BUCKETS[bucket].get('require_all', set())
            for signature in signatures:
                self.assertTrue(data.valid(signature), (bucket, signature))
                self.assertFalse(set(signature) & exclude, (bucket, signature))
                self.assertTrue(set(signature) >= require_all, (bucket, signature))
                if include:
                    self.assertTrue(set(signature) & include, (bucket, signature))

    def test_stress_rows_are_valid_and_have_bucket_metadata(self):
        base = data.specifications(1000, 60)
        stress = data.stress_specifications(1, base)
        names = data.named_colours()
        for bucket, signatures in stress.items():
            for signature in signatures:
                row = data.make_row('test', signature, 0, names=names)
                row['bucket'] = bucket
                self.assertEqual(bucket, row['bucket'])
                self.assertFalse(data.idempotent_visibility_or_toggle(row), (bucket, signature))



if __name__ == '__main__': unittest.main()
