"""Summarize pool/texture counters in the verified control walks (local, read-only)."""
import argparse
import json
from pathlib import Path
import re
import sys

import audit_walks as walks


NUMBER = r"(\d+(?:\.\d+)?)"
LOG_COUNTERS = {
    "UP_QUEUE": ("(VICTORY_UP_QUEUE)", re.compile(
        r"\(VICTORY_UP_QUEUE\): " + NUMBER + r" submissions, " + NUMBER
        + r" ranges, " + NUMBER + r" MB; " + NUMBER + r" submissions"),
        ("submissions_per_frame", "ranges_per_frame", "MB_per_frame",
         "drawing_queue_submissions_per_frame")),
    "SEND_OWN": ("(VICTORY_SEND_OWN)", re.compile(
        r"\(VICTORY_SEND_OWN\): " + NUMBER + r" MB in " + NUMBER
        + r" runs, " + NUMBER + r" words in scatters; " + NUMBER + r" ms"),
        ("MB_per_frame", "runs_per_frame", "scatter_words_per_frame", "ms_per_frame")),
    "HELD_LEVELS": ("MB of texture blocks free;", re.compile(
        NUMBER + r" MB of texture blocks free;"), ("free_texture_blocks_MB",)),
}


def parse_counter(line):
    """Return a recognized summary or None; a changed recognized format fails closed."""
    line = walks.ANSI.sub("", line)
    if "gpu memory heartbeat" in line:
        fields = {k: int(v) for k, v in re.findall(r"\b(\w+)=(\d+)\b", line)}
        walks.require(fields, "heartbeat without numeric fields")
        return "heartbeat", fields
    for kind, (marker, pattern, names) in LOG_COUNTERS.items():
        if marker in line:
            match = pattern.search(line)
            walks.require(match is not None, f"unrecognized {kind} format")
            return kind, dict(zip(names, map(float, match.groups())))
    return None


def ranges(samples):
    """Missing fields stay absent; field sample counts expose partial availability."""
    keys = sorted({key for sample in samples for key in sample})
    return {key: {"n": len(values), "min": min(values), "max": max(values)}
            for key in keys
            for values in [[sample[key] for sample in samples if key in sample]]}


def log_summary(lines, start):
    samples = {kind: [] for kind in ("heartbeat", *LOG_COUNTERS)}
    for line in lines:
        line = walks.ANSI.sub("", line)
        # Runtime logs also contain continuation lines without a timestamp.
        parts = line.split(maxsplit=1)
        if not parts or not re.fullmatch(r"\d{4}-\d\d-\d\dT\S+Z", parts[0]):
            continue
        elapsed = (walks.utc(parts[0]) - start).total_seconds()
        if walks.BEGIN <= elapsed < walks.END:
            parsed = parse_counter(line)
            if parsed:
                kind, values = parsed
                samples[kind].append(values)
    return {kind: {"n": len(values), "fields": ranges(values)}
            for kind, values in samples.items()}


def gate_summary(records, offset):
    records = list(records)
    selected = walks.window(records, "t_s", offset)
    before = records[records.index(selected[0]) - 1]
    last = selected[-1]
    delta = {key: int(last[key]) - int(before[key]) for key in
             ("tex_uploads_total", "tex_upload_bytes_total", "tex_full_total")}
    walks.require(all(value >= 0 for value in delta.values()), "texture counter reset")
    due = [int(row["tex_due"]) for row in selected]
    return {"n": len(selected), "delta": delta,
            "tex_due": {"min": min(due), "max": max(due), "end": due[-1]}}


def audit(root):
    walks.audit(root)  # Reuse the complete cohort/provenance/digest validation.
    result = {}
    for rank, relative in walks.read_json(walks.MANIFEST)["runs"].items():
        arm = root / relative
        marker = next(walks.rows(arm / "route120.csv"))
        with (arm / "runtime.log").open(encoding="utf-8-sig", errors="replace") as stream:
            logs = log_summary(stream, walks.utc(marker["utc"]))
        result[rank] = {"logs": logs, "gate": gate_summary(
            walks.rows(arm / "route-gate.csv"), float(marker["pacing_s"]))}
    return {"window_s": [walks.BEGIN, walks.END],
            "notes": ["Log per-frame values are rounded periodic averages; do not sum them.",
                      "HELD_LEVELS free blocks are sampled gauges, not allocation events.",
                      "Heartbeat fields are emitted verbatim; absent fields are unknown.",
                      "spare_scratch_mb is not a measured SEND/UPQ reserve."],
            "runs": result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(audit(args.archive), allow_nan=False))
    except (ValueError, OSError, KeyError) as exc:
        # Avoid disclosing private paths from OS exceptions.
        sys.exit("Invalid evidence: " + (exc.strerror if isinstance(exc, OSError) else str(exc)))
