//! Optional process-lifetime residency for the main title's executable image pages.

use std::io;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use windows_sys::Win32::System::Memory::{
    GetProcessWorkingSetSizeEx, MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE,
    PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD,
    QUOTA_LIMITS_HARDWS_MAX_ENABLE, QUOTA_LIMITS_HARDWS_MIN_ENABLE, SetProcessWorkingSetSizeEx,
    VirtualLock, VirtualQuery, VirtualUnlock,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::LoadedImage;

const LOCK_BUDGET: usize = 112 * 1024 * 1024;
// Windows reserves part of the working-set minimum for its own accounting.
const LOCK_HEADROOM: usize = 4 * 1024 * 1024;

// VirtualLock does not reference-count overlapping locks. Also, the quota we
// temporarily raise belongs to the entire current process.
static LEASE: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct WorkingSet {
    min: usize,
    max: usize,
    flags: u32,
}

impl WorkingSet {
    fn current() -> Result<Self> {
        let mut current = Self::default();
        // SAFETY: valid output pointers and the current-process pseudo handle.
        if unsafe {
            GetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                &mut current.min,
                &mut current.max,
                &mut current.flags,
            )
        } == 0
        {
            return Err(io::Error::last_os_error()).context("reading working-set limits");
        }
        Ok(current)
    }

    fn for_lock(self, bytes: usize) -> Result<Self> {
        let needed = bytes + LOCK_HEADROOM;
        if (self.min < needed && self.flags & QUOTA_LIMITS_HARDWS_MIN_ENABLE != 0)
            || (self.max < needed && self.flags & QUOTA_LIMITS_HARDWS_MAX_ENABLE != 0)
        {
            bail!("existing hard working-set limits do not allow this lock");
        }
        Ok(Self {
            min: self.min.max(needed),
            max: self.max.max(needed),
            flags: self.flags,
        })
    }

    fn set(self) -> Result<()> {
        // SAFETY: changes only the current process's working-set limits. The
        // OS checks quota and privileges; the caller does not adjust tokens.
        if unsafe {
            SetProcessWorkingSetSizeEx(GetCurrentProcess(), self.min, self.max, self.flags)
        } == 0
        {
            return Err(io::Error::last_os_error()).context("setting working-set limits");
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Range {
    start: usize,
    len: usize,
}

pub(crate) struct LockedCode<'image> {
    _image: &'image LoadedImage,
    _lease: MutexGuard<'static, ()>,
    original_limits: Option<WorkingSet>,
    locked: Vec<Range>,
}

impl Drop for LockedCode<'_> {
    fn drop(&mut self) {
        for range in self.locked.iter().rev() {
            // SAFETY: these pages were individually locked by this guard and
            // the main title image is still mapped.
            if unsafe { VirtualUnlock(range.start as _, range.len) } == 0 {
                tracing::warn!(
                    bytes = range.len,
                    error = %io::Error::last_os_error(),
                    "could not unlock title executable pages"
                );
            }
        }
        if let Some(original) = self.original_limits
            && let Err(error) = original.set()
        {
            tracing::warn!(%error, "could not restore title working-set limits");
        }
    }
}

fn executable(protect: u32) -> bool {
    protect & PAGE_GUARD == 0
        && matches!(
            protect & 0xff,
            PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
        )
}

fn code_ranges(image: &LoadedImage, page: usize) -> Result<Vec<Range>> {
    let base = image.base();
    let size = image.info().size_of_image as usize;
    let end = base
        .checked_add(size)
        .context("invalid title image extent")?;
    if page == 0 || size == 0 || base % page != 0 || end % page != 0 {
        bail!("title image is not page aligned");
    }
    let mut at = base;
    let mut ranges = Vec::new();
    while at < end {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: VirtualQuery does not dereference the input address. The
        // writable output has the ABI's complete MEMORY_BASIC_INFORMATION.
        if unsafe { VirtualQuery(at as _, &mut region, std::mem::size_of_val(&region)) } == 0 {
            return Err(io::Error::last_os_error()).context("querying title image");
        }
        let start = region.BaseAddress as usize;
        let next = start
            .checked_add(region.RegionSize)
            .context("invalid virtual memory extent")?
            .min(end);
        if start > at || next <= at || next % page != 0 {
            bail!("invalid virtual memory region inside the title extent");
        }
        if region.AllocationBase as usize == base
            && region.Type == MEM_IMAGE
            && region.State == MEM_COMMIT
            && executable(region.Protect)
        {
            ranges.push(Range {
                start: at,
                len: next - at,
            });
        }
        at = next;
    }
    Ok(ranges)
}

pub(crate) fn lock_if_requested(image: &LoadedImage) -> Option<LockedCode<'_>> {
    if std::env::var_os("VICTORY_TITLE_CODE_LOCK").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return None;
    }
    let started = Instant::now();
    let mut candidate_bytes = 0;
    match lock(image, &mut candidate_bytes) {
        Ok(guard) => {
            let locked_bytes: usize = guard.locked.iter().map(|range| range.len).sum();
            tracing::info!(
                candidate_bytes,
                locked_bytes,
                budget_bytes = LOCK_BUDGET,
                elapsed_ms = started.elapsed().as_millis() as u64,
                quota_raised = guard.original_limits.is_some(),
                "title executable pages locked"
            );
            Some(guard)
        }
        Err(error) => {
            tracing::warn!(
                candidate_bytes,
                budget_bytes = LOCK_BUDGET,
                elapsed_ms = started.elapsed().as_millis() as u64,
                error = %format_args!("{error:#}"),
                "title executable page lock unavailable"
            );
            None
        }
    }
}

