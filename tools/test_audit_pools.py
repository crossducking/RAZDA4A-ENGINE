"""Synthetic parser checks; no game data or stand access."""
from datetime import datetime
import unittest

import audit_pools as pools


class PoolParserTests(unittest.TestCase):
    def test_summaries(self):
        kind, fields = pools.parse_counter(
            "copies (VICTORY_UP_QUEUE): 12.5 submissions, 13 ranges, 24.7 MB; "
            "0.0 submissions sent up on the drawing queue")
        self.assertEqual(kind, "UP_QUEUE")
        self.assertEqual(fields["MB_per_frame"], 24.7)
        self.assertEqual(fields["drawing_queue_submissions_per_frame"], 0)
        kind, fields = pools.parse_counter(
            "bytes (VICTORY_SEND_OWN): 19.6 MB in 473 runs, 36831 words in scatters; 1.96 ms")
        self.assertEqual((kind, fields["MB_per_frame"]), ("SEND_OWN", 19.6))
        self.assertEqual(pools.parse_counter("160 MB of texture blocks free; 6 looks"),
                         ("HELD_LEVELS", {"free_texture_blocks_MB": 160.0}))

    def test_heartbeat_and_unknown_fields(self):
        kind, fields = pools.parse_counter(
            "\x1b[32mhost: gpu memory heartbeat pool_tex_mb=5120 in_flight=0\x1b[0m")
        self.assertEqual(kind, "heartbeat")
        self.assertEqual(fields, {"pool_tex_mb": 5120, "in_flight": 0})
        summary = pools.ranges([fields, {"pool_tex_mb": 4608}])
        self.assertEqual(summary["pool_tex_mb"], {"n": 2, "min": 4608, "max": 5120})
        self.assertEqual(summary["in_flight"]["n"], 1)
        self.assertNotIn("send_spare_mb", summary)
        self.assertEqual(pools.ranges([]), {})

    def test_window_boundaries_and_empty_categories(self):
        lines = [f"2026-01-01T00:01:{seconds}Z gpu memory heartbeat in_flight={n}"
                 for seconds, n in (("00.749", 99), ("00.750", 0), ("54.999", 2), ("55.000", 99))]
        result = pools.log_summary(lines, datetime(2026, 1, 1))
        self.assertEqual(result["heartbeat"]["n"], 2)
        self.assertEqual(result["heartbeat"]["fields"]["in_flight"],
                         {"n": 2, "min": 0, "max": 2})
        self.assertEqual(result["UP_QUEUE"], {"n": 0, "fields": {}})

    def test_changed_format_fails(self):
        with self.assertRaises(ValueError):
            pools.parse_counter("(VICTORY_SEND_OWN): unknown")
        self.assertIsNone(pools.parse_counter("unrelated log line"))

    def test_gate_predecessor_and_offset(self):
        rows = [dict(t_s=str(t), tex_uploads_total=str(n), tex_upload_bytes_total=str(n * 1024),
                     tex_full_total="0", tex_due=str(due))
                for t, n, due in ((70, 5, 1), (70.75, 7, 9), (124.999, 10, 4), (125, 99, 99))]
        result = pools.gate_summary(rows, 10)
        self.assertEqual(result["n"], 2)
        self.assertEqual(result["delta"], {"tex_uploads_total": 5,
                         "tex_upload_bytes_total": 5120, "tex_full_total": 0})
        self.assertEqual(result["tex_due"], {"min": 4, "max": 9, "end": 4})
        rows[2]["tex_uploads_total"] = "4"
        with self.assertRaises(ValueError):
            pools.gate_summary(rows, 10)


if __name__ == "__main__":
    unittest.main()
