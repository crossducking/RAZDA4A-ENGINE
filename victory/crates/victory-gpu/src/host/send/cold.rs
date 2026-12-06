//! Optional hints for a bounded prefix of *already planned* direct CPU reads.
//! Residency is a scheduling hint only. All reads still go through copy_mapped.
use std::sync::OnceLock;
use windows_sys::Win32::System::{
    Memory::{PrefetchVirtualMemory, WIN32_MEMORY_RANGE_ENTRY},
    ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION},
    Threading::GetCurrentProcess,
};

const CHUNK: usize = 64 << 10;
const MAX: usize = 256;
const MIN: usize = 16;

#[derive(Clone, Copy, Default)]
pub(super) struct Decision {
    pub(super) parallel: bool,
    #[cfg(test)]
    pub(super) samples: usize,
    #[cfg(test)]
    pub(super) missing: usize,
    #[cfg(test)]
    pub(super) hinted: usize,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST: std::cell::Cell<Decision> = const {
        std::cell::Cell::new(Decision {parallel:false,samples:0,missing:0,hinted:0})
    };
}

pub(super) fn prepare(
    dirty: &[(std::sync::Arc<crate::shadow::Shadow>, Vec<(usize, usize)>)],
    copies: &[super::Copy],
    total: u64,
) -> Decision {
    static MODES: OnceLock<(bool, bool)> = OnceLock::new();
    let &(hint, parallel) = MODES.get_or_init(|| {
        (
            crate::switch::on("VICTORY_DIRECT_PREFETCH"),
            crate::switch::on("VICTORY_DIRECT_BURST"),
        )
    });
    let decision = if (hint || parallel) && total >= (MIN * CHUNK) as u64 {
        let runs = dirty
            .iter()
            .zip(copies)
            .filter(|((s, _), _)| s.card_direct())
            .flat_map(|((s, _), copy)| {
                let base = s.span().0 as usize;
                copy.runs.iter().map(move |&(at, _, len)| (base + at, len))
            });
        probe(runs, hint, parallel)
    } else {
        Decision::default()
    };
    #[cfg(test)]
    LAST.set(decision);
    decision
}

fn samples(runs: impl Iterator<Item = (usize, usize)>) -> impl Iterator<Item = usize> {
    // Never expand a short tail or bridge two runs. The relevant source range
    // must include the complete chunk, even if the address isn't page aligned.
    runs.flat_map(|(at, len)| (0..len / CHUNK).map(move |i| at + i * CHUNK))
        .take(MAX)
}

fn worth_it(missing: usize, total: usize) -> bool {
    missing >= MIN && missing * 4 >= total
}

fn coalesce(addresses: impl Iterator<Item = usize>) -> Vec<WIN32_MEMORY_RANGE_ENTRY> {
    let mut ranges: Vec<WIN32_MEMORY_RANGE_ENTRY> = Vec::new();
    for at in addresses {
        if let Some(r) = ranges.last_mut()
            && (r.VirtualAddress as usize).checked_add(r.NumberOfBytes) == Some(at)
        {
            r.NumberOfBytes += CHUNK;
        } else {
            ranges.push(WIN32_MEMORY_RANGE_ENTRY {
                VirtualAddress: at as *mut _,
                NumberOfBytes: CHUNK,
            });
        }
    }
    ranges
}

