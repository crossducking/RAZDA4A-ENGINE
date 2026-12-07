"""Match HW-03 windows to the other CPU-03 meter counters and QPC spans."""
from pathlib import Path
import re
import sys
from collections import Counter, defaultdict
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from audit_gpu_waits import MARK, WALK, align, parse, rows, utc
from analyze import Series, intersect, merge


def walk(path):
    g = rows(path / "route-gate.csv")
    clock = [round(float(r["t_s"]) * 1000) for r in g]
    ok = [r["mesh_recorded"] == r["presented"] == "1" and int(r["draws"]) >= 3000 for r in g]
    t0 = next(t for i,t in enumerate(clock) if all(ok[i:i+6]) and len(ok[i:i+6]) == 6)
    times = [(v-t0)/1000 for v in clock]
    with (path / "runtime.log").open(encoding="utf-8", errors="replace") as f:
        log = [re.sub(r"\x1b\[[\d;]+m","",l.strip()) for l in f]
    hz, anchors, spans, methods = set(), [], [], set()
    for l in log:
        if "SUBMIT_PROBE qpc_hz=" in l:
            hz.add(int(re.search(r"qpc_hz=(\d+)",l)[1]))
        if "SUBMIT_QPC " in l:
            name,*args = l.split("SUBMIT_QPC ")[1].split()[:6]
            tid,start,end,group,lost = map(int,args)
            assert lost == 0
            if name == "anchor":
                anchors.append((utc(l),start,group))
            else:
                if name == "submit":
                    methods.add(tid)
                spans.append((tid,name,start,end,group))
    assert hz == {10000000} and len(methods)==1
    origin = min(u-group/1e6 for u,_,group in anchors)+t0/1000
    qpc0 = median(t-g*10 for _,t,g in anchors)+t0*10000
    direct = [line for line in log if 'send::take 15s summary' in line]
    print("15s direct summaries", len(direct))
    for line in direct:
        elapsed = utc(line)-origin
        if 10 <= elapsed < 125:
            print(round(elapsed, 2), dict(re.findall(r'(direct_mb|total_mb|take_ms|send_allocs)=(\d+)', line)))
    marks = [i for i,l in enumerate(log) if MARK in l]+[len(log)]
    intervals = [(utc(log[a])-origin,log[a:b]) for a,b in zip(marks,marks[1:]) if 4 < utc(log[a])-origin < 113.5]
    summaries = [(t,parse(lines)) for t,lines in intervals]
    ends = align(times,summaries)
    by_kind = defaultdict(list)
    wide = set()
    for tid,name,a,b,group in spans:
        if tid in methods:
            by_kind[name].append((a,b))
            if name=="wide" and group:
                wide.add(group)
    workers = merge((a,b) for tid,name,a,b,group in spans if name=="job" and group in wide and tid not in methods)
    front = merge(by_kind["refresh_front"]+by_kind["refresh_flush"]+by_kind["refresh_single"]+by_kind["refresh_ahead"])
    by_kind["refresh_all"] = front
    by_kind["refresh_worker_overlap"] = intersect(front,workers)
    for left,right in WALK:
        selected=[(a,b,lines,item[1][0]) for a,b,(_,lines),item in zip(ends,ends[1:],intervals[2:],summaries[2:])
                  if left<=times[a] and times[b]<right]
        frames=sum(b-a for a,b,_,_ in selected)
        sums=Counter()
        for a,b,lines,fields in selected:
            report=[l for l in lines if "bytes of submissions' own sent up per frame" in l]
            assert len(report)==1
            m=re.search(r"\): ([\d.]+) MB in (\d+) runs, (\d+) words in scatters; ([\d.]+) ms",report[0])
            assert m
            for key,val in zip(["sent_mib","runs","words","take_ms"],m.groups()):
                sums[key]+=float(val)*(b-a)
            sums["card_ms"]+=fields["prepare_card_copies_ms"]*(b-a)
            sums["refresh_ms"]+=fields["refresh_ms"]*(b-a)
        lo=qpc0+round(times[selected[0][0]]*1e7)
        hi=qpc0+round(times[selected[-1][1]]*1e7)
        print(t0,left,frames,"meter_per_frame",dict((k,round(v/frames,3)) for k,v in sums.items()))
        print("QPC >=2ms per frame",dict((k,round(Series(by_kind[k]).overlap(lo,hi)/1e4/frames,3))
              for k in ("send_take","dirty","queue_order","work_lock","card_record","card_compare",
                        "refresh_all","refresh_front","refresh_flush","refresh_worker_overlap")))


if __name__ == "__main__":
    for folder in sys.argv[1:]:
        walk(Path(folder))
