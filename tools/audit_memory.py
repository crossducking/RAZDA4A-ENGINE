"""Reproduce the frozen c654066 virtual address and retained-fault audit. Aggregates only."""
import argparse
from collections import Counter, defaultdict
import csv
from datetime import datetime
import hashlib
import json
from pathlib import Path
import re
import sys

MIB = 1 << 20
GROUPS = (64, 4, 32)
CONTROL = Path(__file__).resolve().parents[1] / "benchmarks" / "control.json"
# Pin the original files, so mixing runs or reading a truncated trace fails closed.
HASHES = {
    "page-faults/memory-map.json": "2c45b4f0b29022a8c612747eca03c24fb56e276af8cb9dac3fc6e60c586104d0",
    "runtime.log": "21a59e56402d6134479424d913ee1fed6d9fdfe7b6697b3cd1d9c39e3cdde1e8",
    "page-faults/faults-retained.csv": "3850f03759a7efa843a92986ec03c1bcc99576676d16f2874c2fae03bc221a0d",
}


def utc(value):
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def read_json(path):
    with path.open(encoding="utf-8-sig") as f:
        return json.load(f)


def audit(archive):
    root = archive / "readiness-results" / "faults-c654066-0927"
    for name, expected in HASHES.items():
        digest = hashlib.sha256()
        with (root / name).open("rb") as f:
            for block in iter(lambda: f.read(MIB), b""):
                digest.update(block)
        if digest.hexdigest() != expected:
            raise ValueError(f"unexpected input or incomplete copy: {name}")

    control, result = read_json(CONTROL), read_json(root / "result.json")
    if any(result[k] != control[k] for k in ("revision", "exe_sha256")):
        raise ValueError("control revision or executable mismatch")
    snapshot = read_json(root / "page-faults/memory-map.json")
    if snapshot["pid"] != result["pid"] or result["exit_code"] != 0 or result["status"] != "complete":
        raise ValueError("invalid process or run status")
    t0 = utc(result["route"]["t0_utc"])
    sampled = utc(snapshot["sampled_utc"])
    committed, private, protections = Counter(), Counter(), defaultdict(set)
    count = 0
    # AllocationProtect at creation is distinct from Protect at sample time.
    initial_404 = current_404 = both_404 = below_tib = 0
    for row in snapshot["regions"]:
        if row["state"] != 4096:  # MEM_COMMIT
            continue
        count += 1
        committed[row["type"]] += row["bytes"]
        if row["type"] == "MEM_PRIVATE":
            base = int(row["allocation_base"], 16)
            private[base] += row["bytes"]
            protections[base].add(row["protection"])
            if row["allocation_protection"] == 0x404:
                initial_404 += row["bytes"]
                if base < 1 << 40:
                    below_tib += row["bytes"]
                if row["protection"] == 0x404:
                    both_404 += row["bytes"]
            if row["protection"] == 0x404:
                current_404 += row["bytes"]

    # XMem reports only selected requests. A matching base and size is evidence
    # of correspondence, not an ownership proof or a residency measurement.
    matched = set()
    large = {base for base, n in private.items() if n == 64 * MIB}
    mentioned, references = set(), Counter()
    with (root / "runtime.log").open(encoding="utf-8") as f:
        for line in f:
            line = re.sub(r"\x1b\[[0-9;]*m", "", line)
            # A mention may describe a consumer. It cannot on its own identify an owner.
            for token in re.findall(r"\b0x[0-9a-fA-F]+\b", line):
                value = int(token, 16)
                if value in large:
                    mentioned.add(value)
                    category = ("traffic" if "victory_gpu::host::traffic" in line
                                else "watch" if "victory_gpu::watch" in line else "other")
                    references[category] += 1
            if "title memory asked for as protection" not in line:
                continue
            if utc(line.split()[0]) > sampled:
                continue
            fields = re.search(r"last (0x[\da-f]+)\+(0x[\da-f]+)", line)
            if not fields:
                raise ValueError("invalid XMem record")
            base, length = (int(x, 16) for x in fields.groups())
            if base in private and private[base] == length:
                matched.add(base)
    remaining = private.keys() - matched
    groups = {n: {a for a in remaining if private[a] == n * MIB} for n in GROUPS}
    selected = set().union(*groups.values())

    by_type, by_mapping = Counter(), Counter()
    earliest, latest, coincident = float("inf"), float("-inf"), 0
    with (root / "page-faults/faults-retained.csv").open(encoding="utf-8-sig", newline="") as f:
        for event in csv.DictReader(f):
            if int(event["pid"]) != result["pid"]:
                raise ValueError("mixed process events")
            time = float(event["route_s"])
            earliest, latest = min(time, earliest), max(time, latest)
            by_type[event["type"]] += 1
            by_mapping[event["va_type"] or "unclassified"] += 1
            if event["va_type"] == "MEM_PRIVATE" and int(event["va_allocation_base"], 16) in selected:
                coincident += 1
    return {
        "map_route_s": [(utc(snapshot[k]) - t0).total_seconds() for k in ("sampled_utc", "finished_utc")],
        "regions": len(snapshot["regions"]), "committed_regions": count,
        "virtual_mib": {k: v / MIB for k, v in committed.items()},
        "private_0x404_mib": {"at_allocation": initial_404 / MIB,
                              "at_query": current_404 / MIB, "both": both_404 / MIB,
                              "at_allocation_below_1_tib": below_tib / MIB,
                              "other_initial": (committed["MEM_PRIVATE"] - initial_404) / MIB},
        "private_bases": len(private), "xmem_matches": len(matched),
        "runtime_hex_64mib": {"bases": len(large), "bases_mentioned": len(mentioned),
                              "mentions": references},
        "matched_mib": sum(private[a] for a in matched) / MIB,
        "unmatched_mib": sum(private[a] for a in remaining) / MIB,
        "unmatched_by_size_mib": {
            n: {"bases": len(bases), "mib": n * len(bases),
                "entirely_0x404": sum(protections[a] == {0x404} for a in bases)}
            for n, bases in groups.items()
        },
        "retained_route_s": [earliest, latest],
        "events": sum(by_type.values()), "by_type": by_type, "by_mapping": by_mapping,
        "events_on_selected_bases_from_earlier_map": coincident,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="directory containing readiness-results")
    try:
        print(json.dumps(audit(parser.parse_args().archive), indent=2, allow_nan=False))
    except (OSError, ValueError, KeyError, TypeError, csv.Error) as exc:
        sys.exit(f"Invalid memory evidence: {exc.strerror if isinstance(exc, OSError) else exc}")
