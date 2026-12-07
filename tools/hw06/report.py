"""Aggregate control, prefetch, burst, both; verify workload and path selections."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'hw04'))
from analyze import quantile

CASES = {('dense', mode) for mode in ('hot', 'soft', 'mixed', 'cold')}
CASES.update([('small', 'cold'), ('split', 'cold')])
CLOCKS = 't0 t_hint t_ask t_fold t_refresh t_dirty t_ready t_again t_again_end'.split()
SIZE = {'small': 1 << 18, 'dense': 1 << 24, 'split': 1 << 22}


def check(ok, why):
    if not ok:
        raise ValueError(why)


def samples(path, rounds):
    tag = path.name[0]
    check('test result: ok. 1 passed' in (path / 'stdout.txt').read_text(encoding='utf-8-sig'), 'test failed')
    with (path / 'samples.csv').open(encoding='utf-8-sig') as f:
        rows = list(csv.DictReader(f))
    check(len({(r['pid'],r['tid'],r['hz']) for r in rows}) == 1, 'clock or producer changed')
    expected = {(i, a, b) for i in range(rounds+1) for a, b in CASES}
    last = 0
    for raw in rows:
        r = {k: v if k in ('layout','mode','source') else int(v) for k,v in raw.items()}
        key = r['layout'], r['mode']
        expected.remove((r['round'], *key))
        times = [r[x] for x in CLOCKS]
        check(times == sorted(times) and times[0] > last, 'bad QPC order')
        last = times[-1]
        check(r['source'] == 'direct' and r['sent'] == r['request'] == r['planned'] == SIZE[key[0]]
              and r['resent'] == 0, 'transfer or repeat mismatch')
        check(r['samples'] == (0 if tag == 'A' or key[0] == 'small' else SIZE[key[0]] // 65536),
              'wrong number of sampled blocks')
        check(0 <= r['missing'] <= r['samples'] and r['hinted'] in (0, r['missing'] * 65536), 'invalid hints')
        active = r['missing'] >= 16 and 4*r['missing'] >= r['samples']
        check(r['burst'] == int(tag in 'BX' and active), 'unexpected burst')
        check(not r['hinted'] or (tag in 'PX' and active), 'unexpected prefetch')
        if r['round'] == 0:
            continue
        ms = 1000 / r['hz']
        yield key, dict(total=(r['t_ready']-r['t0'])*ms, take=(r['t_ready']-r['t_dirty'])*ms,
                        repeat=(r['t_again_end']-r['t_again'])*ms,
                        missing=r['missing'], valid=r['valid_before'], hinted=r['hinted']/2**20,
                        burst=r['burst'], eligible=int(active))
    check(not expected, 'missing trials')


def summary(label, key, group):
    record = dict(run=label, layout=key[0], mode=key[1], n=len(group))
    for name in ('total', 'take', 'repeat'):
        v = [r[name] for r in group]
        record[name+'_p50'] = round(median(v),4)
        record[name+'_p95'] = round(quantile(v,95),4)
    record['max_ms'] = round(max(r['total'] for r in group),4)
    record['over30'] = sum(r['total'] > 30 for r in group)
    for name in ('valid', 'missing', 'hinted'):
        record[name+'_p50'] = median(r[name] for r in group)
    record.update(eligible_n=sum(r['eligible'] for r in group),
                  hint_n=sum(r['hinted']>0 for r in group), burst_n=sum(r['burst'] for r in group))
    return record


def aggregate(root, rounds):
    pooled = defaultdict(list)
    for index, order in enumerate(('APBX','XBPA'), start=1):
        for mode in order:
            tag = mode+str(index)
            per_run = defaultdict(list)
            for key, data in samples(root/tag, rounds):
                per_run[key].append(data)
                pooled[mode,key].append(data)
            for key in sorted(CASES):
                yield summary(tag,key,per_run[key])
    for mode in 'APBX':
        for key in sorted(CASES):
            yield summary(mode, key, pooled[mode,key])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--rounds', type=int, required=True)
    args = parser.parse_args()
    items = list(aggregate(args.root, args.rounds))
    writer = csv.DictWriter(sys.stdout, fieldnames=list(items[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(items)
