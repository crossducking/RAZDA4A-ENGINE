//! V2 XMem section-range import for placed title buffers without GPU write flags.
//! Ported from live_section::resolve, Resources::covering_import and
//! aligned_import_span in the op-health runner. The Victory mapping table is
//! the authority here. It is locked until the independent section view is open.
use super::{Cover, From, K64, Placed, cover_in, views_mut};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Win32::Graphics::Direct3D::ID3DDestructionNotifier;
use windows::Win32::Graphics::Direct3D12::{ID3D12Heap, ID3D12Resource};
use windows::core::Interface;
use windows_sys::Win32::System::Memory as mem;

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_XMEM_READ_RANGE").is_some_and(|v| v == "1"))
}

static ASKS: AtomicU64 = AtomicU64::new(0);
static OPENED: AtomicU64 = AtomicU64::new(0);
static REUSED: AtomicU64 = AtomicU64::new(0);
static BUDGET_DENIED: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Reason {
    InvalidRange, MissingHost, NoView, Holes, Scattered, MissingSection,
    UncommittedSection, OutsideSection, MemoryTelemetry, Budget, NativeRefused,
    InvalidPlacement, Opened, Reused,
}

impl Reason {
    const ALL: [Self; 14] = [
        Self::InvalidRange, Self::MissingHost, Self::NoView, Self::Holes, Self::Scattered,
        Self::MissingSection, Self::UncommittedSection, Self::OutsideSection,
        Self::MemoryTelemetry, Self::Budget, Self::NativeRefused, Self::InvalidPlacement,
        Self::Opened, Self::Reused,
    ];
}

#[cfg(feature = "diagnostics")]
mod details {
    use super::*;
    use std::sync::OnceLock;

    static COUNTS: [AtomicU64; Reason::ALL.len()] = [const { AtomicU64::new(0) }; Reason::ALL.len()];
    static BYTES: [AtomicU64; Reason::ALL.len()] = [const { AtomicU64::new(0) }; Reason::ALL.len()];
    static MAX: [AtomicU64; Reason::ALL.len()] = [const { AtomicU64::new(0) }; Reason::ALL.len()];
    static REFRESH_CALLS: AtomicU64 = AtomicU64::new(0);
    static REFRESH_BYTES: AtomicU64 = AtomicU64::new(0);

    fn enabled() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VICTORY_XMEM_RANGE_DIAG").is_some_and(|v| v == "1"))
    }

    pub(super) fn note(reason: Reason, start: u64, len: u64) {
        if !enabled() {
            return;
        }
        let i = reason as usize;
        let old = COUNTS[i].fetch_add(1, Relaxed);
        BYTES[i].fetch_add(len, Relaxed);
        MAX[i].fetch_max(len, Relaxed);
        if old >= 3 {
            return;
        }
        // Query ownership only for a few samples, after releasing the
        // original placement lock. This is a nearby observation, not a pin.
        // SAFETY: the OS writes only the local metadata structure.
        let mut info: mem::MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let found = unsafe { mem::VirtualQuery(start as *const c_void, &mut info, size_of_val(&info)) };
        tracing::info!(
            ?reason, start = format_args!("{start:#x}"), len, queried = found != 0,
            allocation = format_args!("{:#x}", info.AllocationBase as usize),
            region_bytes = info.RegionSize, kind = format_args!("{:#x}", info.Type),
            state = format_args!("{:#x}", info.State), protection = format_args!("{:#x}", info.Protect),
            "XMem range candidate ownership"
        );
    }

    pub(super) fn log() {
        if !enabled() {
            return;
        }
        for reason in Reason::ALL {
            let i = reason as usize;
            let asks = COUNTS[i].load(Relaxed);
            if asks > 0 {
                tracing::info!(?reason, asks, requested_bytes = BYTES[i].load(Relaxed),
                    largest_bytes = MAX[i].load(Relaxed), "XMem range outcome");
            }
        }
        tracing::info!(refresh_calls = REFRESH_CALLS.load(Relaxed),
            declared_bytes = REFRESH_BYTES.load(Relaxed),
            "XMem range imported refresh declarations");
    }

    pub(super) fn refresh(len: u64) {
        if enabled() {
            REFRESH_CALLS.fetch_add(1, Relaxed);
            REFRESH_BYTES.fetch_add(len, Relaxed);
        }
    }
}

#[cfg(feature = "diagnostics")]
pub(crate) fn note_import_refresh(len: u64) {
    details::refresh(len);
}

pub(crate) fn log() {
    if on() {
        tracing::info!(
            asks = ASKS.load(Relaxed),
            opened = OPENED.load(Relaxed),
            reused = REUSED.load(Relaxed),
            budget_denied = BUDGET_DENIED.load(Relaxed),
            refused = REFUSED.load(Relaxed),
            live_bytes = LIVE.load(Relaxed),
            "XMem read buffer range imports"
        );
        #[cfg(feature = "diagnostics")]
        details::log();
    }
}

