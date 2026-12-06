"""Offline CPU-02. Read only the five archived diagnostic captures from 26e36bb."""
import argparse
import csv
import hashlib
import json
import re
import sys
from collections import defaultdict
from functools import reduce
from pathlib import Path
from statistics import median

CAPTURES = (160, 175, 190, 205, 220)
DIGEST = Path(__file__).resolve().parents[1] / "benchmarks" / "readiness.json"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def union(spans):
    out = []
    for lo, hi in sorted(spans):
        if hi <= lo:
            continue
        if out and lo <= out[-1][1]:
            out[-1] = (out[-1][0], max(hi, out[-1][1]))
        else:
            out.append((lo, hi))
    return out


def overlap(a, b):
    """Intersect two sorted unions. Touching endpoints have zero duration."""
    i = j = 0
    out = []
    while i < len(a) and j < len(b):
        lo, hi = max(a[i][0], b[j][0]), min(a[i][1], b[j][1])
        if lo < hi:
            out.append((lo, hi))
        if a[i][1] <= b[j][1]:
            i += 1
        else:
            j += 1
    return out


def duration(spans):
    return sum(hi - lo for lo, hi in spans)


def pair_ready(events):
    """Pair in time order across one file, including its post-marker tail."""
    pending, pairs = {}, []
    for e in events:
        if e["name"] not in ("thin.ready", "thin.dequeue"):
            continue
        rid, ts = e["args"]["a"], e["ts"]
        if e["name"] == "thin.ready":
            require(rid not in pending, "ambiguous ready ID")
            pending[rid] = ts
        elif rid in pending:
            pairs.append((pending.pop(rid), ts, rid))
    return pairs


def verify_pacing(host, pacing):
    """Disambiguate the one-row offset using the bounds of successive host calls."""
    ids = [a for a in host if a - 1 in host]
    require(ids, "no consecutive host presents")

    def fits(offset):
        for a in ids:
            if a + offset not in pacing:
                return False
            ms = float(pacing[a + offset]["dt_ms"])
            low = host[a][0] - host[a - 1][1]
            high = host[a][1] - host[a - 1][0]
            if not low - 1 <= ms * 1000 <= high + 1:
                return False
        return True
    require(fits(-1) and not fits(0), "unverified title/gate alignment")
    return len(ids)


def worker_coverage(events, windows):
    """Wall overlap with worker spans, including any blocking inside those spans."""
    workers = {e["tid"] for e in events if e["name"] == "thread_name"
               and e["args"]["name"].startswith("victory-list-")}
    require(len(workers) == 5, "unexpected worker count")
    translations, waits, calls = defaultdict(list), defaultdict(list), defaultdict(list)
    for e in events:
        if e["tid"] not in workers or e.get("ph") != "X":
            continue
        span = (e["ts"], e["ts"] + e["dur"])
        if e["name"] == "thin.translate":
            translations[e["tid"]].append(span)
        elif e["name"] == "a long list call":
            calls[e["tid"]].append(span)
        elif e.get("cat") == "wait":
            waits[e["tid"]].append(span)
    active = {t: overlap(windows, union(translations[t])) for t in workers}
    waiting = {t: overlap(active[t], union(waits[t])) for t in workers}
    long_calls = {t: overlap(active[t], union(calls[t])) for t in workers}
    return dict(window_ms=duration(windows) / 1000,
                all_translating_ms=duration(reduce(overlap, active.values())) / 1000,
                any_wait_ms=duration(union(s for seq in waiting.values() for s in seq)) / 1000,
                translate_worker_ms=sum(map(duration, active.values())) / 1000,
                long_call_worker_ms=sum(map(duration, long_calls.values())) / 1000,
                wait_in_call_worker_ms=sum(duration(overlap(waiting[t], long_calls[t]))
                                           for t in workers) / 1000,
                wait_worker_ms=sum(map(duration, waiting.values())) / 1000)


