import unittest
from itertools import product

from analyze import Series, intersect, merge, quantile, validate_cases


class ReplayTests(unittest.TestCase):
    def test_overlap_is_union_clipped_to_the_stage(self):
        faults = merge([(11, 13), (3, 8), (6, 10), (5, 5)])
        waits = merge([(2, 4), (7, 12)])
        overlap = Series(intersect(faults, waits))
        self.assertEqual(overlap.overlap(0, 20), 5)
        self.assertEqual(overlap.overlap(4, 11), 3)
        self.assertEqual(overlap.overlap(10, 11), 0)

    def test_nearest_rank(self):
        self.assertEqual(quantile(range(1, 22), 95), 20)
        self.assertEqual(quantile(range(1, 5), 50), 2)

    def test_expected_rounds_include_a_single_warmup(self):
        rows = [dict(round=i, source=s, layout='dense', mode=m)
                for i, s, m in product(range(3), ('direct', 'staged'), ('hot', 'cold'))]
        validate_cases(rows, 2)
        for invalid in (rows[:-4], rows[4:], rows + rows[:1], rows[1:] + rows[1:2]):
            with self.assertRaises(ValueError):
                validate_cases(invalid, 2)

    def test_followup_requires_both_layouts(self):
        rows = [dict(round=i, source='direct', layout=l, mode=m, t_late=1)
                for i, l, m in product(range(2), ('merged', 'split'), ('hot', 'cold'))]
        validate_cases(rows, 1)
        with self.assertRaises(ValueError):
            validate_cases([r for r in rows if r['layout'] == 'merged'], 1)


if __name__ == '__main__':
    unittest.main()
