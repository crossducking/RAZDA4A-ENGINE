//! Diagnostics: a timeline of a few frames. `VICTORY_TIMELINE=<file>` writes
//! one, from the first present after `VICTORY_TIMELINE_AT` seconds (60) on
//! and for `VICTORY_TIMELINE_FRAMES` frames (3);
//! `VICTORY_TIMELINE=<from s>[+<from s>..],<frames>,<file>` one for each of
//! the times (each in a file of its own, the second in its name): a Chrome trace (JSON, for
//! `chrome://tracing` or Perfetto) and beside it a text summary (`.txt`)
//! with the chain of work and waits each frame's present came out of.
//!
//! What is recorded while it runs, by every thread:
//! - spans of ours ([`span`]): the title's calls, the submitting thread's
//!   stages, the relay's, the pools' jobs, texture and streaming work;
//! - thin recording, chunk and behind job IDs through to the physical fence;
//! - samples of title-thread stacks (disable with `VICTORY_TIMELINE_SAMPLE=0`);
//! - waits and the wake-ups that end them ([`hooks`]): the functions the
//!   title's threads wait with (its imports are bound to wrappers) and those
//!   our own code does (the entries of our own import table: every contended
//!   lock, condition and park of the standard library is a `WaitOnAddress`),
//!   each with the thread that woke it and where it waited;
//! - kernel calls on the address space that took long;
//! - the card: when each submission began and ended on it (timestamps).
//!
//! In the JSON category `command_readiness`, pairs `a, b` are:
//! - `thin.chunk_queued` / `thin.translate`: recording ID, chunk ID;
//! - `thin.close`, `thin.ready`, `thin.dequeue`, `thin.done`, `thin.wait_done`,
//!   `thin.wait_preceding` and `thin.permit`: recording ID, 0;
//! - `thin.permit_limit` / `thin.permit_recheck`: cap, tracked active workers;
//!   match to the enclosing `thin.permit` on the same thread. Cap 0 means unbounded;
//! - `behind.enqueue` / `behind.start`: behind job ID, recording ID;
//!   `behind.unfold`: behind job ID, number of recordings;
//! - `host.member_job` / `host.member_recording` / `host.member_fence`:
//!   dispatch member ID, then its job ID / recording ID / physical fence.
//!   The fence matches the `ExecuteCommandLists` event (and calibrated GPU range).
//!   One physical fence can cover several jobs. One job can span several fences;
//! - `behind.present_queued`: title frame number, behind job ID;
//!   `behind.present` and `title.present_return`: title frame number, 0.
//!
//! Behind job IDs are the line's entry numbers plus one. Readiness is traced
//! for thin lists sent through the behind lane. Work already in flight at
//! capture start may be missing its earlier events. Completed spans need both
//! endpoints in the same capture. A missing GPU range is not evidence of no work.
//!
//! Without the variable nothing is wrapped and a span is one load of a
//! flag; a build without `diagnostics` has nothing of it.

#[cfg(all(windows, feature = "diagnostics"))]
mod hooks;
#[cfg(all(windows, feature = "diagnostics"))]
mod record;
#[cfg(all(windows, feature = "diagnostics"))]
mod report;

#[cfg(all(windows, feature = "diagnostics"))]
pub use hooks::import;
#[cfg(all(windows, feature = "diagnostics"))]
pub use record::{Span, span};
#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) use record::{called, card_wait, command, command_span, on, polled, presented, sent, ticks, title_thread, told};

/// A span of ours: from where it is made until it is dropped.
#[cfg(not(all(windows, feature = "diagnostics")))]
pub struct Span;

#[cfg(not(all(windows, feature = "diagnostics")))]
impl Span {
    /// The span ends here and another begins.
    #[inline(always)]
    pub fn next(&mut self, _name: &'static str) {}

    /// The span ends here.
    #[inline(always)]
    pub fn end(self) {}
}

/// A span named `name`.
#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
pub fn span(_name: &'static str) -> Span {
    Span
}