def analyze(events, pacing, gate):
    events.sort(key=lambda x: x.get("ts", -1))
    marks = [e for e in events if e["name"] == "a frame ends"]
    require(len(marks) == 13 and len({e["tid"] for e in marks}) == 1, "unexpected frame markers")
    lo, hi = marks[0]["ts"], marks[-1]["ts"]
    returns = [e for e in events if e["name"] == "title.present_return"
               and e["tid"] == marks[0]["tid"] and lo <= e["ts"] <= hi]
    require(len(returns) == 12, "missing return")
    presents = [e for e in events if e["name"] == "behind.present"]
    host = {e["args"]["a"]: (e["ts"], e["ts"] + e["dur"]) for e in presents}
    require(len(host) == len(presents), "duplicate host present")
    checked = verify_pacing(host, pacing)
    gpu = union((e["ts"], e["ts"] + e["dur"]) for e in events
                if e["tid"] == 0 and re.fullmatch(r"submission \d+", e["name"]))
    require(gpu, "missing GPU ranges")
    complete = pair_ready(events)
    pairs = [(a, b, rid) for a, b, rid in complete if lo <= a and b <= hi]
    slow = union((a, b) for a, b, _ in pairs if b - a > 50000)
    # Include known durations across either boundary for a sensitivity check only.
    extended = overlap(union((a, b) for a, b, _ in complete if b - a > 50000), [(lo, hi)])
    unmatched = sum(e["name"] == "thin.dequeue" and lo <= e["ts"] <= hi
                    for e in events) - sum(lo <= b <= hi for _, b, _ in complete)
    frames, ordinary = [], []
    for i, ret in enumerate(returns):
        left, right = marks[i]["ts"], marks[i + 1]["ts"]
        require(left < right and left <= ret["ts"] <= right and right - ret["ts"] <= 10,
                "misaligned title return")
        title = ret["args"]["a"]
        signal, tick = gate[title - 1], pacing[title - 1]
        require((not frames or title == frames[-1]["title"] + 1)
                and title in host and signal["t_s"] == tick["elapsed_s"]
                and signal["draws"] == tick["draws"] and signal["presented"] == "1",
                "missing or inconsistent host sample")
        ms = (right - left) / 1000
        group = "ordinary" if 50 <= ms < 100 else "long" if ms > 150 else "other"
        if group == "ordinary":
            ordinary.append((left, right))
        within = [(b - a) / 1000 for a, b, _ in pairs if left <= a and b <= right]
        window = [(left, right)]
        slow_inside = overlap(slow, window)
        seen = duration(overlap(gpu, window)) / 1000
        empty_slow = (duration(slow_inside) - duration(overlap(gpu, slow_inside))) / 1000
        frames.append(dict(title=title, marker_ms=ms, host_ms=float(tick["dt_ms"]), group=group,
                           draws=int(signal["draws"]), mesh=int(signal["mesh_recorded"]),
                           submits=int(signal["sub_calls"]), gpu_ms=seen,
                           slow_gap_ms=empty_slow, pairs=len(within),
                           ready_p50_ms=median(within) if within else None,
                           ready_max_ms=max(within, default=None)))
    groups = {}
    for name in ("long", "ordinary"):
        rows = [r for r in frames if r["group"] == name]
        if rows:
            total = sum(r["marker_ms"] for r in rows)
            groups[name] = dict(n=len(rows), gaps_pct=100 * (1 - sum(r["gpu_ms"] for r in rows) / total),
                                slow_gaps_pct=100 * sum(r["slow_gap_ms"] for r in rows) / total,
                                eligible=[r["title"] for r in rows
                                          if r["mesh"] == 1 and 6000 <= r["draws"] < 9000])
    return dict(pacing_bounds=checked, ready_pairs=len(pairs),
                unmatched_dequeues=unmatched,
                slow_into_tail=sum(lo <= a < hi < b and b - a > 50000 for a, b, _ in complete),
                extended_slow_ms=duration(extended) / 1000,
                extra_slow_gap_ms=(duration(extended) - duration(slow)
                                   - duration(overlap(extended, gpu)) + duration(overlap(slow, gpu))) / 1000,
                over_50ms=sum(b - a > 50000 for a, b, _ in pairs),
                no_gpu_pct=100 * (1 - duration(overlap(gpu, [(lo, hi)])) / (hi - lo)),
                slow_workers=worker_coverage(events, slow),
                ordinary_workers=worker_coverage(events, union(ordinary)), groups=groups, frames=frames)


def audit(archive):
    root = archive / "readiness-results" / "trace-26e36bb-0756"
    pins = json.loads(DIGEST.read_text(encoding="utf-8"))
    for file, expected in pins["sha256"].items():
        with (root / file).open("rb") as stream:
            require(hashlib.file_digest(stream, "sha256").hexdigest() == expected,
                    f"unexpected or incomplete evidence: {file}")
    meta = json.loads((root / "result.json").read_bytes())
    require(meta["revision"] == pins["revision"] and meta["exit_code"] == 0
            and meta["status"] == "complete" and meta["no_timeline_sampler"], "invalid run")
    with (root / "pacing.csv").open(encoding="utf-8-sig") as stream:
        pacing = dict(enumerate(csv.DictReader(stream), 1))
    with (root / "route-gate.csv").open(encoding="utf-8-sig") as stream:
        gate = {int(row["frame"]): row for row in csv.DictReader(stream)}
    output = {}
    for item in meta["timeline"]["written"]:
        n = item["requested_s"]
        require(n in CAPTURES and n not in output and item["lost"] == 0, "missing or lost events")
        data = (root / "timeline" / f"timeline.{n}.json").read_bytes()
        require(len(data) == item["bytes"], "trace size mismatch")
        output[n] = analyze(json.loads(data)["traceEvents"], pacing, gate)
    require(set(output) == set(CAPTURES), "incomplete series")
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="local <PRIVATE_ARCHIVE> directory")
    try:
        print(json.dumps(audit(parser.parse_args().archive), indent=2, allow_nan=False))
    except (OSError, ValueError, KeyError, TypeError, csv.Error) as exc:
        sys.exit(f"Invalid evidence: {exc.strerror if isinstance(exc, OSError) else exc}")
