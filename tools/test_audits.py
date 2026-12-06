"""Synthetic coverage for the offline checks. No stand or private archive required."""
import csv
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import audit_memory as memory
import audit_walks as walks


def fixture():
    # Route t=0 is 100s after pacing start. The last row brackets the excluded end.
    frames = [{"elapsed_s": t, "dt_ms": ms, "draws": 7000} for t, ms in
              [(160.70, 10), (160.75, 50), (160.90, 150), (161.1, 200),
               (214.95, 53850), (215.0, 50)]]
    signals = [dict(t_s=f["elapsed_s"], draws=7000, presented="1", pso_live_n="0")
               for f in frames]
    return frames, signals


class Walks(unittest.TestCase):
    def test_offset_and_right_open_window(self):
        frames, _ = walks.compare_streams(*fixture(), 100)
        self.assertEqual([f["elapsed_s"] for f in frames], [160.75, 160.90, 161.1, 214.95])
        s = walks.stats(frames)
        self.assertEqual((s["n"], s["long_n"], s["p50_ms"], s["p99_ms"]), (4, 2, 175, 53850))
        self.assertAlmostEqual(s["fps"], 4 / 54.25)
        self.assertAlmostEqual(s["hypothetical_fps"], 15)

    def test_missing_last_interval_in_both_streams(self):
        a, b = fixture()
        del a[-2], b[-2]
        with self.assertRaisesRegex(ValueError, "missing pacing"):
            walks.compare_streams(a, b, 100)

    def test_truncated_recording(self):
        a, b = fixture()
        with self.assertRaisesRegex(ValueError, "ends before"):
            walks.compare_streams(a[:-1], b, 100)

    def test_refuse_bad_qualification(self):
        for key, value in (("t_s", 160.751), ("presented", "0"), ("draws", 2),
                           ("pso_live_n", 1), ("t_s", 159)):
            a, b = fixture()
            b[1][key] = value
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                walks.compare_streams(a, b, 100)

    def test_clip_pauses_on_both_edges_and_take_counter_deltas(self):
        frames = [dict(elapsed_s=t, dt_ms=ms) for t, ms in
                  [(70.8, 100), (71.1, 300), (75.9, 100), (76.1, 200)]]
        signals = [dict(draws=3000, mesh_recorded=1, dropped_total=i, tex_due=7,
                        tex_upload_bytes_total=i * 2**20) for i in range(4)]
        s = walks.segment(frames, signals, 0, 71)
        self.assertEqual((s["n"], s["long_n"], s["long_ms"]), (2, 1, 200))
        self.assertEqual((s["uploads_mib"], s["drops"], s["due_end"]), (2, 2, 7))

    def test_changed_archive_rejected_before_analysis(self):
        with tempfile.TemporaryDirectory() as td:
            with self.assertRaisesRegex(ValueError, "#6"):
                walks.audit(Path(td))


class Memory(unittest.TestCase):
    def test_private_aliases_and_repeated_requests(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "readiness-results" / "faults-c654066-0927"
            folder = p / "page-faults"
            folder.mkdir(parents=True)
            ctrl = memory.read_json(memory.CONTROL)
            def ts(s):
                return f"2026-01-01T00:00:0{s}.000000Z"
            result = dict(pid=1, exit_code=0, status="complete", route={"t0_utc": ts(0)},
                          revision=ctrl["revision"], exe_sha256=ctrl["exe_sha256"])
            (p / "result.json").write_text(json.dumps(result))
            def region(base, size, kind="MEM_PRIVATE", state=4096, initial=4):
                return dict(allocation_base=hex(base), bytes=size * memory.MIB,
                            type=kind, protection=4, allocation_protection=initial, state=state)
            snapshot = dict(pid=1, sampled_utc=ts(2), finished_utc=ts(3), regions=[
                region(1, 1), region(1, 3), region(1, 8, state=8192),
                region(2, 4, "MEM_MAPPED"), region(3, 32, initial=0x404)])
            (folder / "memory-map.json").write_text(json.dumps(snapshot))
            log = f"{ts(1)} title memory asked for as protection last 0x1+0x400000\n"
            log += log + f"{ts(4)} title memory asked for as protection last 0x3+0x2000000\n"
            (p / "runtime.log").write_text(log)
            with (folder / "faults-retained.csv").open("w", newline="") as f:
                w = csv.writer(f)
                w.writerow(["pid", "route_s", "type", "va_type", "va_allocation_base"])
                w.writerow([1, 5, "transition", "MEM_PRIVATE", "0x3"])
            hashes = {name: hashlib.sha256((p / name).read_bytes()).hexdigest()
                      for name in memory.HASHES}
            with patch.object(memory, "HASHES", hashes):
                s = memory.audit(Path(td))
                self.assertEqual((s["matched_mib"], s["unmatched_mib"]), (4, 32))
                self.assertEqual(s["virtual_mib"]["MEM_MAPPED"], 4)
                self.assertEqual(s["private_0x404_mib"]["at_allocation"], 32)
                self.assertEqual(s["private_0x404_mib"]["both"], 0)
                self.assertEqual(s["events_on_selected_bases_from_earlier_map"], 1)
                (p / "runtime.log").write_text("")
                with self.assertRaisesRegex(ValueError, "incomplete copy"):
                    memory.audit(Path(td))
