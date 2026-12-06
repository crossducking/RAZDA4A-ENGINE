//! Optional residency for executable pages in the host process's main PE.

use std::io;
use std::ops::Range;
use std::sync::OnceLock;
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    GetProcessWorkingSetSizeEx, MEM_COMMIT, MEM_IMAGE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE,
    PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READONLY,
    PAGE_READWRITE, PAGE_WRITECOPY, QUOTA_LIMITS_HARDWS_MAX_ENABLE, QUOTA_LIMITS_HARDWS_MIN_ENABLE,
    SetProcessWorkingSetSizeEx, VirtualLock, VirtualQuery, VirtualUnlock,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetModuleInformation, K32GetProcessMemoryInfo, K32QueryWorkingSetEx, MODULEINFO,
    PROCESS_MEMORY_COUNTERS, PSAPI_WORKING_SET_EX_INFORMATION,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const LOCK_BUDGET: usize = 32 << 20;
const LOCK_HEADROOM: usize = 4 << 20;
const HARD_FLAGS: u32 = QUOTA_LIMITS_HARDWS_MAX_ENABLE | QUOTA_LIMITS_HARDWS_MIN_ENABLE;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Limits {
    min: usize,
    max: usize,
    flags: u32,
}

impl Limits {
    fn get() -> Result<Self> {
        let mut size = Self::default();
        // SAFETY: the current process and valid output pointers.
        if unsafe {
            GetProcessWorkingSetSizeEx(
                GetCurrentProcess(),
                &mut size.min,
                &mut size.max,
                &mut size.flags,
            )
        } == 0
        {
            return Err(io::Error::last_os_error()).context("GetProcessWorkingSetSizeEx");
        }
        Ok(size)
    }

    fn set(self) -> Result<()> {
        // SAFETY: changes only the current process's working-set policy.
        if unsafe {
            SetProcessWorkingSetSizeEx(GetCurrentProcess(), self.min, self.max, self.flags)
        } == 0
        {
            return Err(io::Error::last_os_error()).context("SetProcessWorkingSetSizeEx");
        }
        Ok(())
    }

    fn for_lock(self, needed: usize, working: usize) -> Result<Self> {
        ensure!(
            self.flags & QUOTA_LIMITS_HARDWS_MAX_ENABLE == 0 || self.max >= needed,
            "existing hard working-set maximum is below the lock request"
        );
        if self.min >= needed {
            return Ok(self);
        }
        ensure!(
            self.flags & QUOTA_LIMITS_HARDWS_MIN_ENABLE == 0,
            "existing hard working-set minimum is below the lock request"
        );
        let max = if self.flags & QUOTA_LIMITS_HARDWS_MAX_ENABLE == 0 {
            self.max.max(needed).max(working)
        } else {
            self.max
        };
        Ok(Self {
            min: needed,
            max,
            flags: self.flags,
        })
    }
}

/// Rolls back only the pages that were actually locked. A committed guard
/// leaves the locks and its process-local policy in force until process exit.
#[derive(Default)]
struct Rollback {
    pages: Vec<usize>,
    page: usize,
    original: Option<Limits>,
    committed: bool,
}

impl Drop for Rollback {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for &at in self.pages.iter().rev() {
            // SAFETY: this guard successfully locked this page of the live EXE.
            if unsafe { VirtualUnlock(at as _, self.page) } == 0 {
                tracing::warn!(error = %io::Error::last_os_error(), "host executable page unlock failed");
            }
        }
        if let Some(original) = self.original
            && let Err(error) = original.set()
        {
            tracing::warn!(%error, "host working-set limits restore failed");
        }
    }
}

#[derive(Default)]
struct Report {
    bytes: usize,
    executable_rvas: Vec<(usize, usize)>,
    attempted_locked_bytes: usize,
    locked_bytes: usize,
    before: Option<Limits>,
    working: Option<usize>,
    after: Option<Limits>,
    verified: Option<(usize, usize)>,
}