#[inline(never)]
fn probe(runs: impl Iterator<Item = (usize, usize)>, hint: bool, parallel: bool) -> Decision {
    // SAFETY: plain Win32 addresses/flags, filled in by the kernel.
    let mut pages: [PSAPI_WORKING_SET_EX_INFORMATION; MAX] = unsafe { std::mem::zeroed() };
    let mut n = 0;
    for at in samples(runs) {
        pages[n].VirtualAddress = at as *mut _;
        n += 1;
    }
    if n < MIN {
        return Decision::default();
    }
    let pages = &mut pages[..n];
    // SAFETY: the slice has space for exactly n responses. No title pointer
    // is dereferenced here, including when a region has been unmapped.
    if unsafe {
        K32QueryWorkingSetEx(
            GetCurrentProcess(),
            pages.as_mut_ptr().cast(),
            std::mem::size_of_val(pages) as u32,
        )
    } == 0
    {
        return Decision::default();
    }
    // SAFETY: the kernel filled VirtualAttributes for each successful query.
    let absent = pages
        .iter()
        .filter(|p| unsafe { p.VirtualAttributes.Flags } & 1 == 0);
    let missing = absent.clone().count();
    let activate = worth_it(missing, n);
    #[cfg(any(test, feature = "diagnostics"))]
    let mut hinted = 0;
    if activate && hint {
        let mut ranges = coalesce(absent.map(|p| p.VirtualAddress as usize));
        // SAFETY: descriptors live through this call. This only hints the
        // current process. Failure and partial execution require no recovery.
        let accepted = unsafe {
            PrefetchVirtualMemory(GetCurrentProcess(), ranges.len(), ranges.as_mut_ptr(), 0)
        };
        #[cfg(any(test, feature = "diagnostics"))]
        if accepted != 0 {
            hinted = missing * CHUNK;
        }
        #[cfg(not(any(test, feature = "diagnostics")))]
        let _ = accepted;
    }
    #[cfg(all(feature = "diagnostics", not(test)))]
    counters::note(n, missing, hinted, activate && parallel);
    Decision {
        parallel: activate && parallel,
        #[cfg(test)]
        samples: n,
        #[cfg(test)]
        missing,
        #[cfg(test)]
        hinted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_hint_a_gap_or_a_short_tail() {
        let runs = [
            (CHUNK + 3, 2 * CHUNK + 7),
            (5 * CHUNK, CHUNK - 1),
            (8 * CHUNK, CHUNK),
        ];
        let asked: Vec<_> = samples(runs.into_iter()).collect();
        assert_eq!(asked, [CHUNK + 3, 2 * CHUNK + 3, 8 * CHUNK]);
        let r = coalesce(asked.into_iter());
        assert_eq!(r.len(), 2);
        assert_eq!(
            (r[0].VirtualAddress as usize, r[0].NumberOfBytes),
            (CHUNK + 3, 2 * CHUNK)
        );
        assert_eq!(
            (r[1].VirtualAddress as usize, r[1].NumberOfBytes),
            (8 * CHUNK, CHUNK)
        );
    }

    #[test]
    fn cap_and_threshold_are_independent() {
        assert_eq!(samples([(1, usize::MAX)].into_iter()).count(), MAX);
        assert!(!worth_it(15, 16));
        assert!(!worth_it(16, 65));
        assert!(worth_it(16, 64));
        assert!(worth_it(256, 256));
        assert!(!worth_it(0, 256));
    }
}

// Temporary HW-06 coverage check. No per-run addresses or per-copy logging.
#[cfg(all(feature = "diagnostics", not(test)))]
pub(super) mod counters {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static SAMPLES: AtomicU64 = AtomicU64::new(0);
    static MISSING: AtomicU64 = AtomicU64::new(0);
    static ACCEPTED: AtomicU64 = AtomicU64::new(0);
    static BURST_REQUESTS: AtomicU64 = AtomicU64::new(0);

    pub(super) fn note(n: usize, missing: usize, hinted: usize, parallel: bool) {
        SAMPLES.fetch_add(n as u64, Relaxed);
        MISSING.fetch_add(missing as u64, Relaxed);
        ACCEPTED.fetch_add(hinted as u64, Relaxed);
        BURST_REQUESTS.fetch_add(u64::from(parallel), Relaxed);
    }

    pub(in crate::host::send) fn report() {
        let samples = SAMPLES.swap(0, Relaxed);
        if samples != 0 {
            let missing = MISSING.swap(0, Relaxed);
            let hint_bytes = ACCEPTED.swap(0, Relaxed);
            let burst_requests = BURST_REQUESTS.swap(0, Relaxed);
            tracing::debug!(target: "victory_gpu::host::send",
                samples, missing, hint_bytes, burst_requests, "direct reads 15s coverage");
        }
    }
}
