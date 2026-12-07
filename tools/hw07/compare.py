"""HW-07. Replay the HW-06 counters on the automatic route with prefetch fixed."""
import argparse
import csv
import hashlib
import re
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from hw06.walk import capture, check, compare, load
from audit_gpu_waits import MARK, align, parse, utc
from compare_uploads import route_evidence


def meters(path, data, enabled):
    with (path/'runtime.log').open(encoding='utf-8-sig', errors='replace') as stream:
        log = [re.sub(r'\x1b\[[0-9;]*m', '', row.strip()) for row in stream if row.endswith('\n')]
    origin = data[8]
    zero = min(utc(line)-int(line.split('SUBMIT_QPC ')[1].split()[4])/1e6
               for line in log if 'SUBMIT_QPC anchor ' in line)+origin
    times = [round(t-origin, 6) for t in data[7]]
    marks = [i for i, line in enumerate(log) if MARK in line]
    segments = [(utc(log[i])-zero, log[i:j]) for i,j in zip(marks, marks[1:])
                if 4 < utc(log[i])-zero < 116.5]
    points = []
    # Align the two phases independently. A report near 51s in B1 cannot
    # be assigned uniquely. Keep the same shorter stationary meter window
    # for every run and still score every Present in the full interval.
    for lo, hi in ((4, 48), (53, 116.5)):
        section = [(t-lo, lines) for t, lines in segments if lo < t < hi]
        summaries = [(t, parse(lines)) for t, lines in section]
        ends = align([t-lo for t in times], summaries)
        points.extend(collect(ends, summaries, section, enabled))
    return points, times


def collect(ends, summaries, section, enabled):
    for a, b, summary, (_, lines) in zip(ends, ends[1:], summaries[2:], section[2:]):
        info = summary[1][0].copy()
        report, = [line for line in lines if "bytes of submissions' own sent up per frame" in line]
        number = re.search(r"\): ([\d.]+) MB in (\d+) runs, (\d+) words in scatters; ([\d.]+) ms", report)
        info['take_per_frame_ms'] = float(number[4])
        info['sent_mib'] = float(number[1])
        jobs, = [x.split('VICTORY_ASYNC_SUBMIT): ')[1] for x in lines if 'submissions prepared by a thread of ours, per frame' in x]
        values = [float(x) for x in re.findall(r'\d+\.\d+', jobs)]
        check(len(values) == 10, 'changed queue meter')
        info.update(jobs=values[0], joined=values[-1], worked_ms=values[3], forced=values[8])
        decisions = [x for x in lines if 'early submit decisions' in x]
        check(len(decisions) == int(enabled), 'mode or logging mismatch')
        counts = {k:int(v) for x in decisions for k,v in re.findall(r'(busy|kept|released)=(\d+)', x)}
        check(not enabled or len(counts) == 3, 'decision fields missing')
        yield a, b, info, counts


def summarize(points, times, left, right):
    chosen = [(a,b,v,c) for a,b,v,c in points if left <= times[a] < times[b] < right]
    check(len(chosen) > 0, 'no matching meter periods')
    first, end = chosen[0][0], chosen[-1][1]
    n = end-first
    check(sum(b-a for a,b,_,_ in chosen) == n, 'gap in meter')
    sums, decisions = Counter(), Counter()
    for a,b,v,c in chosen:
        decisions.update(c)
        for key in ('idle_ms', 'prep_idle_ms', 'stood_ms', 'prepare_card_copies_ms', 'refresh_ms',
                    'send_lists_ms', 'wait_flights_stage_ms', 'take_per_frame_ms', 'sent_mib', 'jobs', 'joined',
                    'worked_ms', 'forced'):
            sums[key] += v[key]*(b-a)
    return dict(meter_start=times[first], meter_end=times[end], meter_n=n,
                frame_ms=round((times[end]-times[first])*1000/n, 3),
                **{key:round(value/n, 3) for key,value in sums.items()},
                **{key:decisions.get(key, '') for key in ('busy','kept','released')})


def analyze(tag, path, stats):
    result = load(path/'result.json')
    prep = load(path/'preparation.json')
    cfg = load(path/'env.json')
    check(result['status']=='complete' and result['exit_code']==0, 'incomplete walk')
    check(result['env_sha256'] == prep['env_sha256'] ==
          hashlib.sha256((path/'env.json').read_bytes()).hexdigest().upper(), 'changed profile')
    enabled = tag.startswith('B')
    check(cfg['VICTORY_EARLY_SUBMIT'] == str(int(enabled)) and cfg['VICTORY_JOIN_PARTS']=='12',
          'wrong mode')
    _, origin, _, _ = route_evidence(path, result)
    # HW-06 uses a leading P to validate prefetch mode and collect its counters.
    data = capture('P'+tag, path, stats)
    check(origin == data[8], 'route origin mismatch')
    periods, times = meters(path, data, enabled)
    for phase, start, stop in [('stationary', 10, 59), ('walk', 60.75, 115)]:
        row = compare(data, start, stop)
        check(row['failed'] == 0 and row['live_pso'] == 0 and row['lost_focus_n'] == 0,
              'present, PSO or focus changed')
        row.update(run=tag, phase=phase, exe=result['exe_sha256'][:12])
        row.update(summarize(periods, times, start, 45 if phase == 'stationary' else stop))
        yield row


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('tag')
    parser.add_argument('folder', type=Path)
    parser.add_argument('stats', type=Path)
    args = parser.parse_args()
    runs = list(analyze(args.tag, args.folder, args.stats))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(runs[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(runs)
