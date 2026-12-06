"""MEM-03. Read the six control walks and two independent window-grid pairs locally."""
import argparse
import csv
import json
from pathlib import Path
import re
from statistics import median
import sys

import audit_walks as walks
from audit_walks import BEGIN, END, read_json, require, rows, utc

GRID = walks.MANIFEST.with_name("window-grid.json")
MIB = 1 << 20
HEADER = "bytes of host copies over the bus per frame:"
ROW = re.compile(r"(0x[\da-f]+)\+(0x[\da-f]+): ([\d.]+) MB up in (\d+) different pieces, "
                 r"([\d.]+) MB fetched in (\d+), (\d+) of them both ways")
ALLOC = re.compile(r"title memory asked for as protection (0x[\da-f]+), kind (0x[\da-f]+), "
                   r"flags (0x[\da-f]+): \d+ times, \d+ MB, last (0x[\da-f]+)\+(0x[\da-f]+)")
COVER = re.compile(r"memory, windows: the (\d+) MB of windows lie over (\d+) MB")
WARNINGS = ("no upload buffer", "no unordered-access buffer", "no copy queue for what goes up",
            "could not go on the copy queue", "could not wait for the up queue")


def extent(values):
    values = list(values)
    return [min(values), max(values)]


def log_lines(path, start):
    with path.open(encoding="utf-8-sig", errors="replace") as stream:
        for no, line in enumerate(stream, 1):
            if any(key in line for key in (HEADER, "different pieces,", "gpu memory heartbeat",
                                           "title memory asked for", "memory, windows:", *WARNINGS)):
                line = walks.ANSI.sub("", line)
                yield no, (utc(line.split()[0]) - start).total_seconds(), line


def trace_range(groups, allocations):
    """Select within a process. Never expose a title address or join across processes."""
    eligible = [g for prev, g in zip(groups, groups[1:]) if BEGIN <= prev[0] < g[0] < END]
    require(eligible, "missing interior traffic reports")
    for _, _, entries in eligible:
        require(len(entries) == 8 and len({r[:2] for r in entries}) == 8, "incomplete top eight")
    first = next((r for r in eligible[0][2] if r[1] == 4 * MIB and r[2] > 0), None)
    require(first, "no initial 4 MiB upload candidate")
    base, size = first[:2]
    hits = [(i, r) for _, _, entries in eligible
            for i, r in enumerate(entries, 1) if r[:2] == first[:2]]
    covering = []
    for no, protection, kind, flags, at, length in allocations:
        if no < eligible[0][1] and 0 < at <= base and base + size <= at + length:
            covering.append(dict(line=no, protection=hex(protection), kind=hex(kind),
                                 flags=hex(flags), allocation_mib=length / MIB,
                                 offset_mib=(base - at) / MIB))
    return dict(reports=len(eligible), listed=len(hits), ranked_first=sum(i == 1 for i, _ in hits),
                median_up_mb_per_frame=median(r[2] for _, r in hits),
                up_mb_per_frame=extent(r[2] for _, r in hits),
                up_piece_counts=sorted({r[3] for _, r in hits}),
                fetched_piece_counts=sorted({r[5] for _, r in hits}),
                above_4gib=base >= 1 << 32, prior_covering_requests=covering)


def control_report(lines):
    groups, allocations, hearts = [], [], []
    warning_count = 0
    for no, t, line in lines:
        if HEADER in line:
            groups.append((t, no, []))
        elif "different pieces," in line:
            m = ROW.search(line)
            require(m and groups, "invalid traffic row")
            a, length, up, pieces, down, fetched, both = m.groups()
            require(int(both) <= min(int(pieces), int(fetched)), "invalid piece intersection")
            groups[-1][2].append((int(a, 16), int(length, 16), float(up), int(pieces),
                                  float(down), int(fetched)))
        elif "title memory asked for" in line:
            m = ALLOC.search(line)
            require(m, "invalid allocation report")
            allocations.append((no, *(int(x, 16) for x in m.groups())))
        elif "gpu memory heartbeat" in line and BEGIN <= t < END:
            hearts.append({k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line)})
        elif any(message in line for message in WARNINGS):
            warning_count += 1
    require(hearts and all(h["vram_budget_mb"] > 0 for h in hearts), "missing VRAM budget")
    fields = ("shadow_live_mb", "copies_live_mb", "card_windows_mb", "mapped_windows_mb",
              "bvh_card_mb", "card_before_mb", "private_mb")
    # Component readings truncate to MiB and come from separate atomic loads.
    balance = [h["shadow_live_mb"] - sum(h[key] for key in
               ("card_buffers_mb", "card_windows_mb", "mapped_windows_mb", "bvh_card_mb"))
               for h in hearts]
    return dict(heartbeats=len(hearts), ranges_mib={k: extent(h[k] for h in hearts) for k in fields},
                balance_mib=extent(balance), exact_balance=balance.count(0),
                vram_pct=extent(100 * h["vram_mb"] / h["vram_budget_mb"] for h in hearts),
                warnings=warning_count, candidate=trace_range(groups, allocations))


