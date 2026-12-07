// Included only inside host::send in the isolated victory-gpu test build.
use super::{Shadow, give_back, take};
use crate::host::{Batch, Step, host, join_fronts, list_front};
use std::io::{BufWriter, Write};
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::path::PathBuf;
use std::sync::Arc;
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::{
        Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
            MapViewOfFile, PAGE_READWRITE, PrefetchVirtualMemory, UnmapViewOfFile, VirtualAlloc,
            VirtualFree, WIN32_MEMORY_RANGE_ENTRY,
        },
        Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        ProcessStatus::QueryWorkingSetEx,
        Threading::{GetCurrentProcess, GetCurrentThreadId},
    },
};

const MB: usize = 1 << 20;
const WINDOW: usize = 4 * MB;
const N: usize = 4;
const BYTES: usize = N * WINDOW;
const EDGE: usize = MB / 2;

fn tick() -> i64 {
    let mut q = 0;
    // SAFETY: output points to a local i64.
    assert_ne!(unsafe { QueryPerformanceCounter(&mut q) }, 0);
    q
}

fn resident(src: usize) -> usize {
    let mut entries: Vec<[usize; 2]> = (0..BYTES).step_by(4096).map(|off| [src + off, 0]).collect();
    // SAFETY: x64 PSAPI_WORKING_SET_EX_INFORMATION is a pointer and ULONG_PTR.
    assert_ne!(
        unsafe {
            QueryWorkingSetEx(
                GetCurrentProcess(),
                entries.as_mut_ptr().cast(),
                std::mem::size_of_val(entries.as_slice()) as u32,
            )
        },
        0
    );
    entries.iter().filter(|e| e[1] & 1 != 0).count()
}

fn requested(layout: &str) -> Vec<(usize, usize)> {
    match layout {
        "dense" => vec![(0, WINDOW)],
        "merged" | "split" => vec![(0, EDGE), (WINDOW - EDGE, WINDOW)],
        _ => panic!("bad layout"),
    }
}

type Spans = Vec<(Arc<Shadow>, usize, usize)>;
fn refresh(steps: &[Step], split: bool) -> (usize, i64, i64) {
    let asked: Vec<_> = steps
        .iter()
        .filter_map(|s| match s {
            Step::Refresh(sh, at, len) if !sh.unwatched() => Some((*at, at + len)),
            _ => None,
        })
        .collect();
    crate::watch::ask_once(&asked);
    let watch = tick();
    // Each lane has at most one request per shadow. No shader writes, aliases
    // or side effects between slices are allowed by this fixture.
    let parts = if split { 2 } else { 1 };
    let fronts: Vec<Spans> = steps
        .chunks_exact(steps.len() / parts)
        .map(|chunk| join_fronts(&[list_front(chunk, false)], &[]))
        .collect();
    let planned = fronts.iter().flatten().map(|s| s.2 - s.1).sum();
    let folded = tick();
    for spans in fronts {
        Batch::default().refresh_spans(spans, vec![], crate::timeline::span("hw04 refresh"));
    }
    crate::watch::ask_once_end();
    (planned, watch, folded)
}

fn steps(shadows: &[Arc<Shadow>], addr: usize, ranges: &[(usize, usize)]) -> Vec<Step> {
    let mut out = Vec::new();
    for &(from, to) in ranges {
        for (i, sh) in shadows.iter().enumerate() {
            out.push(Step::Refresh(
                sh.clone(),
                addr + i * WINDOW + from,
                to - from,
            ));
        }
    }
    out
}

type Dirty = Vec<(Arc<Shadow>, Vec<(usize, usize)>)>;
fn verify(own: super::Own, dirty: &Dirty, src: usize, expected: &[u8], ranges: &[(usize, usize)]) {
    let mut covered = vec![false; BYTES / 4096];
    assert_eq!(own.copies.len(), dirty.len());
    for ((sh, _), copy) in dirty.iter().zip(&own.copies) {
        let base = sh.span().0 as usize - src;
        assert_eq!(copy.pairs.1, 0);
        for &(at, dst, len) in &copy.runs {
            let lo = base + at;
            assert_eq!((lo | len) % 4096, 0);
            assert!(dst + len as u64 <= own.used);
            // SAFETY: live CPU-mapped upload allocation, after both worker groups have returned.
            let bytes = unsafe {
                std::slice::from_raw_parts((own.memory.data + dst as usize) as *const u8, len)
            };
            assert!(bytes == &expected[lo..lo + len], "byte mismatch at {lo}");
            covered[lo / 4096..(lo + len) / 4096].fill(true);
        }
    }
    for i in 0..N {
        for &(a, b) in ranges {
            assert!(
                covered[(i * WINDOW + a) / 4096..(i * WINDOW + b) / 4096]
                    .iter()
                    .all(|v| *v),
                "missing request"
            );
        }
    }
    give_back(own.memory);
}

