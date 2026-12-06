//! An optional deadline index for the texture heap pass. A slot lives in
//! exactly one of 'later', 'retry' or 'fresh'. Handing a write to a pass
//! never dequeues it: the byte/time cap may stop that pass at any point.
use super::{TextureQueue, Waiting};
use std::collections::{BTreeMap, BTreeSet};

type Ready = BTreeSet<(u64, u32)>; // (write, slot)
type Selection = (Vec<(u32, u64)>, [u64; 5]);

#[derive(Default)]
pub(super) struct Schedule {
    frame: u64,
    later: BTreeSet<(u64, u32)>, // (due, slot)
    retry: Ready,
    fresh: Ready,
    // Writes can arrive out of frame order from different recording threads.
    ages: BTreeMap<u64, usize>,
    away: u64,
    partial: u64,
    prefer_events: bool,
    turn: usize,
}

impl Schedule {
    pub(super) fn configured() -> Option<Box<Self>> {
        static MODE: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
        let events = (*MODE.get_or_init(|| {
            let mode = std::env::var("VICTORY_TEXTURE_SCHEDULER").ok()?;
            let events = match mode.as_str() {
                "indexed" => false,
                "events" => true,
                _ => return None,
            };
            tracing::info!("texture deadline index enabled: {mode}");
            Some(events)
        }))?;
        Some(Box::new(Self { prefer_events: events, ..Self::default() }))
    }

    fn ready(&mut self, w: &Waiting) -> &mut Ready {
        if w.looks == 0 && w.mapped == 0 { &mut self.fresh } else { &mut self.retry }
    }

    fn activate(&mut self, index: u32, w: &Waiting) {
        let added = self.ready(w).insert((w.write, index));
        debug_assert!(added);
        *self.ages.entry(w.written).or_default() += 1;
    }

    pub(super) fn insert(&mut self, index: u32, w: &Waiting) {
        self.partial += u64::from(w.mapped > 0);
        self.away += u64::from(w.mapped == 0 && w.looks > 0);
        if w.due <= self.frame {
            self.activate(index, w);
        } else {
            let added = self.later.insert((w.due, index));
            debug_assert!(added);
        }
    }

    pub(super) fn remove(&mut self, index: u32, w: &Waiting) {
        self.partial -= u64::from(w.mapped > 0);
        self.away -= u64::from(w.mapped == 0 && w.looks > 0);
        if w.due <= self.frame {
            let removed = self.ready(w).remove(&(w.write, index));
            debug_assert!(removed);
            let count = self.ages.get_mut(&w.written).expect("indexed texture age");
            *count -= 1;
            if *count == 0 {
                self.ages.remove(&w.written);
            }
        } else {
            let removed = self.later.remove(&(w.due, index));
            debug_assert!(removed);
        }
    }

    fn select(&mut self, max: usize) -> Vec<(u32, u64)> {
        let n = max.min(self.retry.len() + self.fresh.len());
        let mut out = Vec::with_capacity(n);
        let mut retry = self.retry.iter();
        let mut fresh = self.fresh.iter();
        let mut newest = [true; 2];
        // "indexed" is identical to the old pass. "events" gives two
        // turns in three to writes and mapping notifications. Rotate the
        // first turn and oldest end even if only one slot fits a frame.
        let phase = self.turn;
        if self.prefer_events && n != 0 {
            self.turn = (phase + 1) % 6;
        }
        if self.prefer_events && phase >= 3 {
            newest = [false; 2];
        }
        for i in 0..n {
            let prefer_fresh = if self.prefer_events { (i + phase) % 3 != 2 } else { i % 2 == 1 };
            let take_fresh = retry.len() == 0 || (prefer_fresh && fresh.len() != 0);
            let source = if take_fresh { &mut fresh } else { &mut retry };
            let next = &mut newest[usize::from(take_fresh)];
            let entry = if *next { source.next_back() } else { source.next() };
            *next = !*next;
            let &(write, index) = entry.expect("nonempty texture lane");
            out.push((index, write));
        }
        out
    }
}