def overlap_report(lines):
    """Use a within-report difference, not a difference of medians."""
    observations, warnings = [], 0
    for _, t, line in lines:
        warnings += any(message in line for message in WARNINGS)
        if BEGIN <= t < END and "memory, windows:" in line:
            match = COVER.search(line)
            require(match, "invalid window coverage report")
            size, covered = map(int, match.groups())
            require(size > 0, "empty windows")
            observations.append((size, covered))
    require(observations, "no window coverage reports")
    return dict(reports=len(observations), warnings=warnings,
                window_mib=median(s for s, _ in observations),
                covered_mib=median(c for _, c in observations),
                difference_mib=median(s - c for s, c in observations),
                difference_pct=median(100 * (s - c) / s for s, c in observations))


def grid_arm(path, control):
    meta = read_json(path / "result.json")
    env = read_json(path / "env.json")
    require(meta["source_revision"] == control["revision"] and meta["exe_sha256"] == control["exe_sha256"]
            and meta["status"] == "complete" and meta["exit_code"] == 0
            and read_json(path.parent / "pair-result.json")["status"] == "complete", "wrong grid run")
    require(env["VICTORY_STAGE3_INPLACE_TABLES"] == env["VICTORY_FIDELITYFX_FRAMEGEN"] ==
            env["VICTORY_PHASE2_PROFILE"] == "0", "wrong grid profile")
    markers = list(rows(path / "route120.csv"))
    require(markers[0]["event"] == "start" and markers[-1]["event"] == "end"
            and float(markers[-1]["elapsed_s"]) >= END and all(m["foreground"] == "1" for m in markers),
            "invalid grid route")
    start = utc(markers[0]["utc"])
    peer = path.parent / ("B" if path.name == "A" else "A")
    other = utc(next(rows(peer / "route120.csv"))["utc"])
    require(start != other, "unknown grid order")
    frames, _ = walks.compare_streams(rows(path / "pacing.csv"), rows(path / "route-gate.csv"),
                                      float(markers[0]["pacing_s"]))
    return dict(order=1 if start < other else 2, grid_kib=int(env["VICTORY_WINDOW_KB"]),
                frames=len(frames), **overlap_report(log_lines(path / "runtime.log", start)))


def audit(archive):
    manifest = read_json(walks.MANIFEST)
    controls, grid = {}, {}
    for rank, rel in manifest["runs"].items():
        path = archive / rel
        require(walks.digest_arm(path) == manifest["input_digests"][rank], "control digest mismatch")
        walks.check_arm(path, manifest)
        start = utc(next(rows(path / "route120.csv"))["utc"])
        controls[rank] = control_report(log_lines(path / "runtime.log", start))
    for rel, digest in read_json(GRID).items():
        path = archive / rel
        require(walks.digest_arm(path) == digest, "grid digest mismatch")
        key = path.parent.name.split("-")[-1] + "/" + path.name
        grid[key] = grid_arm(path, manifest)
    require(sorted((r["grid_kib"], r["order"]) for r in grid.values()) ==
            [(1024, 1), (1024, 2), (4096, 1), (4096, 2)], "missing grid or order")
    return dict(control=controls, grid=grid)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="local <PRIVATE_ARCHIVE> directory")
    try:
        print(json.dumps(audit(parser.parse_args().archive), indent=2, allow_nan=False))
    except (OSError, ValueError, KeyError, TypeError, csv.Error, StopIteration) as exc:
        sys.exit(f"Invalid evidence: {exc.strerror if isinstance(exc, OSError) else exc}")
