//! Failure boundaries shared by the snapshot and copy-queue paths. Keep these
//! independent of D3D so faults can be exercised without losing a device.

/// No snapshot is needed only when the plan sends no bytes. A missing source
/// cannot fall back to mutable staging after the dirty ranges were drained.
pub(super) fn snapshot<M, P>(
    bytes: u64,
    pairs: bool,
    scatter: impl FnOnce() -> Option<P>,
    allocate: impl FnOnce(u64) -> Option<M>,
) -> Result<Option<(M, Option<P>)>, &'static str> {
    if bytes == 0 {
        return Ok(None);
    }
    let pass = if pairs {
        Some(scatter().ok_or("could not create the scatter pass")?)
    } else {
        None
    };
    let memory = allocate(bytes).ok_or("could not allocate upload memory")?;
    Ok(Some((memory, pass)))
}

#[derive(Debug, PartialEq)]
pub(super) enum Failure<E> {
    NotSent(E),
    Unconfirmed(E),
}

/// Execute has no status. Once called, neither the memory nor the allocator
/// may be returned on an error from Signal.
pub(super) fn submit<L, E>(
    recorded: Result<L, E>,
    execute: impl FnOnce(L),
    signal: impl FnOnce() -> Result<(), E>,
) -> Result<(), Failure<E>> {
    execute(recorded.map_err(Failure::NotSent)?);
    signal().map_err(Failure::Unconfirmed)
}

/// The consumer needs a queue dependency or a successful synchronous wait.
pub(super) fn wait<E>(
    drawing: Result<(), E>,
    cpu: impl FnOnce(&E) -> Result<(), E>,
) -> Result<(), (E, E)> {
    drawing.or_else(|gpu| cpu(&gpu).map_err(|err| (gpu, err)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_requires_all_nonempty_inputs() {
        let no_pass = snapshot::<(), ()>(8, true, || None, |_| unreachable!());
        assert_eq!(no_pass, Err("could not create the scatter pass"));
        for pairs in [false, true] {
            let no_memory = snapshot::<(), _>(8, pairs, || Some(1), |_| None);
            assert_eq!(no_memory, Err("could not allocate upload memory"));
        }
        assert_eq!(snapshot(8, true, || Some(1), Some), Ok(Some((8, Some(1)))));
    }

    #[test]
    fn empty_and_copy_only_uploads_skip_scatter() {
        let empty = snapshot::<(), ()>(0, false, || unreachable!(), |_| unreachable!());
        assert_eq!(empty, Ok(None));
        let runs = snapshot::<_, ()>(512, false, || unreachable!(), Some);
        assert_eq!(runs, Ok(Some((512, None))));
    }

    #[test]
    fn only_recording_failure_allows_fallback() {
        let result = submit::<(), _>(Err("close"), |_| unreachable!(), || unreachable!());
        assert_eq!(result, Err(Failure::NotSent("close")));
        for signal in [Ok(()), Err("signal")] {
            let executed = std::cell::Cell::new(false);
            let result = submit(
                Ok(()),
                |()| executed.set(true),
                || {
                    assert!(executed.get());
                    signal
                },
            );
            assert!(executed.get());
            assert_eq!(result, signal.map_err(Failure::Unconfirmed));
        }
    }

    #[test]
    fn wait_requires_one_successful_path() {
        assert_eq!(wait::<()>(Ok(()), |_| unreachable!()), Ok(()));
        assert_eq!(wait(Err("queue"), |_| Ok(())), Ok(()));
        assert_eq!(wait(Err("queue"), |_| Err("cpu")), Err(("queue", "cpu")));
    }
}
