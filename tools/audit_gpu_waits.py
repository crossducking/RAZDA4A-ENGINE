"""HW-03. Recover whole meter windows in the archived CPU-03 walking runs.

Run with Python 3.11+ and one or more QA directories. Only print aggregates.
Don't try to assign an individual wait to a frame from the logging thread's UTC.
"""
import argparse
import bisect
import csv
import datetime as dt
import json
import re
import sys
from collections import Counter
from pathlib import Path

MARK = "indirect mesh dispatches: the largest"
PLACED = "a copy at its place in a list writes what it reads, or reads or writes what it writes"
WALK = ((10, 110), (40, 60), (90, 110))


def utc(line):
    return dt.datetime.fromisoformat(line[:26]).replace(tzinfo=dt.timezone.utc).timestamp()


def rows(file):
    with file.open(encoding="utf-8-sig") as f:
        return list(csv.DictReader(l for l in f if l.endswith("\n")))


def integer(rate, frames):
    """A count rounded to two decimals is unique for fewer than 100 frames."""
    x = rate * frames
    if not 0 < frames < 100 or abs(round(x) - x) > 0.005 * frames + 1e-7:
        raise ValueError("incompatible rate or ambiguous count")
    return round(x)


def parse(lines):
    def numbers(marker, count):
        found = [line.partition(marker)[2] for line in lines if marker in line]
        if len(found) != 1:
            raise ValueError(f"missing or duplicated meter field {marker!r}")
        v = list(map(float, re.findall(r"\d+\.\d+", found[0])))
        if len(v) != count:
            raise ValueError(f"changed format of {marker!r} ({len(v)} floats)")
        return v

    s = numbers("submissions sent ahead per frame: ", 18)
    w = numbers("by what settled: ", 9)
    step = numbers("steps done on the card instead of waiting for flights, per frame (VICTORY_CARD_STEPS=2): ", 4)
    relay = numbers("the relay per frame (VICTORY_RELAY=1): ", 5)
    fetch = numbers("fetches of card copies' pieces per frame (VICTORY_RELAY_COPY=1): ", 3)
    clock = numbers("the card's clock per frame: ", 3)
    title = numbers("submissions prepared by a thread of ours, per frame (VICTORY_ASYNC_SUBMIT): ", 10)
    up = numbers("on a copy queue per frame (VICTORY_UP_QUEUE): ", 3)
    prep = numbers("preparing per frame, the submitting thread: ", 16)
    blame = []
    for line in lines:
        if "waited for flights, per frame:" in line:
            m = re.search(r"per frame: ([\d.]+) ms in ([\d.]+) waits for (.+?) \+(0x[0-9a-f]+) ", line)
            if m is None:
                raise ValueError("unrecognized reason")
            cause = "placed_fill" if m[3] == "a fill of upload memory" and line.endswith(PLACED) else "other"
            blame.append((cause, int(m[4], 16), float(m[2]), float(m[1])))
    if len(blame) >= 5:
        raise ValueError("possible truncation of the five most expensive wait keys")
    rates = [step[0], step[1], step[3]] + [v[2] for v in blame]
    fields = dict(ahead=s[0], settles=s[1], settle_ms=s[3], read_ms=w[4], nonread_ms=sum(w)-w[4],
                  fence=s[15], texture_check=s[11], fill_check=s[10], fill_gpu=step[0], refused=step[3],
                  relay_fence_ms=relay[2], fetch_stage_ms=relay[3], fetch_copy=fetch[0], fetch_direct=fetch[1],
                  queue_fetch_wait=fetch[2], stood_ms=clock[2], idle_ms=clock[0], prep_idle_ms=clock[1],
                  room_ms=title[4], present_ms=title[5], drain_ms=title[6], upq=up[0],
                  prepare_card_copies_ms=prep[8], refresh_ms=prep[4], copies_fills_ms=prep[6],
                  send_lists_ms=prep[9], wait_flights_stage_ms=prep[12])
    return fields, rates, blame


