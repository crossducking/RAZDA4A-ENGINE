"""Summarize the texture counters in the same pacing windows as MEM-07."""
import csv
import math
import sys
from pathlib import Path


def rows(path):
    with path.open(encoding="utf-8-sig") as stream:
        for row in csv.DictReader(line for line in stream if line.endswith("\n")):
            yield row


def quantiles(values):
    ordered = sorted(values)
    return tuple(ordered[math.ceil(p * len(ordered) / 100) - 1] for p in (50, 95, 99, 100))


def profile(path):
    gate = list(rows(path / "route-gate.csv"))
    pacing = list(rows(path / "pacing.csv"))
    n = min(len(gate), len(pacing))

    def good(r):
        return int(r["draws"]) >= 3000 and r["mesh_recorded"] == r["presented"] == "1"

    first = next(i for i in range(n - 5) if all(map(good, gate[i:i + 6])))
    t0 = round(1000 * float(gate[first]["t_s"]))
    print("start_ms", t0, "matched_prefix", n, "extra_rows", len(gate)-n, len(pacing)-n)
    points = []
    for i in range(max(first, 1), n):
        g, p, prev = gate[i], pacing[i], gate[i - 1]
        assert g["t_s"] == p["elapsed_s"] and g["draws"] == p["draws"]
        assert int(g["frame"]) - int(prev["frame"]) == 1
        size = int(g["tex_upload_bytes_total"]) - int(prev["tex_upload_bytes_total"])
        count = int(g["tex_uploads_total"]) - int(prev["tex_uploads_total"])
        assert min(size, count) >= 0
        ms = round(1000 * float(g["t_s"])) - t0
        points.append((ms, size, count, int(g["sub_calls"])))
    for start, end in ((10, 110), (40, 60), (90, 110)):
        assert points[-1][0] >= 1000 * end
        selected = [p for p in points if 1000 * start <= p[0] < 1000 * end]
        sizes = [p[1] for p in selected]
        counts = [p[2] for p in selected]
        calls = [p[3] for p in selected]
        print(start, end, "intervals", len(selected), "positive", sum(v > 0 for v in sizes),
              "MiB", round(sum(sizes)/2**20, 3), "operations", sum(counts),
              "mean_KiB_per_count", round(sum(sizes)/sum(counts)/1024, 2) if sum(counts) else None)
        print("p50,p95,p99,max: MiB", [round(v/2**20, 4) for v in quantiles(sizes)],
              "counts", quantiles(counts), "sub_calls", quantiles(calls))
        print("intervals_ge_MiB", {k: sum(v >= k*2**20 for v in sizes) for k in (1, 4, 16, 32, 64)})


if __name__ == "__main__":
    profile(Path(sys.argv[1]))
