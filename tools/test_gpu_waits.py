"""No private logs or stand needed. Run with python -m unittest discover -s tools -p test_gpu_waits.py."""
import csv
import unittest
from pathlib import Path

from audit_gpu_waits import align, integer


def summary(stamp, rate):
    return stamp, ({}, [rate], [])


class WaitAudit(unittest.TestCase):
    def test_counts_must_survive_rounding(self):
        self.assertEqual(integer(.16, 19), 3)
        self.assertEqual(integer(.12, 8), 1)
        self.assertRaises(ValueError, integer, .14, 19)
        self.assertRaises(ValueError, integer, .02, 100)

    def test_delayed_writer_cannot_move_a_window(self):
        ts = [4.0, 4.4, 4.7, 5.1, 5.45, 5.8, 6.17, 6.44]
        reports = [summary(4, 0), summary(5.46, .33), summary(6.45, .33)]
        self.assertEqual(align(ts, reports), (3, 6))
        reports[-1] = summary(6.45, .5)
        self.assertRaisesRegex(ValueError, "no feasible", align, ts, reports)

    def test_unresolvable_boundary_fails(self):
        ts = [4, 4.5, 5.01, 5.52, 6.03, 6.54]
        reports = [summary(4.51, 0), summary(5.53, 0), summary(6.55, 0)]
        self.assertRaisesRegex(ValueError, "possible alignments", align, ts, reports)

    def test_anonymous_window_totals(self):
        path = Path(__file__).resolve().parents[1] / "benchmarks" / "hw03.csv"
        with path.open(encoding="utf-8") as f:
            rows = list(csv.DictReader(f))
        for t0, expected in {
            "95613": [(1178, 199, 3109.8), (133, 13, 171.9), (310, 60, 1079.1)],
            "85481": [(878, 142, 1876.5), (86, 3, 55.1), (334, 84, 1181.1)],
        }.items():
            for (lo, hi), (frames, waits, ms) in zip([(10, 110), (40, 60), (90, 110)], expected):
                subset = [r for r in rows if r["t0_ms"] == t0
                          and lo <= float(r["start_s"]) and float(r["end_s"]) < hi]
                self.assertTrue(all(a["end_s"] == b["start_s"] for a, b in zip(subset, subset[1:])))
                self.assertEqual(sum(int(r["frames"]) for r in subset), frames)
                self.assertAlmostEqual(sum(float(r["settle_ms"])*int(r["frames"]) for r in subset), ms)
                self.assertEqual(sum(round(float(r["refusal_rate"])*int(r["frames"])) for r in subset), waits)
                events = 0
                for r in subset:
                    for item in filter(None, r["reason_bytes_rate_ms"].split("|")):
                        cause, size, rate, _ = item.split("/")
                        self.assertEqual(cause, "placed_fill")
                        self.assertIn(int(size), (32, 208, 288, 400))
                        events += round(float(rate)*int(r["frames"]))
                self.assertEqual(events, waits)