def align(times, summaries, lag=5.0):
    """All feasible paths. A report is queued at the first Present after 1 s.

    The writer can run several frames late. Use UTC only to prune candidates.
    Require a unique solution, including consistency with rounded count rates.
    """
    if len(summaries) < 3 or not times or any(b < a for a, b in zip(times, times[1:])):
        raise ValueError("insufficient or unordered observations")
    first = summaries[0][0]
    paths = [(i,) for i in range(bisect.bisect_left(times, first-lag), bisect.bisect_right(times, first+.002))]
    for stamp, (_, rates, _) in summaries[1:]:
        valid = []
        for path in paths:
            a = path[-1]
            b = bisect.bisect_left(times, times[a]+.9989, a+1)
            while b < len(times) and times[b-1] <= times[a]+1.002:
                if -.002 <= stamp-times[b] <= lag:
                    try:
                        for r in rates:
                            integer(r, b-a)
                    except ValueError:
                        pass
                    else:
                        valid.append((*path, b))
                b += 1
        if not valid:
            raise ValueError(f"no feasible alignment at {stamp:.3f}")
        paths = valid
    # The initial marker has no preceding denominator. Discard that partial
    # prefix, provided it cannot include any of the requested windows.
    if max(times[p[1]] for p in paths) >= min(w[0] for w in WALK):
        raise ValueError("insufficient pre-roll")
    suffixes = {p[1:] for p in paths}
    if len(suffixes) != 1:
        raise ValueError(f"{len(suffixes)} possible alignments after pre-roll")
    return suffixes.pop()


def report(points, times, start, end, gate, xmem=None):
    selected = [(a, b, data) for a, b, data in points if times[a] >= start and times[b] < end]
    if not selected:
        raise ValueError("no complete windows")
    a0, b0 = selected[0][0], selected[-1][1]
    n = b0-a0
    if sum(b-a for a, b, _ in selected) != n:
        raise ValueError("nonconsecutive meter windows")
    sums, counts, costs = Counter(), Counter(), Counter()
    max_keys = refusals = 0
    for a, b, (fields, rates, blame) in selected:
        refusals += integer(rates[2], b-a)
        for k, v in fields.items():
            sums[k] += v * (b-a)
        max_keys = max(max_keys, len(blame))
        for cause, size, rate, ms in blame:
            counts[cause, size] += integer(rate, b-a)
            costs[cause, size] += ms*(b-a)
    print(f"{start}-{end}s: {times[a0]:.3f}..{times[b0]:.3f} s, {n} frames, {len(selected)} windows, "
          f"{n/(times[b0]-times[a0]):.2f} fps, {n - sum(1 for t in times if start<=t<end)} edge delta")
    print("waits", counts.total(), "keys_max", max_keys, "refusals", refusals,
          "waits/frame", round(counts.total()/n, 4))
    print("attribution", [(k, v, round(costs[k], 2)) for k, v in sorted(counts.items())])
    print("averages", " ".join(f"{k}={v/n:.3f}" for k,v in sums.items()))
    print("times_ms", round(sums["settle_ms"], 2), round(costs.total(), 2), "from gate",
          sum(int(r["sub_calls"]) for r in gate[a0+1:b0+1]), "calls")
    if xmem is not None:
        subset = [cost for i, cost in xmem.items() if a0 < i <= b0]
        print("R01 selected frames",len(subset),"key1_ms",round(sum(subset),2))


