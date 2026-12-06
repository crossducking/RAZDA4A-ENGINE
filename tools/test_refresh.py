"""CPU-01 fixtures. No capture, PowerShell or live application required."""
from collections import Counter
import json
import unittest

import audit_refresh as audit


def sample(t, stack, tid=3):
    return dict(route_s=str(t), pid="2", tid=str(tid), pid_ownership="stable-tid",
                stack=json.dumps(stack), leaf=stack[-1] if stack else "")


class Refresh(unittest.TestCase):
    def test_report_window_and_separate_counters(self):
        def report(ts):
            return (f"2026-12-06T00:{ts}Z preparing per frame, the submitting thread: "
                    "steps (refreshes 6.4 in 33 flushes of 6471, 5480 of them known to copy nothing, "
                    "6482 on several threads, 0.2 one at a time in 241 (VICTORY_LIGHT_REFRESH is on)")
        lines = [report(t) for t in ("01:00.749", "01:00.750", "01:55.000")]
        start = audit.utc("2026-12-06T00:00:00Z")
        data = audit.reports(lines, start)
        self.assertEqual(len(data), 1)
        self.assertEqual(data[0]["line"], 2)
        self.assertEqual(data[0]["known"], 5480)
        self.assertEqual(data[0]["parallel"], 6482)
        with self.assertRaisesRegex(ValueError, "unexpected"):
            audit.reports([lines[1].replace("is on", "is off")], start)

    def test_sample_is_one_vote_even_with_nested_tasks(self):
        counts = Counter()
        stack = [audit.UPDATE, audit.UPDATE, "shadow::wide_each::job", audit.CHECK, "callee"]
        audit.count_sample(counts, stack, stack[-1], True)
        audit.count_sample(counts, [audit.CHECK + "_other"], "other", False)
        self.assertEqual(counts["samples"], 2)
        for metric in ("both", "update", "check", "check_submit", "check_wide"):
            self.assertEqual(counts[metric], 1)
        self.assertEqual(counts["leaf"], 0)

    def test_clipped_frame_thresholds_and_load(self):
        end = 68_920
        pacing, gate = [], {}
        for i, ms in enumerate([50, 80, 50, 100, 150, 151, 60, 60, 60, 16000], 1):
            end += ms
            fields = dict(elapsed_s=str(end / 1000), dt_ms=str(ms),
                          draws={7: "5999", 8: "9000"}.get(i, "6000"))
            pacing.append(fields)
            gate[i] = dict(t_s=fields["elapsed_s"], draws=fields["draws"],
                           presented="1", mesh_recorded="0" if i == 9 else "1")
        _, frames = audit.frame_index(pacing, gate, 0)
        self.assertEqual([name for _, name in frames],
                         [None, "ordinary", None, None, "long", None, None, None, None])
        gate[3]["draws"] = "6001"
        with self.assertRaisesRegex(ValueError, "inconsistent gate"):
            audit.frame_index(pacing, gate, 0)

    def test_rounding_gap_kept_in_overall_only(self):
        index = ([70.0, 70.2], [(69.9, "ordinary"), (70.0005, "long")])
        data = audit.profile([sample(70, [audit.CHECK]), sample(70.0002, [audit.CHECK]),
                              sample(70.1, [], 7)], index, 2, 3)
        self.assertEqual(data["overall"]["samples"], 3)
        self.assertEqual(data["overall"]["check_outside_ticks"], 1)
        self.assertEqual(data["groups"]["ordinary"]["edge_checks"], 1)
        self.assertEqual(data["groups"]["long"]["no_stack"], 1)
        self.assertEqual(data["groups"]["long"]["check"], 0)
        with self.assertRaisesRegex(ValueError, "wrong process"):
            audit.profile([sample(69.98, [])], index, 9, 3)

    def test_rounding_overlap_uses_earlier_frame_once(self):
        index = ([70.0, 70.2], [(69.9, "ordinary"), (69.9996, "long")])
        data = audit.profile([sample(69.9999, [audit.CHECK])], index, 2, 3)
        self.assertEqual(data["overall"]["check_ambiguous_ticks"], 1)
        self.assertEqual(data["groups"]["ordinary"]["check"], 1)
        self.assertEqual(data["groups"]["long"]["check"], 0)

    def test_capture_inputs_are_pinned(self):
        pins = audit.read_json(audit.PINS)
        self.assertEqual(pins["capture"], "control-c654066-0802")
        self.assertEqual(set(pins["sha256"]), {
            "env.json", "result.json", "pacing.csv", "route116.csv", "route-gate.csv",
            "cpu-observer/capture.json", "cpu-observer/cpu-export.json",
            "cpu-observer/cpu-raw.csv.gz", "cpu-observer/snapshot-before.json",
            "cpu-observer/snapshot-after.json"})
        for digest in pins["sha256"].values():
            self.assertRegex(digest, "^[a-f0-9]{64}$")
