//! Optional long spans for joining the submit thread to Windows scheduling
//! events by QPC and TID. A group connects a wide call to its worker jobs.
//! Only whole spans >= 2 ms are emitted. They nest and must not be summed.
//! Presentation anchors map QPC to pacing.csv independently of log latency.
#[cfg(not(feature = "diagnostics"))]
mod imp {
    pub(crate) struct Span;
    impl Span {
        pub(crate) fn new(_: &'static str) -> Self { Self }
        pub(crate) fn next(&mut self, _: &'static str) {}
        pub(crate) fn group(&mut self) -> u64 { 0 }
        pub(crate) fn job(_: u64) -> Self { Self }
    }
    pub(crate) fn anchor(_: std::time::Duration) {}
}

#[cfg(feature = "diagnostics")]
mod imp {
    use crate::timeline::ticks;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::sync::mpsc::{SyncSender, sync_channel};

    struct Event {
        stage: &'static str,
        tid: u32,
        start: u64,
        end: u64,
        group: u64,
    }

    struct Sink {
        tx: SyncSender<Event>,
        threshold: u64,
    }

    static LOST: AtomicU64 = AtomicU64::new(0);

    fn sink() -> Option<&'static Sink> {
        static SINK: OnceLock<Option<Sink>> = OnceLock::new();
        SINK.get_or_init(|| {
            if std::env::var("VICTORY_SUBMIT_PROBE").as_deref() != Ok("1") {
                return None;
            }
            let mut freq = 0;
            // SAFETY: a valid out pointer to a 64-bit counter frequency.
            unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut freq) };
            if freq <= 0 {
                return None;
            }
            let (tx, rx) = sync_channel::<Event>(4096);
            // Do not format log lines or wait for a slow writer under a GPU lock.
            std::thread::Builder::new().name("submit-probe".into()).spawn(move || {
                tracing::info!(target: "victory_gpu::host", "SUBMIT_PROBE qpc_hz={freq} min_us=2000");
                for Event { stage, tid, start, end, group } in rx {
                    let lost = LOST.load(Relaxed);
                    tracing::info!(target: "victory_gpu::host", "SUBMIT_QPC {stage} {tid} {start} {end} {group} {lost}");
                }
            }).ok()?;
            Some(Sink { tx, threshold: (freq as u64).div_ceil(500) })
        }).as_ref()
    }

    impl Sink {
        fn emit(&self, stage: &'static str, start: u64, end: u64, group: u64) {
            let tid = crate::host::thread_id();
            if self.tx.try_send(Event { stage, tid, start, end, group }).is_err() {
                LOST.fetch_add(1, Relaxed);
            }
        }
    }

    pub(crate) struct Span {
        sink: Option<&'static Sink>,
        stage: &'static str,
        start: u64,
        group: u64,
    }

    impl Span {
        pub(crate) fn new(stage: &'static str) -> Self {
            let sink = sink();
            Self { sink, stage, start: sink.map_or(0, |_| ticks()), group: 0 }
        }

        pub(crate) fn group(&mut self) -> u64 {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            if self.sink.is_some() {
                self.group = NEXT.fetch_add(1, Relaxed);
            }
            self.group
        }

        pub(crate) fn job(group: u64) -> Self {
            let mut job = Self::new("job");
            job.group = group;
            job
        }

        pub(crate) fn next(&mut self, stage: &'static str) {
            if let Some(sink) = self.sink {
                let end = ticks();
                if end.saturating_sub(self.start) >= sink.threshold {
                    sink.emit(self.stage, self.start, end, self.group);
                }
                self.stage = stage;
                self.start = end;
            }
        }
    }

    impl Drop for Span {
        fn drop(&mut self) { self.next("end"); }
    }

    // Anchors encode elapsed microseconds in the group field.
    pub(crate) fn anchor(elapsed: std::time::Duration) {
        static LAST: AtomicU64 = AtomicU64::new(u64::MAX);
        if let Some(sink) = sink() {
            let sec = elapsed.as_secs();
            if LAST.load(Relaxed) != sec {
                let now = ticks();
                LAST.store(sec, Relaxed);
                sink.emit("anchor", now, now, elapsed.as_micros() as u64);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn slow_spans_keep_their_stage_and_group() {
            let (tx, rx) = sync_channel(4);
            let sink = Box::leak(Box::new(Sink { tx, threshold: 1 }));
            let mut span = Span { sink: Some(sink), stage: "first", start: ticks(), group: 0 };
            let group = span.group();
            assert_ne!(group, 0);
            while ticks() == span.start { std::hint::spin_loop(); }
            span.next("second");
            while ticks() == span.start { std::hint::spin_loop(); }
            drop(span);
            let first = rx.try_recv().unwrap();
            let second = rx.try_recv().unwrap();
            assert_eq!((first.stage, second.stage), ("first", "second"));
            assert_eq!((first.group, second.group), (group, group));
            assert_eq!(first.end, second.start);
            assert_eq!(first.tid, crate::host::thread_id());
        }

        #[test]
        fn short_spans_do_not_emit() {
            let (tx, rx) = sync_channel(1);
            let sink = Box::leak(Box::new(Sink { tx, threshold: u64::MAX }));
            drop(Span { sink: Some(sink), stage: "short", start: ticks(), group: 0 });
            assert!(rx.try_recv().is_err());
        }
    }
}

pub(crate) use imp::{Span, anchor};
