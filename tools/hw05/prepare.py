"""Adapt the HW-04 test build to the real HW-05 planner in an isolated copy."""
from pathlib import Path

here = Path(__file__).resolve().parent
base = here.parent / 'hw04'


def replace(src, before, after):
    if src.count(before) != 1:
        raise ValueError(f'unexpected HW-04 version at {before}')
    return src.replace(before, after)


src = (base / 'hw04.rs').read_text(encoding='utf8')
src = src[:src.index('type Spans =')] + src[src.index('fn refresh('):]
src = replace(src, 'split: bool', '_split: bool')
src = src[:src.index('    // Each lane')] + '''    // The application planner sees a single list containing both requests.
    let plan = join_fronts(&[list_front(steps, false)], &[]);
    let mut planned: usize = plan.spans.iter().map(|s| s.2 - s.1).sum();
    if crate::host::sparse::enabled() {
        planned -= plan.gaps.values().map(|(a,b)| b-a).sum::<usize>();
    }
    let folded = tick();
    let mut batch = Batch::default();
    batch.refresh_spans(plan, vec![], crate::timeline::span("hw05 refresh"));
    for step in steps {
        if let Step::Refresh(shadow, at, len) = step {
            batch.add(shadow, *at, *len);
        }
    }
    assert!(batch.refreshes.is_empty(), "requested bytes not prepared");
''' + src[src.index('    crate::watch::ask_once_end();'):]
src = replace(src, '    let late = mode == "late";', '''    assert_eq!(mode, "late");
    let late = true;
    let sparse = crate::host::sparse::enabled();''')
src = src[:src.index('    for direct in [true, false]')] + '''    for layout in ["dense", if sparse { "split" } else { "merged" }] {
        for state in ["hot", "cold"] {
            cases.push((true, layout, state));
        }
    }
''' + src[src.index('    if reverse {'):]
src = replace(src, '            let second = if late {', '''            // Write to every omitted gap in the excluded warmup. Verify that
            // no stale source bytes can stand in for that subsequent request.
            if round == 0 && sparse && layout == "split" {
                for i in 0..N {
                    let at = i*WINDOW + EDGE + 4096;
                    let guard = crate::kernel_writing(src+at, 8);
                    let v = 0xa17ed9ef348fb21du64.wrapping_add(i as u64);
                    // SAFETY: aligned live view, no readers pending, guarded for writing.
                    unsafe { ((src+at) as *mut u64).write(v); }
                    data[at..at+8].copy_from_slice(&v.to_le_bytes());
                    drop(guard);
                    crate::title_memory_written(src+at, 8, false);
                }
            }
            let second = if late {''')
(here / 'hw04.rs').write_text(src, encoding='utf8')

runner = (base / 'run.ps1').read_text(encoding='utf8')
runner = replace(runner, r'$pristine="$c\victory\crates\victory-gpu\src\$name"', r'$pristine="$exeDir\$name"')
runner = replace(runner, '            $utf=New-Object', r'''            foreach($name in 'host.rs','shadow.rs','host\sparse.rs'){
                $new=Join-Path $PSScriptRoot $name
                Assert-ProfilePath $new
                Copy-Item -LiteralPath $new -Destination "$exeDir\$name" -Force
                if((Get-FileHash "$exeDir\$name").Hash -ne (Get-FileHash $new).Hash){throw 'overlay failed'}
            }
            $utf=New-Object''')
(here / 'run.ps1').write_text(runner, encoding='utf8')
