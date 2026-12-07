"""Cross-check the frozen raw350 walk cohort. Reads local files only, writes stdout."""
import argparse
import csv
from datetime import datetime
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import median
import sys

MANIFEST = Path(__file__).resolve().parents[1] / "benchmarks" / "control.json"
BEGIN, END = 60.75, 115.0
ANSI = re.compile(r"\x1b\[[0-9;]*m")
INPUTS = ("agility_sha256", "route_sha256", "save_inventory_sha256",
          "library_sha256", "warm_fingerprint")
PATH_VARS = {"VICTORY_" + suffix for suffix in (
    "CACHE_DIR", "DATA_DIR", "FILE_PHYSICAL_DIR", "FRAME_TIMES_FILE", "ROUTE_GATE_FILE")}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def rows(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        yield from csv.DictReader(stream)


def utc(value):
    # Both logs are UTC. The runner uses seven fractional digits.
    require(value.endswith("Z"), "timestamp must be UTC")
    return datetime.fromisoformat(value[:-1])


def digest_arm(path):
    digest = hashlib.sha256()
    for name in ("env.json", "result.json", "route120.csv", "pacing.csv",
                 "route-gate.csv", "runtime.log", "../pair-result.json",
                 "../" + ("B" if path.name == "A" else "A") + "/route120.csv"):
        with (path / name).open("rb") as f:
            digest.update(hashlib.file_digest(f, "sha256").digest())
    return digest.hexdigest()


def window(records, field, offset):
    previous = None
    result = []
    for item in records:
        time = float(item[field])
        require(math.isfinite(time) and (previous is None or time >= previous), "clock regression")
        if time >= offset + BEGIN:
            require(previous is not None, "missing start of recording")
            if field == "elapsed_s":
                duration = float(item["dt_ms"])
                # End times are printed in integral milliseconds. Detect missing rows.
                require(0 < duration and abs(1000 * (time - previous) - duration) <= 1.001,
                        "inconsistent frame duration or missing pacing row")
            if time >= offset + END:
                require(result, "empty walk")
                return result
            result.append(item)
        previous = time
    raise ValueError("recording ends before analysis window")


def compare_streams(pacing, gate, offset):
    frames = window(pacing, "elapsed_s", offset)
    signals = window(gate, "t_s", offset)
    require(all(s["presented"] == "1" for s in signals), "unsuccessful Present")
    require(len(frames) == len(signals), "different Present counts")
    for frame, signal in zip(frames, signals):
        require(float(frame["elapsed_s"]) == float(signal["t_s"])
                and int(frame["draws"]) == int(signal["draws"]), "pacing/gate disagreement")
        require(int(signal["pso_live_n"]) == 0, "live PSO on control route")
    return frames, signals


def segment(frames, signals, offset, start):
    """Use event ends for counts, clipped intersections for wall time in slow frames."""
    end = start + 5
    slow_ms = 0
    indices = []
    for i, f in enumerate(frames):
        t = float(f["elapsed_s"]) - offset
        ms = float(f["dt_ms"])
        if start <= t < end:
            indices.append(i)
        if ms > 150:
            slow_ms += max(0, min(t, end) - max(t - ms / 1000, start)) * 1000
    require(indices and indices[0] > 0, "missing window or predecessor")
    before, after = signals[indices[0] - 1], signals[indices[-1]]

    def delta(key):
        value = int(after[key]) - int(before[key])
        require(value >= 0, "cumulative counter reset")
        return value

    return dict(n=len(indices), long_n=sum(float(frames[i]["dt_ms"]) > 150 for i in indices),
                long_ms=round(slow_ms, 3),
                draws=sum(int(signals[i]["draws"]) for i in indices) / len(indices),
                mesh_n=sum(int(signals[i]["mesh_recorded"]) for i in indices),
                drops=delta("dropped_total"), uploads_mib=delta("tex_upload_bytes_total") / 2**20,
                due_end=int(after["tex_due"]))


def stats(frames):
    durations = sorted(float(f["dt_ms"]) for f in frames)
    n = len(frames)
    tail = [ms for ms in durations if ms > 150]
    hypothetical = sum(1000 / 30 if t > 150 else t for t in durations)
    return dict(n=n, fps=n / (END - BEGIN), p50_ms=median(durations),
                p99_ms=durations[math.ceil(.99 * n) - 1], long_n=len(tail),
                long_s=sum(tail) / 1000, draws=sum(int(f["draws"]) for f in frames) / n,
                hypothetical_fps=1000 * n / hypothetical)


def memory(path, start):
    samples = []
    with path.open(encoding="utf-8-sig", errors="replace") as stream:
        for line in stream:
            if "gpu memory heartbeat" not in line:
                continue
            text = ANSI.sub("", line)
            t = (utc(text.split()[0]) - start).total_seconds()
            if BEGIN <= t < END:
                fields = dict(re.findall(r"\b(free_mb|private_mb)=(\d+)", text))
                samples.append((int(fields["free_mb"]), int(fields["private_mb"])))
    require(samples, "no memory samples during walking")
    free, private = zip(*samples)
    return dict(samples=len(samples), free_min=min(free), free_max=max(free),
                private_min=min(private), private_max=max(private))


def check_arm(path, manifest):
    res, env = (read_json(path / name) for name in ("result.json", "env.json"))
    require(res["status"] == "complete" and res["exit_code"] == 0
            and read_json(path.parent / "pair-result.json")["status"] == "complete",
            "incomplete run or pair")
    require(res["source_revision"] == manifest["revision"] and
            res["exe_sha256"] == manifest["exe_sha256"], "unexpected control build")
    require(not (path / "trace-capture.json").exists(), "trace-enabled run")
    require(all(res.get(k) for k in INPUTS) and res.get("accepted_library"), "missing provenance")
    expected = {"FIDELITYFX_FRAMEGEN": "0", "PHASE2_PROFILE": "0", "TEXTURE_LOOK_MS": "350",
                "PORT_CONSTANTS": "1", "PORT_CBV": "1", "STAGE3_INPLACE_TABLES": "1"}
    require(all(env.get("VICTORY_" + k) == v for k, v in expected.items())
            and "VICTORY_TEXTURE_GAMEPLAY_STAGE_MS" not in env, "non-control profile")
    settings = {key: value for key, value in env.items() if key not in PATH_VARS}
    settings["VICTORY_LOG"] = sorted(settings["VICTORY_LOG"].split(","))
    markers = list(rows(path / "route120.csv"))
    require([(m["key"], m["down"]) for m in markers if m["event"] == "key"]
            == [("J", "1"), ("J", "0"), ("W", "1"), ("W", "0")], "invalid input sequence")
    require([m["event"] for m in markers if m["event"] != "key"]
            == ["start", "camera", "walk", "end"] and all(m["foreground"] == "1" for m in markers)
            and float(markers[-1]["elapsed_s"]) >= END, "invalid route")
    start = utc(markers[0]["utc"])
    other = path.parent / ("B" if path.name == "A" else "A")
    peer = next(iter(rows(other / "route120.csv")), None)
    require(peer and peer["event"] == "start" and utc(peer["utc"]) != start, "unknown run order")
    offset = float(markers[0]["pacing_s"])
    frames, signals = compare_streams(rows(path / "pacing.csv"), rows(path / "route-gate.csv"), offset)
    metrics = dict(order=1 if start < utc(peer["utc"]) else 2, **stats(frames),
                   **memory(path / "runtime.log", start))
    metrics["segments"] = {s: segment(frames, signals, offset, s) for s in (66, 71, 76)}
    return metrics, (settings, tuple(res[k] for k in INPUTS))


def audit(root):
    manifest = read_json(MANIFEST)
    runs, reference = {}, None
    for rank, relative in manifest["runs"].items():
        try:
            require(digest_arm(root / relative) == manifest["input_digests"][rank],
                    "the original logs or manifests differ from the audited inputs")
            metrics, provenance = check_arm(root / relative, manifest)
            if reference is None:
                reference = provenance
            require(reference == provenance, "different environment or inputs")
            runs[rank] = metrics
        except OSError as error:
            raise ValueError(f"#{rank}: {error.strerror}") from error
        except (ValueError, KeyError, TypeError, csv.Error) as error:
            raise ValueError(f"#{rank}: {error}") from error
    groups = {}
    for name, order in (("first", 1), ("second", 2), ("all", None)):
        selected = [v for v in runs.values() if order is None or v["order"] == order]
        require(len(selected) == (6 if order is None else 3), "unexpected cohort")
        groups[name] = {key: median(r[key] for r in selected)
                        for key in ("fps", "p50_ms", "p99_ms", "long_n", "long_s", "draws",
                                    "hypothetical_fps")}
    return {"runs": runs, "medians": groups}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="directory containing the original bench120 pairs")
    args = parser.parse_args()
    try:
        print(json.dumps(audit(args.archive), indent=2, allow_nan=False))
    except ValueError as exc:
        sys.exit(f"Invalid evidence: {exc}")