impl TextureQueue {
    pub(super) fn scheduled(&mut self, frame: u64, max: usize) -> Option<Selection> {
        let schedule = self.schedule.as_mut()?;
        // A late worker may still be preparing an earlier frame. The original
        // read-only selector handles it without moving live deadlines back.
        if frame < schedule.frame {
            return None;
        }
        schedule.frame = frame;
        while let Some(&(due, index)) = schedule.later.first() {
            if due > frame {
                break;
            }
            schedule.later.pop_first();
            schedule.activate(index, &self.slots[&index]);
        }
        let census = [
            self.slots.len() as u64,
            (schedule.retry.len() + schedule.fresh.len()) as u64,
            schedule.away,
            schedule.partial,
            schedule.ages.first_key_value().map_or(0, |(&written, _)| frame.saturating_sub(written)),
        ];
        Some((schedule.select(max), census))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::descriptor::host::TextureRecheck;

    fn queue(events: bool) -> TextureQueue {
        TextureQueue {
            schedule: Some(Box::new(Schedule { prefer_events: events, ..Schedule::default() })),
            ..TextureQueue::default()
        }
    }

    fn check(q: &mut TextureQueue, frame: u64, max: usize, events: bool) {
        let (mut got, counts) = q.scheduled(frame, max).unwrap();
        assert_eq!(counts, q.census(frame));
        let s = q.schedule.as_ref().unwrap();
        assert_eq!(s.retry.len() + s.fresh.len() + s.later.len(), q.slots.len());
        assert_eq!(s.ages.values().sum::<usize>(), counts[1] as usize);
        let expected = q.due(frame, max);
        if events {
            assert_eq!(got.len(), expected.len());
            let mut all = q.due(frame, usize::MAX);
            all.sort_unstable();
            got.sort_unstable();
            assert!(got.iter().all(|slot| all.binary_search(slot).is_ok()));
            assert!(got.windows(2).all(|p| p[0] != p[1]));
            if max >= all.len() {
                assert_eq!(got, all);
            }
        } else {
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn queue_deadlines_match_the_original_across_rewrites_and_retries() {
        for events in [false, true] {
            let mut q = queue(events);
            let mut seed = 131u32;
            for frame in 0..320u64 {
                for _ in 0..32 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let index = (seed >> 14) % 139;
                    let due = frame + u64::from(seed % 13);
                    let Some(w) = q.slots.get(&index).copied() else {
                        q.written(index, frame, due, false);
                        continue;
                    };
                    let write = w.write;
                    match seed >> 28 {
                        0 => q.written(index, frame, due, true),
                        1 => q.written(index, frame, due, false),
                        2 => q.done(index, write),
                        3 => q.remove(index),
                        4 => q.hold(index, write, due),
                        5 => { q.room(frame); }
                        6 => q.partly(index, write, due, 16384),
                        7 => q.recheck(index, write, due, TextureRecheck { fingerprint: 42, ..Default::default() }),
                        8..=10 => {
                            q.changed(index, frame, due);
                            q.later(index, write, frame, 2);
                            q.hold(index, write, u64::MAX);
                            q.done(index, write);
                        }
                        _ => q.later(index, write, frame, 7),
                    }
                }
                for max in [0, 1, 7, 64, 4096] {
                    check(&mut q, frame, max, events);
                }
                if frame > 0 {
                    assert!(q.scheduled(frame - 1, 7).is_none());
                }
            }
            check(&mut q, u64::MAX, 4096, events);
        }
    }

    #[test]
    fn new_mapping_wakes_a_sleeping_slot_and_supersedes_stale_completion() {
        let mut q = queue(true);
        q.written(1, 0, 0, false);
        let old = q.writes;
        q.later(1, old, 5, 8);
        q.later(1, old, 6, 8);
        q.later(1, old, 8, 8);
        assert!(q.scheduled(9, 10).unwrap().0.is_empty());
        q.changed(1, 9, 10);
        let new = q.writes;
        q.done(1, old);
        q.partly(1, old, 50, 128);
        assert!(q.scheduled(9, 10).unwrap().0.is_empty());
        for _ in 0..2 {
            assert_eq!(q.scheduled(10, 1).unwrap().0, [(1, new)]);
        }
        q.done(1, new);
        assert_eq!(q.scheduled(12, 1).unwrap().1, [0; 5]);
    }

    #[test]
    fn one_slot_passes_give_old_retries_and_new_writes_a_turn() {
        let mut q = queue(true);
        for i in 0..6 {
            q.written(i, 0, 0, false);
            if i < 3 {
                q.later(i, q.writes, 0, 1);
            }
        }
        let first: Vec<_> = (6..24).step_by(3).map(|t| {
            assert!(q.scheduled(t, 0).unwrap().0.is_empty());
            q.scheduled(t, 1).unwrap().0[0].0
        }).collect();
        assert_eq!(first, [5, 5, 2, 3, 3, 0]);
        for frame in (24..240).step_by(3) {
            q.written(100 + frame as u32, frame, frame, false);
            let (slot, write) = q.scheduled(frame, 1).unwrap().0[0];
            q.done(slot, write);
        }
        assert!((0..6).all(|i| !q.slots.contains_key(&i)));
    }
}