struct View(usize);
impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: this is our own independent MapViewOfFile alias.
        unsafe { mem::UnmapViewOfFile(mem::MEMORY_MAPPED_VIEW_ADDRESS { Value: self.0 as _ }) };
    }
}

struct Charge(u64);
impl Drop for Charge {
    fn drop(&mut self) {
        LIVE.fetch_sub(self.0, Relaxed);
    }
}

// Fields drop in order. The heap must release its mapping before the view is
// unmapped, and the residency charge lasts as long as both.
struct Backing {
    heap: ID3D12Heap,
    _view: View,
    _charge: Charge,
}

pub(crate) struct Import {
    buffer: ID3D12Resource,
    backing: Arc<Backing>,
    offset: u64,
    bytes: u64,
}

fn aligned_span(offset: u64, bytes: u64) -> Option<(u64, u64)> {
    if bytes == 0 {
        return None;
    }
    let aligned = offset & !(K64 as u64 - 1);
    let end = offset
        .checked_add(bytes)?
        .checked_next_multiple_of(K64 as u64)?;
    Some((aligned, end - aligned))
}

fn covered_offset(base: u64, size: u64, at: u64, len: u64) -> Option<u64> {
    let bias = at.checked_sub(base)?;
    (bias.checked_add(len)? <= size).then_some(bias)
}

unsafe extern "system" fn release_backing(raw: *mut c_void) {
    // SAFETY: one reference transferred on successful callback registration.
    drop(unsafe { Arc::from_raw(raw.cast::<Backing>()) });
}

fn create(
    device: &windows::Win32::Graphics::Direct3D12::ID3D12Device,
    section: usize,
    offset: u64,
    bytes: u64,
) -> Option<Arc<Import>> {
    // SAFETY: the HLE view registry still owns this section handle. Only the
    // aligned, validated subrange is mapped, as in the V2 section importer.
    let ptr = unsafe {
        mem::MapViewOfFile(
            section as _,
            mem::FILE_MAP_WRITE,
            (offset >> 32) as u32,
            offset as u32,
            bytes as usize,
        )
    }
    .Value;
    if ptr.is_null() {
        return None;
    }
    let view = View(ptr as usize);
    let heap = super::open(device, From::Region(view.0)).ok()?;
    // SAFETY: GetDesc returns a value for the live heap.
    if unsafe { heap.GetDesc() }.SizeInBytes != bytes {
        return None;
    }
    let buffer = super::place(device, &heap, 0, bytes).ok()?;
    let notifier = buffer.cast::<ID3DDestructionNotifier>().ok()?;
    LIVE.fetch_add(bytes, Relaxed);
    let backing = Arc::new(Backing {
        heap,
        _view: view,
        _charge: Charge(bytes),
    });
    let raw = Arc::into_raw(backing.clone());
    // A native buffer clone can outlive its Shadow. Keep its heap and view
    // through the last native reference held by descriptors or in-flight lists.
    if unsafe { notifier.RegisterDestructionCallback(Some(release_backing), raw.cast()) }.is_err() {
        drop(unsafe { Arc::from_raw(raw) });
        return None;
    }
    Some(Arc::new(Import {
        buffer,
        backing,
        offset,
        bytes,
    }))
}

fn cover_run(cover: Cover) -> Result<(usize, u64), Reason> {
    match cover {
        Cover::Run(section, offset) => Ok((section, offset)),
        Cover::None => Err(Reason::NoView),
        Cover::Holes => Err(Reason::Holes),
        Cover::Scattered => Err(Reason::Scattered),
    }
}

pub(crate) fn place(start: u64, len: u64) -> Option<(Placed, Arc<Import>)> {
    ASKS.fetch_add(1, Relaxed);
    let result = place_inner(start, len);
    #[cfg(feature = "diagnostics")]
    details::note(match &result { Ok((_, _, reason)) | Err(reason) => *reason }, start, len);
    result.ok().map(|(placed, import, _)| (placed, import))
}

