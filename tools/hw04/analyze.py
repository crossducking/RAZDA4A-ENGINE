"""HW-04. Match submitter scheduling and process page-ins to QPC intervals."""
import argparse
import bisect
import csv
import math
from collections import defaultdict
from pathlib import Path
import re
import sys


def merge(xs):
    out = []
    for a,b in sorted(xs):
        if a >= b:
            continue
        if out and a <= out[-1][1]:
            out[-1] = (out[-1][0],max(b,out[-1][1]))
        else:
            out.append((a,b))
    return out


def intersect(xs, ys):
    out = []
    i = j = 0
    while i < len(xs) and j < len(ys):
        a,b = xs[i]
        c,d = ys[j]
        if a < d and c < b:
            out.append((max(a,c),min(b,d)))
        if b <= d:
            i += 1
        else:
            j += 1
    return out


class Series:
    def __init__(self, xs):
        self.xs = merge(xs)
        self.ends = [b for a,b in self.xs]

    def overlap(self, start, stop):
        total = 0
        for i in range(bisect.bisect_right(self.ends,start),len(self.xs)):
            a,b = self.xs[i]
            if a >= stop:
                break
            total += min(b,stop)-max(a,start)
        return total


def schedule(path, pid, tid, freq, first, last):
    raw = (path/'extract.txt').read_bytes()
    meta = raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig")
    report = dict(re.findall(r'(\w+)=(\d+)',meta))
    assert report['lost']==report['broken']=='0' and int(report['cpus'])==12
    assert int(report['first']) <= first < last <= int(report['last'])
    ids = set()
    wrong = set()
    waits, off, faults, queue, unknown = [], [], [], [], []
    out = ready = None
    seen = defaultdict(set)
    with (path/'schedule.csv').open(encoding='utf-8-sig') as f:
        for e,stamp,t,*extra in csv.reader(f):
            clock,t = int(stamp),int(t)
            if e == 'T':
                seen[t].add(int(extra[0]))
                if int(extra[0]) == pid:
                    ids.add(t)
                elif first <= clock <= last:
                    wrong.add(t)
            if e == 'H':
                faults.append((t,clock-round(float(extra[0])*freq/1000),clock,int(extra[1])))
            if t != tid:
                continue
            if e == 'O':
                out = clock,extra[1]
                ready = None
            if e == 'R' and out and ready is None:
                ready = clock
            if e == 'I' and out:
                begin,state = out
                off.append((begin,clock))
                if state == 'Wait' and ready is not None and begin<=ready<=clock:
                    waits.append((begin,ready))
                    queue.append((ready,clock))
                elif state == 'Wait':
                    unknown.append((begin,clock))
                out = ready = None
    assert tid in ids and not (ids & wrong) and all(seen[t]=={pid} for t in ids)
    events = sorted((end,n) for t,begin,end,n in faults if t in ids)
    hf = merge((a,b) for t,a,b,_ in faults if t in ids)
    waits = merge(waits)
    indices = dict(wait=Series(waits),off=Series(off),unknown=Series(unknown),ready_queue=Series(queue),
                   hf=Series(hf),wait_hf=Series(intersect(waits,hf)))
    return indices,events


def quantile(values, percent):
    return sorted(values)[math.ceil(len(values)*percent/100)-1]


def validate_cases(rows, rounds, late_layouts=('merged', 'split')):
    """Reject missing last rounds, duplicate cases, and a wrong subset."""
    layout = {r['layout'] for r in rows}
    late = 't_late' in rows[0]
    sources = ('direct',) if late else ('direct', 'staged')
    layouts = late_layouts if late else ('dense',) if layout == {'dense'} else ('dense', 'merged', 'split')
    modes = ('hot', 'cold') if len(layouts) < 3 else ('hot', 'soft', 'cold', 'prefetch')
    expected = {(i, s, l, m) for i in range(rounds + 1) for s in sources for l in layouts for m in modes}
    actual = {(r['round'], r['source'], r['layout'], r['mode']) for r in rows}
    if expected != actual or len(rows) != len(expected):
        raise ValueError("missing or duplicate cases")