/// Called before the game image and GPU resources are loaded. Unset is off
/// without even probing. Explicit 0 emits the same read-only evidence as 1.
pub fn pin_host_code_if_requested() {
    let enabled = match std::env::var("VICTORY_HOST_CODE_LOCK").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => return,
    };
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        let start = Instant::now();
        let mut report = Report::default();
        let outcome = inspect_and_lock(enabled, &mut report);
        // Any partial lock has been rolled back when an error reaches here.
        if outcome.is_err() && report.before.is_some() {
            report.after = Limits::get().ok();
        }
        let status = if outcome.is_err() { "failed" } else if enabled { "locked" } else { "off" };
        let win32_error = outcome.as_ref().err().and_then(|e| {
            e.chain().find_map(|e| e.downcast_ref::<io::Error>().and_then(io::Error::raw_os_error))
        });
        let (valid, locked) = report.verified.map_or((None, None), |(valid, locked)| (Some(valid), Some(locked)));
        tracing::info!(
            enabled, status, candidate_bytes = report.bytes, locked_bytes = report.locked_bytes,
            executable_rvas = ?report.executable_rvas, attempted_locked_bytes = report.attempted_locked_bytes,
            ws_bytes_before = report.working,
            ws_min_before = report.before.map(|x| x.min), ws_max_before = report.before.map(|x| x.max),
            ws_flags_before = report.before.map(|x| x.flags),
            ws_min_after = report.after.map(|x| x.min), ws_max_after = report.after.map(|x| x.max),
            ws_flags_after = report.after.map(|x| x.flags),
            verified_valid_pages = valid, verified_locked_pages = locked,
            elapsed_ms = start.elapsed().as_millis() as u64, win32_error,
            error = %outcome.as_ref().err().map_or_else(String::new, |e| format!("{e:#}")),
            "host executable page residency"
        );
    });
}

fn inspect_and_lock(enabled: bool, report: &mut Report) -> Result<()> {
    // SAFETY: null selects the executable that created the current process.
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    ensure!(!module.is_null(), io::Error::last_os_error());
    let mut image = MODULEINFO::default();
    let mut info = SYSTEM_INFO::default();
    // SAFETY: valid output structures and the current process's live EXE.
    if unsafe {
        K32GetModuleInformation(
            GetCurrentProcess(),
            module,
            &mut image,
            size_of::<MODULEINFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("K32GetModuleInformation");
    }
    unsafe { GetSystemInfo(&mut info) };
    let page = info.dwPageSize as usize;
    let base = image.lpBaseOfDll as usize;
    ensure!(
        base == module as usize && page.is_power_of_two() && base.is_multiple_of(page),
        "invalid host image base"
    );
    let end = base
        .checked_add(image.SizeOfImage as usize)
        .context("invalid host image size")?;

    let header = query(base)?;
    ensure!(
        belongs_to_image(&header, base)
            && header.BaseAddress as usize == base
            && header.Protect & PAGE_GUARD == 0
            && matches!(
                header.Protect & 0xff,
                PAGE_READONLY
                    | PAGE_READWRITE
                    | PAGE_WRITECOPY
                    | PAGE_EXECUTE_READ
                    | PAGE_EXECUTE_READWRITE
                    | PAGE_EXECUTE_WRITECOPY
            ),
        "host PE headers are not readable",
    );
    let header_len = header.RegionSize.min(end - base).min(64 << 10);
    // SAFETY: VirtualQuery proved that this bounded range is readable in
    // the main executable, which Windows keeps mapped for the process.
    let headers = unsafe { std::slice::from_raw_parts(base as *const u8, header_len) };
    let ranges = code_ranges(headers, base, end, page)?;
    report.bytes = ranges.iter().map(|r| r.len()).sum();
    report.executable_rvas = ranges
        .iter()
        .map(|r| (r.start - base, r.end - base))
        .collect();
    ensure!(
        report.bytes > 0 && report.bytes <= LOCK_BUDGET,
        "host executable page count is outside the lock budget"
    );

    let before = Limits::get()?;
    report.before = Some(before);
    let mut memory = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: valid output and the current process.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut memory, memory.cb) } == 0 {
        return Err(io::Error::last_os_error()).context("K32GetProcessMemoryInfo");
    }
    report.working = Some(memory.WorkingSetSize);
    report.after = Some(before);
    if !enabled {
        report.verified = verify_pages(&ranges, page);
        return Ok(());
    }

    let needed = report.bytes + LOCK_HEADROOM;
    let requested = before.for_lock(needed, memory.WorkingSetSize)?;
    let mut rollback = Rollback {
        page,
        pages: Vec::with_capacity(report.bytes / page),
        ..Default::default()
    };
    if requested != before {
        requested.set()?;
        rollback.original = Some(before);
        let after = Limits::get()?;
        report.after = Some(after);
        ensure!(
            after.min >= requested.min
                && after.max >= requested.max
                && after.flags & HARD_FLAGS == before.flags & HARD_FLAGS,
            "Windows did not apply the requested working-set limits"
        );
    }

    for at in ranges.iter().flat_map(|r| r.clone().step_by(page)) {
        // SAFETY: the enumerated page is committed executable host image code.
        if unsafe { VirtualLock(at as _, page) } == 0 {
            return Err(io::Error::last_os_error()).context("VirtualLock host executable page");
        }
        rollback.pages.push(at);
        report.attempted_locked_bytes += page;
    }
    report.verified = verify_pages(&ranges, page);
    if let Some((valid, locked)) = report.verified {
        ensure!(
            valid == rollback.pages.len() && locked == valid,
            "not all executable pages appear locked"
        );
    }
    report.locked_bytes = report.attempted_locked_bytes;
    rollback.committed = true;
    Ok(())
}

