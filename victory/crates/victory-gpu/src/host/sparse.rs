//! Optional two-interval front planning for direct uploads. The existing
//! min/max plan is authoritative. A hint may only subtract a proven hole.
use super::{ByCopy, ListFront};
use crate::shadow::Shadow;
use std::sync::{Arc, OnceLock};

type Range = (usize, usize);
pub(super) type Spans = Vec<(Arc<Shadow>, usize, usize)>;
pub(super) type Gaps = ByCopy<Range>;
const MIN_GAP: usize = 1 << 20;
const ALIGN: usize = 64 << 10;

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_SPARSE_REFRESH"))
}

#[derive(Clone, Copy, Default)]
enum Coverage {
    #[default]
    Empty,
    One(Range),
    Two(Range, Range),
    Dense,
}

impl Coverage {
    fn add(&mut self, r: Range) {
        if r.0 >= r.1 {
            *self = Self::Dense;
            return;
        }
        *self = match *self {
            Self::Empty => Self::One(r),
            Self::One(a) if a.1 < r.0 => Self::Two(a, r),
            Self::One(a) if r.1 < a.0 => Self::Two(r, a),
            Self::One(a) => Self::One((a.0.min(r.0), a.1.max(r.1))),
            Self::Two(a, b) => {
                let left = a.0 <= r.1 && r.0 <= a.1;
                let right = b.0 <= r.1 && r.0 <= b.1;
                match (left, right) {
                    (true, true) => Self::One((a.0.min(r.0), b.1.max(r.1))),
                    (true, false) => Self::Two((a.0.min(r.0), a.1.max(r.1)), b),
                    (false, true) => Self::Two(a, (b.0.min(r.0), b.1.max(r.1))),
                    // Avoid allocating or sorting arbitrarily fragmented lists.
                    (false, false) => Self::Dense,
                }
            }
            Self::Dense => Self::Dense,
        };
    }

    fn merge(&mut self, other: Self) {
        match other {
            Self::Empty => {}
            Self::One(a) => self.add(a),
            Self::Two(a, b) => {
                self.add(a);
                self.add(b);
            }
            Self::Dense => *self = Self::Dense,
        }
    }

    fn hole(self, outer: Range) -> Option<Range> {
        let Self::Two(a, b) = self else { return None };
        if (a.0, b.1) != outer {
            return None;
        }
        let lo = a.1.checked_next_multiple_of(ALIGN)?;
        let hi = b.0 / ALIGN * ALIGN;
        let gap = hi.checked_sub(lo)?;
        (gap >= MIN_GAP && gap >= (outer.1 - outer.0).div_ceil(2)).then_some((lo, hi))
    }
}

#[derive(Default)]
pub(super) struct Hints(ByCopy<Coverage>);

impl Hints {
    pub(super) fn observe(&mut self, shadow: &Arc<Shadow>, read: Option<Range>) {
        if !shadow.card_direct() || shadow.span().1 <= MIN_GAP as u64 {
            return;
        }
        let entry = self.0.entry(Arc::as_ptr(shadow) as usize).or_default();
        if let Some(range) = read {
            entry.add(range);
        } else {
            // A shader write anywhere in these lists disqualifies this key.
            *entry = Coverage::Dense;
        }
    }
}

pub(super) struct Plan {
    pub(super) spans: Spans,
    pub(super) gaps: Gaps,
}

impl Plan {
    pub(super) fn full(spans: Spans) -> Self {
        Self {
            spans,
            gaps: Gaps::default(),
        }
    }

