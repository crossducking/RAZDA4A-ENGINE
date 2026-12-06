//! Object lifetime counters for title pipelines, independent of Phase 2.
//! The lock orders publication, first demand and release. Only an enabled
//! observer takes it, and never during compilation or while awaiting a PSO.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use super::make::speculative_cap;

const TRACKED: u8 = 1;
const EARLY: u8 = 2;
const DEFERRED: u8 = 4;
const ASKED: u8 = 8;
const PREWARMED: u8 = 16;
const BOUND: u8 = 32;
const DROPPED: u8 = 64;

#[derive(Clone, Copy, Default)]
struct Counts {
    pending_live: u64,
    released: u64,
    eligible: u64,
    eligible_admitted: u64,
    prewarmed_created: u64,
    prewarmed_live: u64,
    prewarmed_unasked_live: u64,
    prewarmed_unbound_live: u64,
    prewarmed_first_bound: u64,
    prewarmed_released_unasked: u64,
    deferred: u64,
    deferred_unasked_live: u64,
    deferred_requested: u64,
    deferred_released_unasked: u64,
    requested: u64,
    first_bound: u64,
    first_waits: u64,
    first_wait_us: u64,
    first_unavailable: u64,
    first_drop_reported: u64,
    deferred_first_waits: u64,
    deferred_first_unavailable: u64,
    deferred_first_drop_reported: u64,
}

fn totals() -> MutexGuard<'static, Counts> {
    static TOTALS: OnceLock<Mutex<Counts>> = OnceLock::new();
    TOTALS.get_or_init(|| Mutex::new(Counts::default())).lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        speculative_cap().is_some() || std::env::var_os("VICTORY_PSO_LIFETIME").is_some_and(|v| v == "1")
    })
}

pub(super) struct Life(AtomicU8);

impl Life {
    pub(super) fn new(tracked: bool) -> Self {
        if tracked {
            totals().pending_live += 1;
        }
        Self(AtomicU8::new(if tracked { TRACKED } else { 0 }))
    }

    /// The title object is still private to its constructor; cold policy has
    /// resolved and no caller or worker has observed this pipeline yet.
    pub(super) fn early(&self, eligible: bool, defer: bool) {
        if self.0.load(Relaxed) == 0 {
            return;
        }
        let mut counts = totals();
        counts.eligible += u64::from(eligible);
        counts.eligible_admitted += u64::from(eligible && !defer);
        if defer {
            counts.deferred += 1;
            counts.deferred_unasked_live += 1;
        }
        self.0.store(TRACKED | if defer { DEFERRED } else { EARLY }, Relaxed);
    }

    pub(super) fn request(&self) {
        if self.0.load(Relaxed) & (TRACKED | ASKED) != TRACKED {
            return;
        }
        let mut counts = totals();
        let state = self.0.load(Relaxed);
        if state & ASKED != 0 {
            return;
        }
        self.0.store(state | ASKED, Relaxed);
        counts.requested += 1;
        if state & PREWARMED != 0 {
            counts.prewarmed_unasked_live -= 1;
        }
        if state & DEFERRED != 0 {
            counts.deferred_unasked_live -= 1;
            counts.deferred_requested += 1;
        }
    }

    pub(super) fn publish<T>(&self, cell: &OnceLock<Option<T>>, value: Option<T>) {
        if self.0.load(Relaxed) == 0 || value.is_none() {
            let _ = cell.set(value);
            return;
        }
        let mut counts = totals();
        let result = cell.set(value);
        if result.is_err() {
            drop(counts);
            drop(result);
            return;
        }
        let state = self.0.load(Relaxed);
        if state & (EARLY | ASKED) == EARLY {
            self.0.store(state | PREWARMED, Relaxed);
            counts.prewarmed_created += 1;
            counts.prewarmed_live += 1;
            counts.prewarmed_unasked_live += 1;
            counts.prewarmed_unbound_live += 1;
        }
    }

    pub(super) fn first_resolution(&self, waited: Option<Duration>, unavailable: bool) {
        let state = self.0.load(Relaxed);
        if state == 0 {
            return;
        }
        let mut counts = totals();
        if let Some(waited) = waited {
            counts.first_waits += 1;
            counts.first_wait_us += waited.as_micros() as u64;
            counts.deferred_first_waits += u64::from(state & DEFERRED != 0);
        }
        if unavailable {
            counts.first_unavailable += 1;
            counts.deferred_first_unavailable += u64::from(state & DEFERRED != 0);
        }
    }

    pub(super) fn needs_bind(&self) -> bool {
        self.0.load(Relaxed) & (TRACKED | BOUND) == TRACKED
    }

