"""Check HW-05 full-planner trials in control/candidate/candidate/control order."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'hw04'))
from analyze import results

if __name__ == '__main__':
    if not __debug__:
        raise SystemExit("Use Python without -O")
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('runs', type=Path, nargs=4)
    p.add_argument('--rounds', type=int, required=True)
    args = p.parse_args()
    if len(set(args.runs)) != 4:
        p.error("Four distinct runs required")
    rows = []
    for path, layout in zip(args.runs, ('merged', 'split', 'split', 'merged')):
        for row in results(path, args.rounds, ('dense', layout)):
            rows.append(dict(candidate=int(layout == 'split'), **row))
    w = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator='\n')
    w.writeheader()
    w.writerows(rows)
