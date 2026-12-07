"""HW-05. Intersect sparse-region diagnostics with complete route116 windows."""
import csv
from datetime import timezone
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import audit_walks as walk
from compare_uploads import frame_metrics, route_evidence
from audit_gpu_waits import utc

SPARSE = re.compile(r'SPARSE_REFRESH active=(true|false) submits=(\d+) holes=(\d+) planned_bytes=(\d+) dirty_in_holes=(\d+)')


def summarize(path):
    result = walk.read_json(path / 'result.json')
    env = walk.read_json(path / 'env.json')
    prep = walk.read_json(path / 'preparation.json')
    warm = walk.read_json(path / 'qualification.json')
    walk.require(result['status'] == 'complete' and result['exit_code'] == 0, 'unfinished route')
    walk.require(prep['exe_sha256'] == warm['exe_sha256'] == result['exe_sha256'], 'binary changed')
    walk.require(warm['status'] == 'qualified' and env['VICTORY_SPARSE_STATS'] == '1'
                 and env['VICTORY_FIDELITYFX_FRAMEGEN'] == '0', 'profile mismatch')
    start, offset, _, _ = route_evidence(path, result)
    # The route reader strips the Z suffix and returns a naive UTC datetime.
    origin = start.replace(tzinfo=timezone.utc).timestamp()
    timeline = list(walk.rows(path / 'route-gate.csv'))
    frames, gate = walk.compare_streams(walk.rows(path/'pacing.csv'), timeline, offset)
    first = timeline.index(gate[0])
    walk.require(first > 0 and all(int(s['pso_live_n']) == 0 for s in timeline
                                   if 0 <= float(s['t_s']) - offset < 116), 'incomplete gate or live PSO')
    previous = timeline[first-1]
    checks = frame_metrics(frames)
    checks['p95_ms'] = sorted(float(f['dt_ms']) for f in frames)[(95*len(frames)-1)//100]
    checks['mesh_n'] = sum(int(g['mesh_recorded']) for g in gate)
    checks['no_draws_n'] = sum(int(g['draws']) == 0 for g in gate)
    checks['pso_n'] = sum(int(g['pso_live_n']) for g in gate)
    checks['min_draws'] = min(int(g['draws']) for g in gate)
    checks['max_due'] = max(int(g['tex_due']) for g in gate)
    for key in ('dropped_total', 'tex_upload_bytes_total', 'tex_uploads_total', 'tex_full_total'):
        checks[key] = int(gate[-1][key]) - int(previous[key])
    for key, value in walk.memory(path / 'runtime.log', start).items():
        checks['memory_' + key] = value
    events, transfers = [], []
    with (path / 'runtime.log').open(encoding='utf8', errors='replace') as f:
        for line in f:
            if 'send::take 15s summary' in line:
                clean = walk.ANSI.sub('', line.strip())
                values = dict(re.findall(r'(direct_mb|total_mb|take_ms)=(\d+)', clean))
                transfers.append((utc(clean) - origin, values))
            if 'SPARSE_REFRESH' not in line:
                continue
            clean = walk.ANSI.sub('', line.strip())
            m = SPARSE.search(clean)
            walk.require(m is not None, 'bad SPARSE_REFRESH')
            active = env['VICTORY_SPARSE_REFRESH'] == '1'
            walk.require((m[1] == 'true') == active, 'toggle did not reach the game')
            events.append((utc(clean) - origin, *map(int, m.groups()[1:])))
    walk.require(len(events) > 1, 'no complete counters')
    def totals(name, subset):
        walk.require(len(subset) > 0, 'no counter coverage in '+name)
        checks[name+'_reports'] = len(subset)
        for i, key in enumerate(('submits','holes','planned_bytes','dirty_in_holes'), 1):
            checks[name+'_'+key] = sum(item[i] for item in subset)
    totals('all', events)
    full = [(a[0],b) for a,b in zip(events,events[1:]) if walk.BEGIN <= a[0] < b[0] < walk.END]
    totals('walk', [item for _, item in full])
    checks['from_s'] = full[0][0]
    checks['to_s'] = full[-1][1][0]
    checks['walk_nonempty'] = sum(item[-1] > 0 for _, item in full)
    take = [(a[0], b) for a, b in zip(transfers, transfers[1:]) if walk.BEGIN <= a[0] < b[0] < walk.END]
    if take:
        checks['take_from_s'], checks['take_to_s'] = take[0][0], take[-1][1][0]
        for key in ('direct_mb', 'total_mb', 'take_ms'):
            checks[key] = sum(int(item[1][key]) for _, item in take)
        around = [b for a, b in zip(events, events[1:]) if
                  a[0] < checks['take_to_s'] and b[0] > checks['take_from_s']]
        walk.require(events[0][0] <= checks['take_from_s'] and events[-1][0] >= checks['take_to_s'],
                     'take not bracketed by sparse counters')
        checks['dirty_surrounding_take'] = sum(item[-1] for item in around)
    return dict(active=int(active), **{k:round(v,4) if isinstance(v,float) else v for k,v in checks.items()})


if __name__ == '__main__':
    output = [summarize(Path(name)) for name in sys.argv[1:]]
    w = csv.DictWriter(sys.stdout, fieldnames=list(output[0]), lineterminator='\n')
    w.writeheader()
    w.writerows(output)