fn lock<'image>(
    image: &'image LoadedImage,
    candidate_bytes: &mut usize,
) -> Result<LockedCode<'image>> {
    if image.info().is_dll() {
        bail!("only the main title image can be locked");
    }
    let lease = LEASE
        .try_lock()
        .map_err(|_| anyhow::anyhow!("title residency lease unavailable"))?;
    let mut info = SYSTEM_INFO::default();
    // SAFETY: GetSystemInfo initializes the output structure.
    unsafe { GetSystemInfo(&mut info) };
    let page = info.dwPageSize as usize;
    let ranges = code_ranges(image, page)?;
    let bytes = ranges.iter().map(|range| range.len).sum();
    *candidate_bytes = bytes;
    if bytes == 0 || bytes > LOCK_BUDGET {
        bail!("title executable extent is empty or over budget");
    }

    let current = WorkingSet::current()?;
    let requested = current.for_lock(bytes)?;
    let mut guard = LockedCode {
        _image: image,
        _lease: lease,
        original_limits: None,
        locked: Vec::with_capacity(ranges.len()),
    };
    if requested != current {
        requested.set()?;
        guard.original_limits = Some(current);
        let effective = WorkingSet::current()?;
        let hard = QUOTA_LIMITS_HARDWS_MIN_ENABLE | QUOTA_LIMITS_HARDWS_MAX_ENABLE;
        if effective.min < requested.min
            || effective.max < requested.max
            || effective.flags & hard != current.flags & hard
        {
            bail!("effective working-set limits differ from the requested limits");
        }
    }

    for range in ranges {
        guard.locked.push(Range {
            start: range.start,
            len: 0,
        });
        let locked = guard.locked.last_mut().expect("just added the range");
        for at in (range.start..range.start + range.len).step_by(page) {
            // SAFETY: one committed executable page of the live image. Lock
            // one page at a time so rollback only unlocks successful pages,
            // without evicting any never-locked pages via VirtualUnlock.
            if unsafe { VirtualLock(at as _, page) } == 0 {
                let error = io::Error::last_os_error();
                if locked.len == 0 {
                    guard.locked.pop();
                }
                return Err(error).context("locking an executable title page");
            }
            locked.len += page;
        }
    }
    Ok(guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{PAGE_NOACCESS, PAGE_READWRITE};

    #[test]
    fn only_unguarded_executable_protection_is_eligible() {
        assert!(executable(PAGE_EXECUTE_READ));
        assert!(executable(PAGE_EXECUTE_WRITECOPY));
        assert!(!executable(PAGE_EXECUTE_READ | PAGE_GUARD));
        assert!(!executable(PAGE_READWRITE));
        assert!(!executable(PAGE_NOACCESS));
    }

    #[test]
    fn working_set_raises_only_soft_bounds_when_necessary() {
        let baseline = WorkingSet {
            min: 1 << 20,
            max: 2 << 20,
            flags: 0,
        };
        let request = baseline.for_lock(LOCK_BUDGET).unwrap();
        assert_eq!(request.min, LOCK_BUDGET + LOCK_HEADROOM);
        assert_eq!(request.max, request.min);
        assert_eq!(request.flags, baseline.flags);

        let hard_max = WorkingSet {
            flags: QUOTA_LIMITS_HARDWS_MAX_ENABLE,
            ..baseline
        };
        assert!(hard_max.for_lock(LOCK_BUDGET).is_err());
        let hard_min = WorkingSet {
            flags: QUOTA_LIMITS_HARDWS_MIN_ENABLE,
            ..baseline
        };
        assert!(hard_min.for_lock(LOCK_BUDGET).is_err());

        let sufficient = WorkingSet {
            flags: QUOTA_LIMITS_HARDWS_MIN_ENABLE | QUOTA_LIMITS_HARDWS_MAX_ENABLE,
            ..request
        };
        assert_eq!(sufficient.for_lock(LOCK_BUDGET).unwrap(), sufficient);
    }
}
