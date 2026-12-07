"""Compare manual walks at the same world-relative times, plus the last scripted reference."""
import argparse
from bisect import bisect_left
from collections import defaultdict
import csv
from datetime import datetime
import json
import math
from pathlib import Path
import re
import statistics as st
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'hw04'))
from analyze import merge, intersect


def check(test, reason):
    if not test:
        raise ValueError(reason)


def rows(src):
    with src.open(encoding='utf-8-sig') as stream:
        yield from csv.DictReader(line for line in stream if line.endswith('\n'))


def load(src):
    return json.loads(src.read_text(encoding='utf-8-sig'))


def ts(value):
    return datetime.fromisoformat(value).timestamp()


def read_log(folder, zero):
    anchors, spans, notes, takes, senders, hz = [], [], [], [], set(), set()
    with (folder/'runtime.log').open(encoding='utf-8-sig', errors='replace') as stream:
        for line in stream:
            if 'SUBMIT_PROBE qpc_hz=' in line:
                hz.add(int(re.search(r'qpc_hz=(\d+)', line)[1]))
            if 'SUBMIT_QPC ' in line:
                name, *nums = re.sub(r'\x1b\[[0-9;]*m', '', line).split('SUBMIT_QPC ')[1].split()[:6]
                tid, a, b, group, lost = map(int, nums)
                check(lost == 0 and a <= b, 'incomplete submit spans')
                if name == 'anchor':
                    anchors.append((group, a))
                else:
                    if name == 'submit':
                        senders.add(tid)
                    spans.append((tid, name, a, b))
            if 'direct reads 15s coverage' in line or 'send::take 15s summary' in line:
                line = re.sub(r'\x1b\[[0-9;]*m', '', line)
                fields = {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', line)}
                if 'samples' in fields:
                    check(fields['burst_requests'] == 0, 'burst was requested')
                    notes.append((ts(line.split()[0]) - zero, fields))
                else:
                    takes.append((ts(line.split()[0]) - zero, fields))
    check(hz == {10000000} and len(senders) == 1, 'clock or producer changed')
    by_stage = defaultdict(list)
    for tid, name, a, b in spans:
        if tid in senders:
            by_stage[name].append((a, b))
    return anchors, by_stage, notes, takes


def capture(tag, folder, samples):
    cfg = load(folder/'env.json')
    result = load(folder/'result.json')
    prep = load(folder/'preparation.json')
    warm = load(folder/'qualification.json')
    check(result['exe_sha256'] == prep['exe_sha256'] == warm['exe_sha256'], 'build changed')
    check(warm['ready'] == 5048 and warm['status'] == 'qualified', 'bad warm state')
    check(cfg['VICTORY_FIDELITYFX_FRAMEGEN'] == '0' and cfg['VICTORY_SUBMIT_PROBE'] == '1', 'wrong capture')
    check(cfg['VICTORY_DIRECT_PREFETCH'] == '1' and cfg['VICTORY_DIRECT_BURST'] == '0'
          if tag.startswith('P') else cfg.get('VICTORY_DIRECT_PREFETCH', '0') == '0', 'mode changed')
    zero = (folder/'pacing.csv').stat().st_birthtime
    pace, gate = list(rows(folder/'pacing.csv')), list(rows(folder/'route-gate.csv'))
    n = min(len(pace), len(gate))
    times = [float(row['elapsed_s']) for row in pace[:n]]
    good = [int(x['draws']) >= 3000 and x['mesh_recorded'] == x['presented'] == '1' for x in gate[:n]]
    world = next(i for i in range(n-5) if all(good[i:i+6]))
    origin = times[world]
    scripted = (folder/'route116.csv').exists()
    route = list(rows(folder/'route116.csv')) if scripted else []
    if scripted:
        check(route[0]['event'] == 'start' and route[-1]['event'] == 'end', 'script truncated')
        origin = float(route[0]['pacing_s'])
    logs = read_log(folder, zero)
    return tag, folder, samples, zero, pace, gate, n, times, origin, scripted, route, logs


def compare(data, start, stop):
    tag, folder, samples, zero, pace, gate, n, times, origin, scripted, route, logs = data
    a, b = origin + start, origin + stop
    check(times[-1] >= b and a < b, f'{tag} available {times[-1]-origin:.3f}s')
    i, j = bisect_left(times, a), bisect_left(times, b)
    check(0 < i < j and j < n, 'missing boundaries')
    for k in range(i-1, j+1):
        check(pace[k]['elapsed_s'] == gate[k]['t_s'] and pace[k]['draws'] == gate[k]['draws'], 'frame mismatch')
        check(abs((times[k]-times[k-1])*1000 - float(pace[k]['dt_ms'])) <= 1.001, 'clock mismatch')
        check(int(gate[k]['frame']) == int(gate[k-1]['frame'])+1, 'missing frame')
        for key in ('tex_upload_bytes_total', 'tex_uploads_total', 'dropped_total', 'tex_full_total'):
            check(int(gate[k][key]) >= int(gate[k-1][key]), 'counter reset')
    focus = ([int(x['foreground']) for x in route if start <= float(x['elapsed_s']) < stop] if scripted
             else [int(x['foreground']) for x in rows(folder/'manual.csv') if a <= ts(x['utc'])-zero < b])
    stats = []
    if samples:
        with samples.open() as stream:
            for line in stream:
                if line.endswith('\n'):
                    rec = json.loads(line)
                    if a <= rec['time']-zero-rec['span']/2 < b:
                        stats.append(rec)
    gates = gate[i:j]
    durations = sorted(float(f['dt_ms']) for f in pace[i:j])
    slow = [d for d in durations if d > 150]

    def delta(name):
        return int(gate[j-1][name])-int(gate[i-1][name])

    def med(fn):
        return round(st.median(fn(x) for x in stats), 2) if stats else None

    def pct(q):
        return durations[math.ceil(len(durations)*q/100)-1]

    out = dict(run=tag, origin_s=origin, start_s=start, end_s=stop, frames=j-i,
               fps=round((j-i)/(stop-start), 3), p50_ms=round(st.median(durations), 3),
               p95_ms=pct(95), p99_ms=pct(99), max_ms=max(durations), long_n=len(slow),
               long_s=round(sum(slow)/1000, 3), focus_n=len(focus), lost_focus_n=focus.count(0),
               failed=sum(x['presented'] != '1' for x in gates),
               mesh=sum(int(x['mesh_recorded']) for x in gates), empty=sum(int(x['draws']) == 0 for x in gates),
               draws=round(st.mean(int(x['draws']) for x in gates), 1), dropped=delta('dropped_total'),
               live_pso=sum(int(x['pso_live_n']) > 0 for x in gates), tex_n=delta('tex_uploads_total'),
               tex_mib=round(delta('tex_upload_bytes_total')/2**20, 2), full=delta('tex_full_total'),
               due_med=st.median(int(x['tex_due']) for x in gates), due_max=max(int(x['tex_due']) for x in gates),
               samples=len(stats), cpu=med(lambda x: x['cpu']), gpu=med(lambda x: x['gpu'].get('3D', 0)),
               ram_free=med(lambda x: x['free']), ram_min=min((x['free'] for x in stats), default=None),
               vram=med(lambda x: x['vram']), shared=med(lambda x: x['shared']),
               pages=med(lambda x: x['pages']), disk_mib_s=med(lambda x: x['busy']/2**20))
    anchors, stages, notes, takes = logs
    local = [(g, v) for g, v in anchors if a-2 <= g/1e6 <= b+2]
    check(len(local) >= 4, 'not enough anchors')
    base = round(st.median(v-g*10 for g, v in local))
    out['residual_ms'] = round(max(abs(v-g*10-base) for g, v in local)/1e4, 4)
    window = [(base+round(a*1e7), base+round(b*1e7))]
    longest = []
    for k in range(i, j):
        ms = float(pace[k]['dt_ms'])
        if ms > 150:
            end = base+round(times[k]*1e7)
            longest.append((end-round(ms*1e4), end))
    groups = {name: stages[name] for name in ('submit', 'send_take')}
    groups['refresh'] = [pair for name, pairs in stages.items() if name.startswith('refresh_') for pair in pairs]
    groups['take_refresh'] = groups['send_take']+groups['refresh']
    groups['window'] = window
    for name in ('window', 'submit', 'send_take', 'refresh', 'take_refresh'):
        spans = intersect(window, merge(groups[name]))
        out[name+'_s'] = round(sum(y-x for x, y in spans)/1e7, 4)
        out[name+'_slow_s'] = round(sum(y-x for x, y in intersect(spans, merge(longest)))/1e7, 4)
    # Only complete reporting periods. Missing coverage lines represent zero probes.
    periods = [(x, y, f) for (x, _), (y, f) in zip(takes, takes[1:]) if a <= x < y <= b]
    out['periods'] = len(periods)
    out['period_s'] = round(sum(y-x for x, y, _ in periods), 3)
    for key in ('direct_mb', 'total_mb', 'take_ms'):
        out[key] = sum(f[key] for _, _, f in periods) if periods else None
    # The diagnostic coverage line immediately precedes the 15s take summary.
    all_notes = [f for t, f in notes if any(x < t <= y for x, y, _ in periods)]
    for key in ('samples', 'missing', 'hint_bytes', 'burst_requests'):
        out['probe_'+key] = sum(f[key] for f in all_notes) if tag.startswith('P') and periods else None
    return out


def worst(data, start, stop, count):
    """Return only relative times and durations for the longest intervals."""
    tag, _, _, _, pace, _, _, times, origin, _, _, logs = data
    anchors, stages, _, _ = logs
    local = [v-g*10 for g, v in anchors if origin+start-2 <= g/1e6 <= origin+stop+2]
    check(len(local) >= 4, 'not enough anchors')
    base = round(st.median(local))
    groups = {name: merge(stages[name]) for name in ('submit', 'send_take')}
    groups['refresh'] = merge([p for name, pairs in stages.items() if name.startswith('refresh_') for p in pairs])
    durations = [(float(pace[k]['dt_ms']), t) for k, t in enumerate(times) if origin+start <= t < origin+stop]
    for duration, t in sorted(durations, reverse=True)[:count]:
        end = base + round(t*1e7)
        frame = [(end-round(duration*1e4), end)]
        costs = {name+'_ms': round(sum(y-x for x,y in intersect(frame, spans))/1e4, 3)
                 for name, spans in groups.items()}
        yield dict(run=tag, end_s=round(t-origin, 3), frame_ms=duration, **costs)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run')
    parser.add_argument('folder', type=Path)
    parser.add_argument('stats', help='JSONL from the 1 Hz sampler, or a dash for scripted runs')
    parser.add_argument('bounds', type=float, nargs='+')
    parser.add_argument('--worst', type=int)
    args = parser.parse_args()
    check(len(args.bounds)%2 == 0, 'pass pairs of start and stop times')
    data = capture(args.run, args.folder, Path(args.stats) if args.stats != '-' else None)
    results = [compare(data, a, b)
               for a, b in zip(args.bounds[::2], args.bounds[1::2])]
    if args.worst:
        if len(args.bounds) != 2:
            parser.error('--worst requires one pair of window boundaries')
        results = list(worst(data, *args.bounds, args.worst))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(results[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(results)