fn query(at: usize) -> Result<MEMORY_BASIC_INFORMATION> {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: the input address is queried without dereferencing it.
    if unsafe { VirtualQuery(at as _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
        return Err(io::Error::last_os_error()).context("VirtualQuery host executable");
    }
    Ok(info)
}

fn belongs_to_image(info: &MEMORY_BASIC_INFORMATION, base: usize) -> bool {
    info.AllocationBase as usize == base && info.Type == MEM_IMAGE && info.State == MEM_COMMIT
}

fn code_ranges(headers: &[u8], base: usize, end: usize, page: usize) -> Result<Vec<Range<usize>>> {
    let sections = executable_sections(headers, end - base, page)
        .context("parsing host executable PE sections")?;
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for section in sections {
        let mut at = base + section.start;
        let section_end = base + section.end;
        while at < section_end {
            let region = query(at)?;
            let start = region.BaseAddress as usize;
            let next = start
                .checked_add(region.RegionSize)
                .context("invalid host virtual region")?
                .min(section_end);
            ensure!(
                start <= at && next > at && next.is_multiple_of(page),
                "invalid host executable mapping"
            );
            if belongs_to_image(&region, base)
                && region.Protect & PAGE_GUARD == 0
                && matches!(
                    region.Protect & 0xff,
                    PAGE_EXECUTE
                        | PAGE_EXECUTE_READ
                        | PAGE_EXECUTE_READWRITE
                        | PAGE_EXECUTE_WRITECOPY
                )
            {
                ranges.push(at..next);
            }
            at = next;
        }
    }
    Ok(ranges)
}

/// Parses only bounded, loaded headers. RVAs and virtual sizes describe
/// mapped sections. Raw file offsets and certificates are irrelevant here.
fn executable_sections(headers: &[u8], size: usize, page: usize) -> Option<Vec<Range<usize>>> {
    let word =
        |at: usize| Some(u16::from_le_bytes(headers.get(at..at + 2)?.try_into().ok()?) as usize);
    let dword =
        |at: usize| Some(u32::from_le_bytes(headers.get(at..at + 4)?.try_into().ok()?) as usize);
    let pe = dword(0x3c)?;
    if headers.get(..2)? != b"MZ"
        || headers.get(pe..pe + 4)? != b"PE\0\0"
        || word(pe + 4)? != 0x8664
    {
        return None;
    }
    let count = word(pe + 6)?;
    let optional = pe + 24;
    let opt_size = word(pe + 20)?;
    if opt_size < 112
        || word(optional)? != 0x20b
        || dword(optional + 56)? != size
        || !dword(optional + 32)?.is_multiple_of(page)
    {
        return None;
    }
    let table = optional + opt_size;
    let _ = headers.get(table..table + count * 40)?;
    let mut sections: Vec<Range<usize>> = Vec::new();
    for i in 0..count {
        let at = table + i * 40;
        if dword(at + 36)? & 0x2000_0000 == 0 {
            continue;
        }
        let start = dword(at + 12)?;
        let len = dword(at + 8)?;
        let end = start.checked_add(len)?.checked_next_multiple_of(page)?;
        if len == 0 || start == 0 || !start.is_multiple_of(page) || end > size {
            return None;
        }
        sections.push(start..end);
    }
    sections.sort_unstable_by_key(|r| r.start);
    (!sections.windows(2).any(|w| w[0].end > w[1].start)).then_some(sections)
}

fn verify_pages(ranges: &[Range<usize>], page: usize) -> Option<(usize, usize)> {
    let mut asks = [PSAPI_WORKING_SET_EX_INFORMATION::default(); 256];
    let mut addresses = ranges.iter().flat_map(|r| r.clone().step_by(page));
    let (mut valid, mut locked) = (0, 0);
    loop {
        let mut n = 0;
        for (entry, at) in asks.iter_mut().zip(addresses.by_ref()) {
            entry.VirtualAddress = at as _;
            n += 1;
        }
        if n == 0 {
            return Some((valid, locked));
        }
        // SAFETY: only the filled entries of a correctly sized buffer.
        if unsafe {
            K32QueryWorkingSetEx(
                GetCurrentProcess(),
                asks.as_mut_ptr().cast(),
                (n * size_of_val(&asks[0])) as u32,
            )
        } == 0
        {
            tracing::warn!(error = %io::Error::last_os_error(), "host executable residency query failed");
            return None;
        }
        for entry in &asks[..n] {
            // SAFETY: flags are the bit-field storage written by the query.
            let flags = unsafe { entry.VirtualAttributes.Flags };
            if flags & 1 != 0 {
                valid += 1;
                // PSAPI_WORKING_SET_EX_BLOCK.Locked is bit 22 of a valid page.
                locked += usize::from(flags & (1 << 22) != 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_pe_parser_limits_rvas_to_executable_sections() {
        let mut pe = [0u8; 512];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        pe[0x40..0x44].copy_from_slice(b"PE\0\0");
        pe[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes());
        pe[0x46..0x48].copy_from_slice(&2u16.to_le_bytes());
        pe[0x54..0x56].copy_from_slice(&112u16.to_le_bytes());
        let optional = 0x58;
        pe[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        pe[optional + 32..optional + 36].copy_from_slice(&4096u32.to_le_bytes());
        pe[optional + 56..optional + 60].copy_from_slice(&0x5000u32.to_le_bytes());
        let section = optional + 112;
        pe[section + 8..section + 12].copy_from_slice(&0x1100u32.to_le_bytes());
        pe[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        pe[section + 36..section + 40].copy_from_slice(&0x60000020u32.to_le_bytes());
        let data = section + 40;
        pe[data + 8..data + 12].copy_from_slice(&4096u32.to_le_bytes());
        pe[data + 12..data + 16].copy_from_slice(&0x3000u32.to_le_bytes());
        pe[data + 36..data + 40].copy_from_slice(&0xc0000040u32.to_le_bytes());
        assert_eq!(
            executable_sections(&pe, 0x5000, 4096),
            Some(vec![0x1000..0x3000])
        );
        pe[section + 8..section + 12].copy_from_slice(&0x5000u32.to_le_bytes());
        assert!(executable_sections(&pe, 0x5000, 4096).is_none());
    }

    #[test]
    fn soft_maximum_covers_the_current_working_set() {
        let before = Limits {
            min: 1 << 20,
            max: 2 << 20,
            flags: 0,
        };
        let after = before.for_lock(12 << 20, 20 << 20).unwrap();
        assert_eq!(
            after,
            Limits {
                min: 12 << 20,
                max: 20 << 20,
                flags: 0
            }
        );
        let hard = Limits {
            flags: QUOTA_LIMITS_HARDWS_MAX_ENABLE,
            ..before
        };
        assert!(hard.for_lock(12 << 20, 20 << 20).is_err());
    }
}
