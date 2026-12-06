"""CPU-01. Compare rounded walk reports and an independent sampled CPU profile."""
import argparse
from bisect import bisect_left
from collections import Counter
import csv
import gzip
import hashlib
import json
from pathlib import Path
import re
from statistics import median
import sys

import audit_walks as walks
from audit_walks import read_json, require, rows, utc

PINS = walks.MANIFEST.with_name("refresh.json")
CHECK = "victory!victory_gpu::shadow::Shadow::nothing_new"
UPDATE = "victory!victory_gpu::host::Batch::update"
WINDOW = (69, 85)
REPORT = re.compile(
    r"refreshes ([\d.]+) in \d+ flushes of (\d+), (\d+) of them known to copy nothing, "
    r"(\d+) on several threads, [\d.]+ one at a time")


def reports(lines, start):
    """Each line is a separately rounded average. Never sum these as raw calls."""
    result = []
    for number, raw in enumerate(lines, 1):
        if "preparing per frame, the submitting thread:" not in raw:
            continue
        line = walks.ANSI.sub("", raw)
        t = (utc(line.split()[0]) - start).total_seconds()
        if not walks.BEGIN <= t < walks.END:
            continue
        match = REPORT.search(line)
        require(match and "VICTORY_LIGHT_REFRESH is on" in line, "unexpected refresh report")
        ms, total, skipped, parallel = match.groups()
        require(int(total) > 0, "empty reporting period")
        result.append(dict(line=number, end_s=t, refresh_ms=float(ms), ranges=int(total),
                           known=int(skipped), parallel=int(parallel)))
    require(result, "no refresh reports in walking window")
    return result


def walk_reports(archive, control):
    result, shares, interior = {}, [], []
    for rank, rel in control["runs"].items():
        root = archive / rel
        require(walks.digest_arm(root) == control["input_digests"][rank], "changed walk input")
        marker = next(rows(root / "route120.csv"))
        require(marker["event"] == "start", "missing route start")
        with (root / "runtime.log").open(encoding="utf-8-sig", errors="replace") as stream:
            lines = reports(stream, utc(marker["utc"]))
        ratios = [100 * r["known"] / r["ranges"] for r in lines]
        shares.extend(ratios)
        # The first report may include activity from before the walking window.
        interior.extend(ratios[1:])
        summary = dict(reports=len(lines), median_known_pct=median(ratios),
            median_refresh_ms=median(r["refresh_ms"] for r in lines),
            parallel_exceeds_total=sum(r["parallel"] > r["ranges"] for r in lines))
        if rank == "14":
            anchor = [r for r in lines if r["line"] == 17661]
            require(len(anchor) == 1, "missing reference report")
            summary["reference"] = anchor[0]
        result[rank] = summary
    require(interior, "not enough reports for boundary check")
    return dict(runs=result, reports=len(shares), median_known_pct=median(shares),
                without_first=dict(reports=len(interior), median_known_pct=median(interior)))


def frame_index(pacing, gate, offset):
    """Use the rounded pacing end and reported duration. Reject clock gaps at lookup."""
    ends, frames = [], []
    prev = None
    for number, tick in enumerate(pacing, 1):
        end = float(tick["elapsed_s"]) - offset
        ms = float(tick["dt_ms"])
        if end < WINDOW[0]:
            prev = end
            continue
        require(prev is not None and end > prev and ms > 0
                and abs((end - prev) * 1000 - ms) <= 1.001, "inconsistent pacing")
        signal = gate[number]
        require(signal["presented"] == "1" and tick["elapsed_s"] == signal["t_s"]
                and tick["draws"] == signal["draws"], "inconsistent gate")
        begin = end - ms / 1000
        group = None
        if (begin >= WINDOW[0] and end <= WINDOW[1] and signal["mesh_recorded"] == "1"
                and 6000 <= int(tick["draws"]) < 9000):
            group = "ordinary" if 50 <= ms < 100 else "long" if ms > 150 else None
        ends.append(end)
        frames.append((begin, group))
        prev = end
        if end >= WINDOW[1]:
            return ends, frames
    raise ValueError("short pacing file")


def count_sample(counter, stack, leaf, submit):
    # Nested tasks can repeat a frame or contain another task. Count a sample once.
    checked, updated = CHECK in stack, UPDATE in stack
    counter["samples"] += 1
    counter["check"] += checked
    counter["leaf"] += leaf == CHECK
    counter["submit"] += submit
    counter["check_submit"] += checked and submit
    counter["update"] += updated
    counter["both"] += checked and updated
    counter["no_stack"] += not stack
    if checked:
        caller = stack[stack.index(CHECK) - 1] if stack[0] != CHECK else ""
        counter["check_wide"] += "shadow::wide_each::" in caller