    pub(super) fn joined<F: std::borrow::Borrow<ListFront>>(
        fronts: &[F],
        parts: &[usize],
        spans: Spans,
    ) -> Self {
        let mut plan = Self::full(spans);
        if !(enabled() || measuring()) || !parts.is_empty() {
            return plan;
        }
        let mut all = ByCopy::<Coverage>::default();
        for front in fronts {
            for (&key, &coverage) in &front.borrow().hints.0 {
                all.entry(key).or_default().merge(coverage);
            }
        }
        if all.is_empty() {
            return plan;
        }
        for (shadow, from, to) in &plan.spans {
            if to.saturating_sub(*from) <= MIN_GAP {
                continue;
            }
            let key = Arc::as_ptr(shadow) as usize;
            let Some(coverage) = all.get(&key) else {
                continue;
            };
            // State may have changed since the list closed. Never rely only
            // on Step::GpuWrite: picked UAVs and WC_NO_BACK can bypass it.
            if !shadow.shader_read_only() || shadow.writes_pending() {
                continue;
            }
            let (start, len) = shadow.span();
            if *from < start as usize || *to > start.saturating_add(len) as usize {
                continue;
            }
            if let Some(gap) = coverage.hole((*from, *to)) {
                plan.gaps.insert(key, gap);
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: usize = 1 << 20;

    #[test]
    fn late_uav_and_ambiguous_coverage_keep_the_original_span() {
        let s = Shadow::unbacked(0x1000000, std::ptr::null_mut(), 4 * M as u64, true);
        let start = s.span().0 as usize;
        let mut hints = Hints::default();
        hints.observe(&s, Some((start, start + M / 2)));
        hints.observe(&s, Some((start + 4 * M - M / 2, start + 4 * M)));
        let mut f = ListFront {
            hints,
            ..ListFront::default()
        };
        let make = |f: &ListFront, parts: &[usize]| {
            Plan::joined(
                std::slice::from_ref(f),
                parts,
                vec![(s.clone(), start, start + 4 * M)],
            )
        };
        assert_eq!(
            make(&f, &[]).gaps.len(),
            usize::from(enabled() || measuring())
        );
        assert!(make(&f, &[1]).gaps.is_empty());
        s.note_uav_view();
        assert!(make(&f, &[]).gaps.is_empty());
        f.hints.observe(&s, None);
        assert!(matches!(f.hints.0.values().next(), Some(Coverage::Dense)));
    }

    #[test]
    fn only_large_interior_aligned_gaps() {
        let mut c = Coverage::default();
        c.add((4 * M - M / 2, 4 * M));
        c.add((0, M / 2 + 1));
        assert_eq!(c.hole((0, 4 * M)), Some((M / 2 + ALIGN, 4 * M - M / 2)));
        assert_eq!(c.hole((0, 5 * M)), None);
        c.add((M / 2, 3 * M));
        assert_eq!(c.hole((0, 4 * M)), None);
        c.add((3 * M, 4 * M));
        assert_eq!(c.hole((0, 4 * M)), None);
    }

    #[test]
    fn unordered_reads_and_writes_never_leave_a_requested_byte_out() {
        let mut seed = 41u32;
        let mut hits = 0;
        for _ in 0..4096 {
            let mut all = Coverage::default();
            let mut reads = Vec::new();
            for _ in 0..2 {
                let mut c = Coverage::default();
                for _ in 0..=seed % 3 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let a = (seed as usize % 128) * ALIGN;
                    let r = (a, a + 1 + ((seed >> 16) as usize % M));
                    reads.push(r);
                    c.add(r);
                }
                all.merge(c);
            }
            let bounds = (
                reads.iter().map(|r| r.0).min().unwrap(),
                reads.iter().map(|r| r.1).max().unwrap(),
            );
            if let Some((a, b)) = all.hole(bounds) {
                hits += 1;
                assert!(reads.iter().all(|r| r.1 <= a || b <= r.0));
            }
            all.merge(Coverage::Dense);
            all.add((0, 1));
            assert!(all.hole(bounds).is_none());
        }
        assert!(hits > 0);
    }
}

// Temporary HW-05 diagnostic. In control mode build the same hints but never
// apply them. Count only actual dirty ranges and never export keys/addresses.
pub(super) fn measuring() -> bool {
    static STATS: OnceLock<bool> = OnceLock::new();
    cfg!(feature = "diagnostics")
        && *STATS.get_or_init(|| crate::switch::on("VICTORY_SPARSE_STATS"))
}

#[cfg(feature = "diagnostics")]
pub(super) fn record(gaps: &Gaps, dirty: &[(Arc<Shadow>, Vec<Range>)]) {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static GAPS: AtomicU64 = AtomicU64::new(0);
    static PLANNED: AtomicU64 = AtomicU64::new(0);
    static DIRTY: AtomicU64 = AtomicU64::new(0);
    static LAST: AtomicU64 = AtomicU64::new(0);
    if !measuring() {
        return;
    }
    CALLS.fetch_add(1, Relaxed);
    if !gaps.is_empty() {
        let mut bytes = 0u64;
        for (shadow, ranges) in dirty {
            if let Some(&(lo, hi)) = gaps.get(&(Arc::as_ptr(shadow) as usize)) {
                let start = shadow.span().0 as usize;
                for &(a, b) in ranges {
                    bytes += hi.min(start + b).saturating_sub(lo.max(start + a)) as u64;
                }
            }
        }
        GAPS.fetch_add(gaps.len() as u64, Relaxed);
        PLANNED.fetch_add(gaps.values().map(|(a, b)| (b - a) as u64).sum(), Relaxed);
        DIRTY.fetch_add(bytes, Relaxed);
    }
    let now = super::now_ms();
    let last = LAST.load(Relaxed);
    if now.saturating_sub(last) >= 3000
        && LAST.compare_exchange(last, now, Relaxed, Relaxed).is_ok()
    {
        tracing::info!(
            "SPARSE_REFRESH active={} submits={} holes={} planned_bytes={} dirty_in_holes={}",
            enabled(),
            CALLS.swap(0, Relaxed),
            GAPS.swap(0, Relaxed),
            PLANNED.swap(0, Relaxed),
            DIRTY.swap(0, Relaxed)
        );
    }
}