    pub(super) fn bind(&self) {
        if !self.needs_bind() {
            return;
        }
        let mut counts = totals();
        let state = self.0.load(Relaxed);
        if state & BOUND != 0 {
            return;
        }
        self.0.store(state | BOUND, Relaxed);
        counts.first_bound += 1;
        if state & PREWARMED != 0 {
            counts.prewarmed_unbound_live -= 1;
            counts.prewarmed_first_bound += 1;
        }
    }

    pub(super) fn note_drop(&self) {
        let qualifies = |state| state & (TRACKED | ASKED | BOUND | DROPPED) == TRACKED | ASKED;
        if !qualifies(self.0.load(Relaxed)) {
            return;
        }
        let mut counts = totals();
        let state = self.0.load(Relaxed);
        if qualifies(state) {
            self.0.store(state | DROPPED, Relaxed);
            counts.first_drop_reported += 1;
            counts.deferred_first_drop_reported += u64::from(state & DEFERRED != 0);
        }
    }
}

impl Drop for Life {
    fn drop(&mut self) {
        let state = *self.0.get_mut();
        if state == 0 {
            return;
        }
        let mut counts = totals();
        counts.pending_live -= 1;
        counts.released += 1;
        if state & PREWARMED != 0 {
            counts.prewarmed_live -= 1;
            if state & BOUND == 0 {
                counts.prewarmed_unbound_live -= 1;
            }
            if state & ASKED == 0 {
                counts.prewarmed_unasked_live -= 1;
                counts.prewarmed_released_unasked += 1;
            }
        }
        if state & (DEFERRED | ASKED) == DEFERRED {
            counts.deferred_unasked_live -= 1;
            counts.deferred_released_unasked += 1;
        }
    }
}

pub(super) fn report() {
    if !enabled() {
        return;
    }
    let counts = *totals();
    let ram = crate::host::ram_sample();
    tracing::info!(
        target: "pso_lifetime",
        pending_live = counts.pending_live,
        pending_released_total = counts.released,
        eligible_early_total = counts.eligible,
        eligible_early_admitted = counts.eligible_admitted,
        prewarmed_total = counts.prewarmed_created,
        prewarmed_live = counts.prewarmed_live,
        prewarmed_unasked_live = counts.prewarmed_unasked_live,
        prewarmed_unbound_live = counts.prewarmed_unbound_live,
        prewarmed_first_bound = counts.prewarmed_first_bound,
        prewarmed_released_unasked = counts.prewarmed_released_unasked,
        deferred_total = counts.deferred,
        deferred_unasked_live = counts.deferred_unasked_live,
        deferred_requested = counts.deferred_requested,
        deferred_released_unasked = counts.deferred_released_unasked,
        first_requested = counts.requested,
        first_host_bound = counts.first_bound,
        first_waits = counts.first_waits,
        first_wait_us = counts.first_wait_us,
        first_unavailable = counts.first_unavailable,
        first_drop_reported = counts.first_drop_reported,
        deferred_first_waits = counts.deferred_first_waits,
        deferred_first_unavailable = counts.deferred_first_unavailable,
        deferred_first_drop_reported = counts.deferred_first_drop_reported,
        working_set_bytes = ram.map(|sample| sample.0),
        process_commit_bytes = ram.map(|sample| sample.1),
        available_ram_bytes = ram.map(|sample| sample.2),
        "PSO_LIFETIME"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prewarm_publication_and_first_demand_are_ordered() {
        let life = Life::new(true);
        life.early(true, false);
        let cell = OnceLock::new();
        Life::publish(&life, &cell, Some(1));
        assert_eq!(life.0.load(Relaxed), TRACKED | EARLY | PREWARMED);
        life.request();
        life.bind();
        life.bind();
        assert_eq!(life.0.load(Relaxed), TRACKED | EARLY | PREWARMED | ASKED | BOUND);

        let demanded = Life::new(true);
        demanded.early(true, false);
        demanded.request();
        demanded.note_drop();
        demanded.note_drop();
        let cell = OnceLock::new();
        demanded.publish(&cell, Some(2));
        demanded.publish(&cell, Some(3));
        assert_eq!(cell.get(), Some(&Some(2)));
        assert_eq!(demanded.0.load(Relaxed), TRACKED | EARLY | ASKED | DROPPED);
    }

    #[test]
    fn simultaneous_publication_and_demand_balance_retained_unasked() {
        for _ in 0..8 {
            let life = Life::new(true);
            life.early(true, false);
            let cell = OnceLock::new();
            let ready = std::sync::Barrier::new(2);
            std::thread::scope(|s| {
                s.spawn(|| {
                    ready.wait();
                    life.publish(&cell, Some(1));
                });
                ready.wait();
                life.request();
            });
            assert_eq!(cell.get(), Some(&Some(1)));
            assert_eq!(life.0.load(Relaxed) & ASKED, ASKED);
            // Dropping either ordering must also release one live object.
        }
    }
}
