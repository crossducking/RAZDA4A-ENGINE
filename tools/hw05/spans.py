"""Union of long submit-thread QPC spans inside slow Present intervals."""
from collections import defaultdict
import csv
from pathlib import Path
import re
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'hw04'))
import audit_walks as walk
from analyze import merge, intersect
from compare_uploads import route_evidence


def measure(path):
    _, offset, _, _ = route_evidence(path, walk.read_json(path / 'result.json'))
    frames, _ = walk.compare_streams(walk.rows(path / 'pacing.csv'), walk.rows(path / 'route-gate.csv'), offset)
    hz, anchors, spans, senders = set(), [], [], set()
    with (path / 'runtime.log').open(encoding='utf8', errors='replace') as f:
        for line in f:
            if 'SUBMIT_PROBE qpc_hz=' in line:
                hz.add(int(re.search(r'qpc_hz=(\d+)', line)[1]))
            if 'SUBMIT_QPC ' not in line:
                continue
            name, *numbers = walk.ANSI.sub('', line).split('SUBMIT_QPC ')[1].split()[:6]
            tid, a, b, group, lost = map(int, numbers)
            walk.require(lost == 0 and a <= b, 'QPC loss or regression')
            if name == 'anchor':
                anchors.append((group, a))
            else:
                if name == 'submit':
                    senders.add(tid)
                spans.append((tid, name, a, b))
    walk.require(hz == {10000000} and len(senders) == 1, 'clock or submit thread changed')
    local = [(g,t) for g,t in anchors if offset + 59 <= g/1e6 <= offset + 117]
    walk.require(len(local) >= 5, 'missing presentation anchors')
    base = round(median(t - g*10 for g,t in local))
    residual_ms = max(abs(t-g*10-base) for g,t in local) / 10000
    window = [(base+round((offset+walk.BEGIN)*1e7),base+round((offset+walk.END)*1e7))]
    slow = []
    for frame in frames:
        stop = base + round(float(frame['elapsed_s'])*1e7)
        dt = float(frame['dt_ms'])
        if dt > 150:
            slow.append((stop - round(dt*1e4), stop))
    by_stage = defaultdict(list)
    for tid, name, a, b in spans:
        if tid in senders:
            by_stage[name].append((a,b))
    by_stage['refresh_any'] = [item for k,v in by_stage.items() if k.startswith('refresh_') for item in v]
    by_stage['take_or_refresh'] = by_stage['send_take'] + by_stage['refresh_any']
    by_stage['window'] = window
    flag = walk.read_json(path / 'env.json')['VICTORY_SPARSE_REFRESH']
    def seconds(xs):
        return round(sum(b-a for a,b in xs)/1e7, 4)
    for k, v in sorted(by_stage.items()):
        total = intersect(window,merge(v))
        if total:
            yield dict(active=flag, stage=k, walk_s=seconds(total), slow_s=seconds(intersect(total,merge(slow))),
                       anchors=len(local), max_anchor_residual_ms=round(residual_ms,4))


if __name__ == '__main__':
    data = [r for p in sys.argv[1:] for r in measure(Path(p))]
    out = csv.DictWriter(sys.stdout, fieldnames=list(data[0]), lineterminator='\n')
    out.writeheader()
    out.writerows(data)
