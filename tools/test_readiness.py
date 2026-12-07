"""Synthetic CPU-02 checks, without the private trace or a Windows machine."""
import json
import unittest

import audit_readiness as audit


def event(name, ts, rid=1, tid=1, dur=0, **other):
    return dict(name=name, ts=ts, dur=dur, tid=tid, ph="X", args={"a": rid}, **other)


def workers():
    return [dict(name="thread_name", tid=i, args={"name": f"victory-list-{i - 1}"})
            for i in range(1, 6)]


def sample():
    events = workers() + [event("a frame ends", 0), event("behind.present", 0)]
    pacing, gate = {}, {}
    ts = 0
    for frame, ms in enumerate([50, 100, 150, 151] + [60] * 8, 1):
        ts += ms * 1000
        title = frame + 1
        events.extend([event("title.present_return", ts - 1, title),
                       event("a frame ends", ts), event("behind.present", ts, title)])
        pacing[frame] = dict(dt_ms=str(ms), draws="7000", elapsed_s=str(ts / 1e6))
        gate[frame] = dict(t_s=pacing[frame]["elapsed_s"], draws="7000",
                           presented="1", mesh_recorded="1", sub_calls="20")
    events.extend([event("submission 1", -5000, tid=0, dur=25000),
                   event("submission 2", 10000, tid=0, dur=10000),
                   event("submission 3", 20000, tid=2, dur=20000),
                   event("thin.dequeue", 0), event("thin.ready", 1000),
                   event("thin.dequeue", 51000), event("thin.ready", ts - 30000),
                   event("thin.dequeue", ts + 30000)])
    return events[::-1], pacing, gate


class Readiness(unittest.TestCase):
    def test_reused_id_consumed_once(self):
        events = [event("thin." + name, i) for i, name in enumerate(
            ["dequeue", "ready", "dequeue", "dequeue", "ready", "dequeue", "ready"])]
        self.assertEqual(audit.pair_ready(events), [(1, 2, 1), (4, 5, 1)])
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            audit.pair_ready([events[1], events[4]])

    def test_boundary_and_tail(self):
        result = audit.analyze(*sample())
        self.assertEqual(result["pacing_bounds"], 12)
        self.assertEqual(result["frames"][0]["gpu_ms"], 20)
        self.assertEqual(result["frames"][0]["group"], "ordinary")
        self.assertEqual(result["groups"]["long"]["eligible"], [5])
        self.assertEqual(result["groups"]["ordinary"]["n"], 9)
        self.assertEqual(result["unmatched_dequeues"], 1)
        self.assertEqual(result["ready_pairs"], 1)
        self.assertEqual(result["over_50ms"], 0)
        self.assertEqual(result["slow_into_tail"], 1)
        self.assertEqual(result["extra_slow_gap_ms"], 30)
        self.assertTrue(all(r["ready_p50_ms"] is None for r in result["frames"]))

    def test_missing_or_ambiguous_clock_mapping(self):
        host = {1: (0, 1), 2: (1000, 1001)}
        for ticks in ({}, {1: {"dt_ms": 1}, 2: {"dt_ms": 1}}, {1: {"dt_ms": 2}}):
            with self.assertRaisesRegex(ValueError, "alignment"):
                audit.verify_pacing(host, ticks)

    def test_reject_bad_gate_and_duplicate_present(self):
        events, pacing, gate = sample()
        gate[3]["draws"] = "6999"
        with self.assertRaisesRegex(ValueError, "host sample"):
            audit.analyze(events, pacing, gate)
        events.append(event("behind.present", 0))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            audit.analyze(events, pacing, gate)

    def test_worker_time_and_wall_time_are_distinct(self):
        events = workers() + [event("thin.translate", 0, tid=t, dur=10000) for t in range(1, 6)]
        events.extend([event("wait", 0, dur=6000, cat="wait"),
                       event("wait", 4000, dur=2000, cat="wait"),
                       event("wait", 4000, tid=2, dur=5000, cat="wait"),
                       event("a long list call", 1000, dur=9000),
                       event("wait", 0, tid=6, dur=10000, cat="wait")])
        coverage = audit.worker_coverage(events, [(2000, 8000)])
        self.assertEqual(coverage["translate_worker_ms"], 30)
        self.assertEqual(coverage["all_translating_ms"], 6)
        self.assertEqual(coverage["wait_worker_ms"], 8)
        self.assertEqual(coverage["any_wait_ms"], 6)
        self.assertEqual(coverage["long_call_worker_ms"], 6)
        with self.assertRaisesRegex(ValueError, "worker count"):
            audit.worker_coverage(events[1:], [])

    def test_manifest_covers_all_inputs(self):
        pins = json.loads(audit.DIGEST.read_text(encoding="utf-8"))
        self.assertRegex(pins["revision"], "^26e36bb[a-f0-9]{33}$")
        self.assertEqual(set(pins["sha256"]), {
            "result.json", "pacing.csv", "route-gate.csv",
            *(f"timeline/timeline.{n}.json" for n in audit.CAPTURES)})
        for value in pins["sha256"].values():
            self.assertRegex(value, "^[a-f0-9]{64}$")