fn place_inner(start: u64, len: u64) -> Result<(Placed, Arc<Import>, Reason), Reason> {
    if len == 0 || start.checked_add(len).is_none() {
        return Err(Reason::InvalidRange);
    }
    let host = crate::host::host().ok_or(Reason::MissingHost)?;
    let mut v = views_mut();
    let (section, offset) = cover_run(cover_in(&v.views, start as usize, len as usize))?;
    let (base, bytes) = aligned_span(offset, len).ok_or(Reason::InvalidRange)?;
    let &(_, pool_bytes, committed) = v.sections.iter().find(|s| s.0 == section).ok_or(Reason::MissingSection)?;
    if !committed {
        return Err(Reason::UncommittedSection);
    }
    if base.checked_add(bytes).ok_or(Reason::InvalidRange)? > pool_bytes {
        return Err(Reason::OutsideSection);
    }

    v.read_ranges.retain(|(_, w)| w.strong_count() != 0);
    let existing = v
        .read_ranges
        .iter()
        .filter(|(s, _)| *s == section)
        .filter_map(|(_, w)| w.upgrade())
        .find(|i| covered_offset(i.offset, i.bytes, base, bytes).is_some());
    let (import, reason) = if let Some(i) = existing {
        REUSED.fetch_add(1, Relaxed);
        (i, Reason::Reused)
    } else {
        let [_, _, budget, usage] = host.video_memory().ok_or(Reason::MemoryTelemetry)?;
        let cap = crate::residency::vram_policy().window_budget_mb << 20;
        // Keep the original short-circuit order and admission limits.
        if usage.checked_add(bytes).ok_or(Reason::InvalidRange)? > budget
            || LIVE.load(Relaxed).checked_add(bytes).ok_or(Reason::InvalidRange)? > cap
            || crate::host::available_physical_ram().ok_or(Reason::MemoryTelemetry)? < 512 << 20
            || crate::host::available_commit_bytes().ok_or(Reason::MemoryTelemetry)? < 512 << 20
        {
            BUDGET_DENIED.fetch_add(1, Relaxed);
            return Err(Reason::Budget);
        }
        let Some(i) = create(&host.device, section, base, bytes) else {
            REFUSED.fetch_add(1, Relaxed);
            return Err(Reason::NativeRefused);
        };
        v.read_ranges.push((section, Arc::downgrade(&i)));
        OPENED.fetch_add(1, Relaxed);
        (i, Reason::Opened)
    };
    let bias = covered_offset(import.offset, import.bytes, offset, len).ok_or(Reason::InvalidPlacement)?;
    // SAFETY: the entire requested range fits in the live imported buffer.
    let gpu = unsafe { import.buffer.GetGPUVirtualAddress() }.checked_add(bias).ok_or(Reason::InvalidPlacement)?;
    super::counted(false, len);
    Ok((
        Placed {
            buffer: import.buffer.clone(),
            heap: import.backing.heap.clone(),
            gpu,
            bias,
        },
        import,
        reason,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_every_view_coverage_outcome() {
        assert_eq!(cover_run(Cover::None), Err(Reason::NoView));
        assert_eq!(cover_run(Cover::Holes), Err(Reason::Holes));
        assert_eq!(cover_run(Cover::Scattered), Err(Reason::Scattered));
        assert_eq!(cover_run(Cover::Run(7, 0x20000)), Ok((7, 0x20000)));
    }

    #[test]
    fn native_buffer_keeps_the_section_range_after_shadow_release() {
        let device = super::super::tests::warp().expect("WARP device");
        let page = K64 as u64;
        let section = unsafe {
            mem::CreateFileMappingW(
                windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE,
                std::ptr::null(),
                mem::PAGE_READWRITE | mem::SEC_COMMIT,
                0,
                (3 * page) as u32,
                std::ptr::null(),
            )
        };
        assert!(!section.is_null());
        let title =
            unsafe { mem::MapViewOfFile(section, mem::FILE_MAP_WRITE, 0, 0, 3 * K64) }.Value;
        assert!(!title.is_null());
        let import = create(&device, section as usize, page, page).expect("native range import");
        // Close the section handle and release the HLE view and the host wrapper.
        // The native resource alone must keep the original backing alive.
        let word = 0x1742_96aeu32.to_le_bytes();
        unsafe {
            std::ptr::copy_nonoverlapping(
                word.as_ptr(),
                title.cast::<u8>().add(K64 + 80),
                word.len(),
            );
        }
        let buffer = import.buffer.clone();
        let lease = Arc::downgrade(&import.backing);
        drop(import);
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(section);
            mem::UnmapViewOfFile(mem::MEMORY_MAPPED_VIEW_ADDRESS { Value: title });
        }
        let mut rig = super::super::Rig::new(&device).unwrap();
        assert_eq!(rig.fetch(&buffer, 80, 4).unwrap(), word);
        assert!(lease.upgrade().is_some());
        drop(buffer);
        drop(rig);
        assert!(lease.upgrade().is_none());
    }

    #[test]
    fn aligns_subpage_buffers_and_rejects_overflow() {
        assert_eq!(aligned_span(0x1d000, 0x21000), Some((0x10000, 0x30000)));
        assert_eq!(
            covered_offset(0x10000, 0x30000, 0x1d000, 0x21000),
            Some(0xd000)
        );
        assert_eq!(covered_offset(0x10000, 0x30000, 0x1d000, 0x23001), None);
        assert_eq!(aligned_span(0, 0), None);
        assert_eq!(aligned_span(u64::MAX - 2, 1), None);
    }
}