def profile(stream, index, pid, submit_tid):
    ends, frames = index
    overall = Counter()
    groups = {name: Counter(frames=sum(g == name for _, g in frames))
              for name in ("ordinary", "long")}
    for row in stream:
        t = float(row["route_s"])
        require(int(row["pid"]) == pid and WINDOW[0] <= t < WINDOW[1], "wrong process or time")
        require(row["pid_ownership"] in ("event", "stable-tid"), "unknown process attribution")
        overall["stable_tid"] += row["pid_ownership"] == "stable-tid"
        stack = json.loads(row["stack"])
        require(isinstance(stack, list), "invalid stack")
        args = stack, row["leaf"], int(row["tid"]) == submit_tid
        count_sample(overall, *args)
        i = bisect_left(ends, t)
        if i == len(frames) or t < frames[i][0]:
            overall["outside_ticks"] += 1
            overall["check_outside_ticks"] += CHECK in stack
            continue
        # If millisecond rounding covers a sample twice, keep the earlier end.
        if i + 1 < len(frames) and frames[i + 1][0] <= t:
            overall["ambiguous_ticks"] += 1
            overall["check_ambiguous_ticks"] += CHECK in stack
        begin, group = frames[i]
        if group:
            count_sample(groups[group], *args)
            if min(t - begin, ends[i] - t) <= 0.001:
                groups[group]["edge_samples"] += 1
                groups[group]["edge_checks"] += CHECK in stack
    return dict(overall=overall, groups=groups)


def cpu_profile(archive, control):
    pins = read_json(PINS)
    root = archive / "readiness-results" / pins["capture"]
    for name, expected in pins["sha256"].items():
        with (root / name).open("rb") as f:
            require(hashlib.file_digest(f, "sha256").hexdigest() == expected, "changed CPU input")
    observer = root / "cpu-observer"
    run = read_json(root / "result.json")
    capture = read_json(observer / "capture.json")
    export = read_json(observer / "cpu-export.json")
    env = read_json(root / "env.json")
    require(run["status"] == capture["status"] == "complete" and run["exit_code"] == 0
            and capture["stopped_verified"] and run["pid"] == capture["pid"] == export["pid"]
            and run["revision"] == capture["source_revision"] == control["revision"]
            and run["exe_sha256"] == capture["exe_sha256"] == export["executableHash"] == control["exe_sha256"]
            and run["pdb_sha256"] == export["symbolsHash"] and env["VICTORY_PHASE2_PROFILE"] == "0"
            and env["VICTORY_FIDELITYFX_FRAMEGEN"] == "0", "unexpected CPU run")
    require(export["coverage"] and export["EventsLost"] == export["victoryUnresolved"] == 0
            and export["fallbackThreadsConflicted"] == 0
            and tuple(export["targetWindow"]) == WINDOW
            and capture["interval_before_100ns"] == capture["interval_after_100ns"] == 10000,
            "invalid CPU profile coverage")
    submit = []
    for tag in ("before", "after"):
        snap = read_json(observer / f"snapshot-{tag}.json")
        require(snap["pid"] == run["pid"] and snap["process_started_utc"] == capture["process_started_utc"],
                "snapshot process mismatch")
        matches = [r for r in snap["threads"] if r["name"] == "victory-submit"]
        require(len(matches) == 1, "missing or ambiguous submit thread")
        submit.append(matches[0])
    require(submit[0] == submit[1], "submit thread changed")
    marker = next(rows(root / "route116.csv"))
    require(marker["event"] == "start" and marker["utc"] == capture["route_started_utc"]
            and marker["pacing_s"] == capture["route_pacing_start_s"], "route clock mismatch")
    gate = {int(r["frame"]): r for r in rows(root / "route-gate.csv")}
    index = frame_index(rows(root / "pacing.csv"), gate, float(marker["pacing_s"]))
    with gzip.open(observer / "cpu-raw.csv.gz", "rt", encoding="utf-8-sig", newline="") as stream:
        data = profile(csv.DictReader(stream), index, run["pid"], submit[0]["tid"])
    require(data["overall"]["samples"] == export["samples"]
            and data["overall"]["stable_tid"] == export["fallbackRetained"]
            and export["direct"] + export["fallbackRetained"] == export["samples"]
            and data["overall"]["no_stack"] == export["noStack"], "sample count mismatch")
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="local <PRIVATE_ARCHIVE> directory")
    opts = parser.parse_args()
    try:
        manifest = read_json(walks.MANIFEST)
        print(json.dumps(dict(walks=walk_reports(opts.archive, manifest),
                              cpu=cpu_profile(opts.archive, manifest)), indent=2, allow_nan=False))
    except (OSError, EOFError, ValueError, KeyError, TypeError, csv.Error, StopIteration) as exc:
        sys.exit(f"Invalid evidence: {exc.strerror if isinstance(exc, OSError) else exc}")
