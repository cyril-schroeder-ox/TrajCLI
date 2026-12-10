"""Small regression checks for the expanded synthetic labels."""
import copy
import unittest
import data_compound as data


class Labels(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.names=data.named_colours()

    def test_split_compositions_are_disjoint(self):
        families=data.families()
        self.assertEqual([len(families[s]) for s in ('train','dev','test')],[250,30,30])
        self.assertFalse(set(families['test']) & data.OLD)

    def test_clause_targets_values_and_units(self):
        specs=data.families()
        for split in specs:
            for i,signature in enumerate(specs[split]):
                for variant in range(4):
                    data.audit(data.row(split,signature,variant,0,self.names),self.names)

    def test_wrong_hide_target_is_detected(self):
        record=data.row('test',('hide',),0,0,self.names)
        target=record['actions'][0]['commands'][0]
        wrong=target.replace('chainID A','chainID Z').replace('chainID B','chainID Z')
        broken=copy.deepcopy(record)
        broken['actions'][0]['commands']=[wrong];broken['gold']['commands']=[wrong]
        with self.assertRaises(AssertionError):data.audit(broken,self.names)


if __name__=='__main__':unittest.main()