#[test]
#[ignore]
fn replay_hw04() {
    let host = host().expect("D3D12 device");
    let path = PathBuf::from(std::env::var_os("HW04_SOURCE").unwrap());
    assert!(matches!(
        path.to_str().unwrap().as_bytes(),
        [b'C' | b'D', b':', b'\\', ..]
    ));
    let rounds: usize = std::env::var("HW04_ROUNDS").unwrap().parse().unwrap();
    let reverse = std::env::var("HW04_ORDER").unwrap() == "reverse";
    let mode = std::env::var("HW04_SET").unwrap();
    let mut hz = 0;
    // SAFETY: valid output, aligned private buffers, sized to the payload.
    unsafe { assert_ne!(QueryPerformanceFrequency(&mut hz), 0) };
    let alloc = || unsafe {
        VirtualAlloc(
            std::ptr::null(),
            BYTES,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        ) as *mut u8
    };
    let raw = alloc();
    let scratch = alloc();
    assert!(!raw.is_null() && !scratch.is_null());
    // SAFETY: both allocations are exclusive to this test until exit.
    let data = unsafe { std::slice::from_raw_parts_mut(raw, BYTES) };
    let mut state = 0x4c2b6d91a33u64;
    for word in data.chunks_exact_mut(8) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        word.copy_from_slice(&state.to_le_bytes());
    }
    let mut out =
        BufWriter::new(std::fs::File::create_new(std::env::var_os("HW04_OUT").unwrap()).unwrap());
    let late = mode == "late";
    writeln!(out,"pid,tid,hz,round,source,layout,mode,valid_before,valid_after,request,planned,sent,t0,t_hint,t_ask,t_fold,t_refresh,t_dirty,t_ready,t_again,t_again_end,resent{}",if late {",t_late,late_sent"}else{""}).unwrap();
    let mut cases = Vec::new();
    for direct in [true, false] {
        for layout in ["dense", "merged", "split"] {
            for state in ["hot", "soft", "cold", "prefetch"] {
                if mode == "workers"
                    && (layout != "dense" || state == "soft" || state == "prefetch")
                {
                    continue;
                }
                if late && (!direct || layout == "dense" || state == "soft" || state == "prefetch")
                {
                    continue;
                }
                cases.push((direct, layout, state));
            }
        }
    }
    if reverse {
        cases.reverse()
    }
    let mut seq = 0u64;
    for round in 0..=rounds {
        let count = cases.len();
        cases.rotate_left(7 % count);
        for &(direct, layout, kind) in &cases {
            seq += 1;
            let req = requested(layout);
            // Change every 64 KiB block between rounds so a stale reuse fails the comparison.
            for (i, block) in data.chunks_exact_mut(65536).enumerate() {
                block[..8].copy_from_slice(&((round * 1000 + i) as u64).to_le_bytes());
            }
            if late {
                for (i, page) in data.chunks_exact_mut(4096).enumerate() {
                    page[..8].copy_from_slice(&(seq * 4096 + i as u64).to_le_bytes());
                }
            }
            unsafe { std::ptr::write_bytes(scratch, 0xa5, BYTES) };
            let file = path.join(format!("input-{}-{seq}.bin", std::process::id()));
            {
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .custom_flags(0xa000_0000)
                    .open(&file)
                    .unwrap();
                f.write_all(data).unwrap();
                f.sync_all().unwrap();
            }
            let f = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&file)
                .unwrap();
            // SAFETY: file and section outlive every view and all synchronous reads.
            let section = unsafe {
                CreateFileMappingW(
                    f.as_raw_handle(),
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    0,
                    std::ptr::null(),
                )
            };
            assert!(!section.is_null());
            let map = || {
                let view = unsafe { MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, BYTES) };
                assert!(!view.Value.is_null());
                view
            };
            let pre = if kind == "soft" { Some(map()) } else { None };
            let view = map();
            let src = view.Value as usize;
            if matches!(kind, "hot" | "soft") {
                let p = pre.as_ref().map_or(src, |v| v.Value as usize);
                for i in (0..BYTES).step_by(4096) {
                    std::hint::black_box(unsafe { ((p + i) as *const u8).read_volatile() });
                }
            }
            crate::title_memory_section(section as usize, BYTES as u64, true);
            crate::title_memory_remapped(src, BYTES);
            crate::title_memory_view(src, BYTES, section as usize, 0);
            let shadows: Vec<_> = (0..N)
                .map(|i| {
                    let side = if direct {
                        std::ptr::null_mut()
                    } else {
                        unsafe { scratch.add(i * WINDOW) }
                    };
                    let s = Shadow::unbacked((src + i * WINDOW) as u64, side, WINDOW as u64, true);
                    crate::shadow::hw04_register(&s);
                    s
                })
                .collect();
            let reads = steps(&shadows, src, &req);
            let valid = resident(src);
            let t0 = tick();
            if kind == "prefetch" {
                let mut ranges: Vec<_> = (0..N)
                    .flat_map(|i| {
                        let req = if layout == "split" {
                            requested("split")
                        } else {
                            requested("dense")
                        };
                        req.into_iter()
                            .map(move |(lo, hi)| WIN32_MEMORY_RANGE_ENTRY {
                                VirtualAddress: (src + i * WINDOW + lo) as *mut _,
                                NumberOfBytes: hi - lo,
                            })
                    })
                    .collect();
                // SAFETY: ranges are within this live mapped file. The hint does not substitute for reads.
                assert_ne!(
                    unsafe {
                        PrefetchVirtualMemory(
                            GetCurrentProcess(),
                            ranges.len(),
                            ranges.as_mut_ptr(),
                            0,
                        )
                    },
                    0
                );
            }
            let hint = tick();
            let (planned, asked, folded) = refresh(&reads, layout == "split");
            let refreshed = tick();
            let dirty = crate::shadow::card_dirty(seq * 4);
            let gathered = tick();
            let own = take(host, &dirty).expect("first upload");
            let ready = tick();
            let sent = own.used;
            // The second request follows immediately, before validation or returning
            // the first allocation. Both variants request exactly the same gap.
            let hole = [(EDGE, WINDOW - EDGE)];
            let second = if late {
                refresh(&steps(&shadows, src, &hole), false);
                let gaps = crate::shadow::card_dirty(seq * 4 + 1);
                let copy = take(host, &gaps);
                Some((tick(), gaps, copy))
            } else {
                None
            };
            let after = resident(src);
            verify(own, &dirty, src, data, &req);
            let mut extra = String::new();
            if let Some((end, gaps, copy)) = second {
                let moved = copy.as_ref().map_or(0, |o| o.used);
                assert_eq!(
                    moved,
                    if layout == "split" {
                        (BYTES - 2 * N * EDGE) as u64
                    } else {
                        0
                    }
                );
                extra = format!(",{end},{moved}");
                if let Some(o) = copy {
                    verify(o, &gaps, src, data, &hole)
                }
            }
            let again = tick();
            refresh(&reads, layout == "split");
            let same = crate::shadow::card_dirty(seq * 4 + 1 + u64::from(late));
            let repeat = take(host, &same);
            let again_end = tick();
            let resent = repeat.as_ref().map_or(0, |x| x.used);
            if let Some(o) = repeat {
                verify(o, &same, src, data, &req)
            }
            // A later first access to the omitted gap must still fetch the right version.
            if !late && layout == "split" {
                refresh(&steps(&shadows, src, &hole), false);
                let gaps = crate::shadow::card_dirty(seq * 4 + 2);
                verify(
                    take(host, &gaps).expect("deferred gap missing"),
                    &gaps,
                    src,
                    data,
                    &hole,
                );
            }
            let bytes = N * req.iter().map(|(a, b)| b - a).sum::<usize>();
            assert_eq!(planned, if layout == "merged" { BYTES } else { bytes });
            assert_eq!(sent, planned as u64);
            writeln!(out,"{},{},{hz},{round},{},{layout},{kind},{valid},{after},{bytes},{planned},{sent},{t0},{hint},{asked},{folded},{refreshed},{gathered},{ready},{again},{again_end},{resent}{extra}",
                std::process::id(),unsafe{GetCurrentThreadId()},if direct{"direct"}else{"staged"}).unwrap();
            out.flush().unwrap();
            crate::title_memory_freeing(src, BYTES);
            crate::title_memory_unmapping(src, BYTES);
            crate::title_memory_section_gone(section as usize);
            // SAFETY: no access to this mapping or its aliases after the worker barriers.
            unsafe {
                assert_ne!(UnmapViewOfFile(view), 0);
                if let Some(v) = pre {
                    assert_ne!(UnmapViewOfFile(v), 0);
                }
                assert_ne!(CloseHandle(section), 0);
            }
            drop(f);
            std::fs::remove_file(file).unwrap();
        }
    }
    // SAFETY: no more transfers, only process-local scratch allocations.
    unsafe {
        VirtualFree(raw.cast(), 0, MEM_RELEASE);
        VirtualFree(scratch.cast(), 0, MEM_RELEASE);
    }
}
