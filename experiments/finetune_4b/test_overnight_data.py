import copy
import unittest
import data_overnight as data


class OvernightDataTests(unittest.TestCase):
    def test_composition_split(self):
        specs=data.specifications()
        for left,right in [('train','dev'),('train','test'),('dev','test')]:
            self.assertFalse({s for s in specs[left] if len(s)>1}&{s for s in specs[right] if len(s)>1})
        self.assertEqual([len(specs[k]) for k in ['train','dev','test']],[301,36,36])

    def test_intents_and_initial_states(self):
        names=data.second.named_colours()
        for split in ['train','dev','test']:
            for signature in [('ion_bundle',),('chain_colour',),('only',),('two_colours',),('relative_frame','relative_speed'),('layer_colour','unknown')]:
                for index in range(6):
                    row=data.make_row(split,signature,index,0,names)
                    data.audit(row,names)
                    self.assertTrue(row['initial_commands'])
                    self.assertEqual(row['scene']['loaded_atoms'],8)

    def test_colour_scope_rejects_visibility_change(self):
        names=data.second.named_colours()
        row=copy.deepcopy(data.make_row('train',('chain_colour',),0,0,names))
        row['actions'][0]['commands']=['hide all'];row['gold']['commands']=['hide all']
        with self.assertRaises(AssertionError):data.audit(row,names)


if __name__=='__main__':unittest.main()