def audit(path, writer=None, selected_file=None):
    result = json.loads((path/"result.json").read_text(encoding="utf-8-sig"))
    env = json.loads((path/"env.json").read_text(encoding="utf-8-sig"))
    if not result["exe_sha256"].upper().startswith("512BAC49CC35") or any(
        env.get("VICTORY_"+k) != v for k,v in dict(RELAY="2", RELAY_COPY="1", CARD_STEPS="2",
                                                  PLACED_ORDER="1", SUBMIT_PROBE="1").items()):
        raise ValueError("wrong binary or switches")
    gate, pace = rows(path/"route-gate.csv"), rows(path/"pacing.csv")
    t = [round(float(r["t_s"])*1000) for r in gate]
    good = [r["mesh_recorded"] == r["presented"] == "1" and int(r["draws"]) >= 3000 for r in gate]
    start = next(i for i in range(len(gate)-5) if all(good[i:i+6]))
    times = [(ms-t[start])/1000 for ms in t]
    xmem = None
    if selected_file is not None:
        # The meaning of key1 was established only for this particular capture.
        if t[start] != 95613 or str(env["VICTORY_FILE_PHYSICAL"]) != "1":
            raise ValueError("selected frames belong to R01 only")
        xmem = {}
        for row in rows(selected_file):
            i = int(row["frame"])-1
            if (i in xmem or not 0 <= i < len(pace) or int(gate[i]["frame"]) != i+1
                    or row["draws"] != gate[i]["draws"] or abs(float(row["elapsed"])-t[i]/1000) > .0001
                    or abs(float(row["ms"])-float(pace[i]["dt_ms"])) > .001):
                raise ValueError("wrong or duplicate ETW row")
            xmem[i] = float(row["key1"])
        if len(xmem) != 711:
            raise ValueError("incomplete R01 selection")
    for i, tm in enumerate(times):
        if 0 <= tm < 110 and (gate[i]["t_s"] != pace[i]["elapsed_s"] or gate[i]["draws"] != pace[i]["draws"]
                              or int(gate[i]["frame"])-int(gate[i-1]["frame"]) != 1 or gate[i]["presented"] != "1"):
            raise ValueError("gate/pacing mismatch or missed Present")
    with (path/"runtime.log").open(encoding="utf-8",errors="replace") as f:
        log = [re.sub(r"\x1b\[[\d;]+m", "", line.strip()) for line in f]
    anchors = [utc(l)-int(l.split("SUBMIT_QPC ")[1].split()[4])/1e6 for l in log if "SUBMIT_QPC anchor " in l]
    offset = min(anchors)+t[start]/1000
    markers = [j for j,l in enumerate(log) if MARK in l]+[len(log)]
    summaries = [(utc(log[a])-offset, parse(log[a:b])) for a,b in zip(markers, markers[1:])
                 if 4 < utc(log[a])-offset < 113.5]
    ends = align(times,summaries)
    summaries = summaries[1:]
    if times[ends[-1]] < max(w[1] for w in WALK):
        raise ValueError("truncated walk")
    points = [(a,b,item[1]) for a,b,item in zip(ends,ends[1:],summaries[1:])]
    for a, b, (fields, _, _) in points:
        for key in ("ahead", "upq", "fetch_copy", "fetch_direct", "fill_check", "settles", "queue_fetch_wait"):
            value = fields[key] * (b-a)
            if abs(round(value)-value) > .05*(b-a)+1e-7:
                raise ValueError(f"misaligned rounded counter {key}")
    fallbacks = sum("drawing queue could not wait for the up queue" in line for line in log)
    if writer is not None:
        for (a, b, (fields, rates, blame)), (stamp, _) in zip(points, summaries[1:]):
            if times[a] >= 10 and times[b] < 110:
                reasons = "|".join(f"{key}/{size}/{rate:.2f}/{ms:.1f}" for key, size, rate, ms in blame)
                writer.writerow([t[start],times[a],times[b],b-a,round(1000*(stamp-times[b]), 2),
                                 fields["settle_ms"],fields["stood_ms"],fields["read_ms"],fields["nonread_ms"],
                                 rates[2],reasons,fields["prepare_card_copies_ms"],fields["refresh_ms"],fields["upq"],
                                 fields["fetch_copy"],fields["fetch_direct"],fields["relay_fence_ms"],
                                 fields["fetch_stage_ms"],fields["idle_ms"],fields["prep_idle_ms"]])
        return
    print("t0_ms",t[start],"anchors",len(anchors),"aligned",len(points),"last_clock",round(times[ends[-1]],3),
          "max_lag_ms",round(1000*max(s[0]-times[i] for i,s in zip(ends,summaries) if 10<=times[i]<110),2),
          "upload_cpu_fallback",fallbacks)
    for left,right in WALK:
        report(points,times,left,right,gate,xmem)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--windows", action="store_true", help="emit anonymous meter aggregates as CSV")
    parser.add_argument("--r01-selected", type=Path, help="optional R01 frames-selected.csv for the text summary")
    parser.add_argument("paths", type=Path, nargs="+")
    args = parser.parse_args()
    if args.r01_selected and (args.windows or len(args.paths) != 1):
        parser.error("use --r01-selected with a single R01 directory in text mode")
    output = csv.writer(sys.stdout, lineterminator="\n") if args.windows else None
    if output is not None:
        output.writerow("t0_ms,start_s,end_s,frames,log_delay_ms,settle_ms,stood_ms,read_ms,nonread_ms,"
                        "refusal_rate,reason_bytes_rate_ms,prepare_card_copies_ms,refresh_ms,upq_rate,fetch_copy_rate,"
                        "fetch_direct_rate,relay_fence_ms,fetch_stage_ms,idle_ms,prep_idle_ms".split(","))
    for p in args.paths:
        audit(p, output, args.r01_selected)