def results(path, rounds, late_layouts=('merged', 'split')):
    with (path/'samples.csv').open(encoding="utf-8-sig") as f:
        rows = [{k:v if k in ('mode','layout','source') else int(v) for k,v in r.items()} for r in csv.DictReader(f)]
    validate_cases(rows, rounds, late_layouts)
    assert 'test result: ok. 1 passed' in (path/'stdout.txt').read_text(encoding='utf-8-sig')
    assert len({(r['pid'],r['tid'],r['hz']) for r in rows})==1
    hz = rows[0]['hz']
    groups = defaultdict(list)
    traced = (path/'extract.txt').exists()
    if traced:
        timing,hf = schedule(path,rows[0]['pid'],rows[0]['tid'],hz,rows[0]['t0'],rows[-1]['t_again_end'])
        ends = [t for t,n in hf]
    prev=0
    for r in rows:
        times = [r[k] for k in ('t0','t_hint','t_ask','t_fold','t_refresh','t_dirty','t_ready','t_again','t_again_end')]
        assert times==sorted(times) and times[0]>prev
        prev=times[-1]
        assert r['sent']==r['planned']==(4 if r['layout']=='split' else 16)*2**20
        assert r['request']==(16 if r['layout']=='dense' else 4)*2**20
        assert r['resent'] == 0
        if 't_late' in r:
            assert r['t_ready'] <= r['t_late'] <= r['t_again']
            assert r['sent'] + r['late_sent'] == 16 * 2**20
        if r['round']==0:
            continue
        a,h,w,p,b,d,e,again,done = times
        data=dict(valid=r['valid_before'],after=r['valid_after'],sent_mb=r['sent']/2**20,
                  resent_mb=r['resent']/2**20)
        stages=dict(total=e-a,hint=h-a,ask=w-h,fold=p-w,refresh=b-p,dirty=d-b,take=e-d,repeat=done-again)
        if 't_late' in r:
            data['late_mb'] = r['late_sent'] / 2**20
            stages.update(late=r['t_late']-e, both=r['t_late']-a)
        if traced:
            stages.update({k:v.overlap(a,e) for k,v in timing.items()})
            events=hf[bisect.bisect_right(ends,a):bisect.bisect_right(ends,e)]
            data['faults']=len(events)
            data['fault_mb']=sum(n for _,n in events)/2**20
            stages['hf_refresh']=timing['hf'].overlap(p,b)
            stages['hf_take']=timing['hf'].overlap(d,e)
        data.update({key:t*1000/hz for key,t in stages.items()})
        groups[r['source'],r['layout'],r['mode']].append((r['round'],data))
    n=max(r['round'] for r in rows)
    assert len(groups) in (24,4)
    for (source,layout,mode),g in sorted(groups.items()):
        assert [i for i,_ in g]==list(range(1,n+1))
        result=dict(run=path.name,source=source,layout=layout,mode=mode,n=n)
        for metric in g[0][1]:
            for q in (50,95):
                result[f'{metric}_p{q}']=round(quantile([d[metric] for _,d in g],q),4)
        # Use the first request only, including in the two-request experiment.
        result['total_max'] = round(max(d['total'] for _, d in g), 4)
        spikes = [d for _, d in g if d['total'] > 30]
        result['over_30ms'] = len(spikes)
        stages = ('hint', 'ask', 'fold', 'refresh', 'dirty', 'take')
        for stage in ('refresh', 'take'):
            result[f'over_30ms_largest_{stage}'] = sum(
                max(stages, key=d.get) == stage for d in spikes
            )
        yield result


if __name__=='__main__':
    if not __debug__:
        raise SystemExit("Validation requires Python without -O")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", required=True, type=int, choices=range(1,51))
    parser.add_argument("paths", type=Path, nargs="+")
    args = parser.parse_args()
    items=[row for path in args.paths for row in results(path, args.rounds)]
    keys=list(dict.fromkeys(key for item in items for key in item))
    w=csv.DictWriter(sys.stdout,fieldnames=keys,lineterminator='\n')
    w.writeheader()
    w.writerows(items)
