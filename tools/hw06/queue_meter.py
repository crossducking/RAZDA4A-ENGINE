"""Apply HW-03 whole-meter alignment to the two walks, including queue starvation."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from audit_gpu_waits import MARK, align, parse, rows, utc


def meter(path, bounds):
    gate = rows(path/'route-gate.csv')
    clock = [round(float(r['t_s'])*1000) for r in gate]
    good = [int(r['draws']) >= 3000 and r['presented'] == r['mesh_recorded'] == '1' for r in gate]
    start = next(i for i in range(len(gate)-5) if all(good[i:i+6]))
    times = [(t-clock[start])/1000 for t in clock]
    with (path/'runtime.log').open(encoding='utf-8', errors='replace') as stream:
        log = [re.sub(r'\x1b\[[0-9;]*m', '', line.strip()) for line in stream if line.endswith('\n')]
    zero = min(utc(line)-int(line.split('SUBMIT_QPC ')[1].split()[4])/1e6
               for line in log if 'SUBMIT_QPC anchor ' in line)+clock[start]/1000
    marks = [j for j, line in enumerate(log) if MARK in line]
    segments = [(utc(log[i])-zero, log[i:j]) for i, j in zip(marks, marks[1:])
                if 4 < utc(log[i])-zero < max(bounds)+3.5]
    summaries = [(t, parse(lines)) for t, lines in segments]
    ends = align(times, summaries)
    for left, right in zip(bounds[::2], bounds[1::2]):
        matched = [(a, b, info[1][0], lines) for a, b, info, (_, lines)
                   in zip(ends, ends[1:], summaries[2:], segments[2:])
                   if left <= times[a] < times[b] < right]
        if not matched:
            raise ValueError('no matched meter window')
        first, last = matched[0][0], matched[-1][1]
        n = last-first
        if sum(b-a for a, b, _, _ in matched) != n:
            raise ValueError('meter gap')
        sums = Counter()
        for a, b, values, lines in matched:
            report, = [line for line in lines if "bytes of submissions' own sent up per frame" in line]
            found = re.search(r"\): ([\d.]+) MB in (\d+) runs, (\d+) words in scatters; ([\d.]+) ms", report)
            for key, val in zip(('mib', 'runs', 'words', 'take_ms'), found.groups()):
                sums[key] += float(val)*(b-a)
            for key in ('idle_ms', 'prep_idle_ms', 'stood_ms', 'read_ms', 'prepare_card_copies_ms',
                        'refresh_ms', 'send_lists_ms', 'copies_fills_ms', 'wait_flights_stage_ms'):
                sums[key] += values[key]*(b-a)
        yield dict(start=left, stop=right, matched_from=times[first], matched_to=times[last],
                   frames=n, reports=len(matched), frame_ms=round(1000*(times[last]-times[first])/n, 3),
                   **{k:round(v/n, 3) for k,v in sums.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('tag')
    parser.add_argument('folder', type=Path)
    parser.add_argument('bounds', type=float, nargs='+')
    args = parser.parse_args()
    if len(args.bounds)%2:
        parser.error('supply pairs of window boundaries')
    results = [dict(run=args.tag, **row) for row in meter(args.folder, args.bounds)]
    writer = csv.DictWriter(sys.stdout, fieldnames=list(results[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(results)
