"""Synthetic MEM-03 checks. No game archives, Windows or stand required."""
import json
import unittest

import audit_buffers as audit


def top(first, size=4):
    return [(first + i * 8 * audit.MIB, size * audit.MIB, 1.54, 48, 0.0, 0, 0)
            for i in range(8)]


def report(t, rows):
    return (t, int(t * 10), rows)


class Buffers(unittest.TestCase):
    def test_no_zero_imputation_or_reused_address_as_same_length(self):
        a = 100 * audit.MIB
        groups = [report(59, []), report(61, top(a * 2)), report(66, top(a)),
                  report(71, top(a, 8)), report(76, top(a * 3)), report(115, top(a))]
        result = audit.trace_range(groups, [])
        self.assertEqual((result["listed"], result["reports"]), (1, 3))
        self.assertEqual(result["median_up_mb_per_frame"], 1.54)
        self.assertEqual(result["prior_covering_requests"], [])

    def test_coverage_requires_the_whole_range_and_a_prior_non_null_allocation(self):
        a = 42 * audit.MIB
        groups = [report(61, []), report(66, top(a))]
        allocs = [(1, 4, 0, 0, 0, a * 2), (2, 4, 0, 0, a, 3 * audit.MIB),
                  (3, 4, 0, 0, a - audit.MIB, 5 * audit.MIB), (700, 4, 0, 0, a, a)]
        result = audit.trace_range(groups, allocs)
        self.assertEqual([hit["line"] for hit in result["prior_covering_requests"]], [3])
        self.assertEqual(result["prior_covering_requests"][0]["offset_mib"], 1)
        self.assertNotIn(str(a), json.dumps(result))

    def test_reject_incomplete_or_repeated_ranks(self):
        valid = top(16 * audit.MIB)
        for bad in (valid[:7], valid[:7] + valid[:1]):
            with self.assertRaisesRegex(ValueError, "top eight"):
                audit.trace_range([report(62, []), report(69, bad)], [])

    def test_traffic_units_and_nested_memory(self):
        lines = [(1, 61, audit.HEADER), (2, 66, audit.HEADER)]
        for n, (base, size, *_) in enumerate(top(32 * audit.MIB), 3):
            lines.append((n, 66, f"{base:#x}+{size:#x}: 1.54 MB up in 48 different pieces, "
                          "0.00 MB fetched in 0, 0 of them both ways"))
        lines += [(11, 70, "gpu memory heartbeat vram_mb=800 vram_budget_mb=1000 "
                   "shadow_live_mb=80 copies_live_mb=92 card_windows_mb=50 card_buffers_mb=20 "
                   "bvh_card_mb=9 card_before_mb=5 mapped_windows_mb=0 private_mb=200"),
                  (12, 120, audit.WARNINGS[2])]
        result = audit.control_report(lines)
        self.assertEqual(result["warnings"], 1)
        self.assertEqual(result["balance_mib"], [1, 1])
        self.assertEqual(result["candidate"]["up_piece_counts"], [48])
        self.assertEqual(result["candidate"]["up_mb_per_frame"], [1.54, 1.54])

    def test_difference_is_paired_within_each_report(self):
        rows = [(61, 110, 90), (66, 200, 180), (71, 190, 120), (115, 1000, 1)]
        result = audit.overlap_report((i, t, f"memory, windows: the {size} MB of windows "
                                       f"lie over {cover} MB") for i, (t, size, cover) in enumerate(rows))
        self.assertEqual(result["reports"], 3)
        self.assertEqual(result["difference_mib"], 20)
        self.assertNotEqual(result["window_mib"] - result["covered_mib"], 20)

    def test_grid_manifest_has_two_complete_pairs(self):
        pins = audit.read_json(audit.GRID)
        self.assertEqual(len(pins), 4)
        parents = {name.rsplit("/", 1)[0] for name in pins}
        self.assertEqual(len(parents), 2)
        for parent in parents:
            for side in ("A", "B"):
                self.assertRegex(pins[f"{parent}/{side}"], r"^[a-f0-9]{64}$")
