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

pub(crate) fn place(start: u64, len: u64) -> Option<(Placed, Arc<Import>)> {
    ASKS.fetch_add(1, Relaxed);
    start.checked_add(len)?;
    let host = crate::host::host()?;
    let mut v = views_mut();
    let Cover::Run(section, offset) = cover_in(&v.views, start as usize, len as usize) else {
        return None;
    };
    let (base, bytes) = aligned_span(offset, len)?;
    let &(_, pool_bytes, committed) = v.sections.iter().find(|s| s.0 == section)?;
    if !committed || base.checked_add(bytes)? > pool_bytes {
        return None;
    }

    v.read_ranges.retain(|(_, w)| w.strong_count() != 0);
    let existing = v
        .read_ranges
        .iter()
        .filter(|(s, _)| *s == section)
        .filter_map(|(_, w)| w.upgrade())
        .find(|i| covered_offset(i.offset, i.bytes, base, bytes).is_some());
    let import = if let Some(i) = existing {
        REUSED.fetch_add(1, Relaxed);
        i
    } else {
        let [_, _, budget, usage] = host.video_memory()?;
        let cap = crate::residency::vram_policy().window_budget_mb << 20;
        // V2 hard admission applies only to a new backing. The per-window
        // cap comes from the active Victory host profile.
        if usage.checked_add(bytes)? > budget
            || LIVE.load(Relaxed).checked_add(bytes)? > cap
            || crate::host::available_physical_ram()? < 512 << 20
            || crate::host::available_commit_bytes()? < 512 << 20
        {
            BUDGET_DENIED.fetch_add(1, Relaxed);
            return None;
        }
        let Some(i) = create(&host.device, section, base, bytes) else {
            REFUSED.fetch_add(1, Relaxed);
            return None;
        };
        v.read_ranges.push((section, Arc::downgrade(&i)));
        OPENED.fetch_add(1, Relaxed);
        i
    };
    let bias = covered_offset(import.offset, import.bytes, offset, len)?;
    // SAFETY: the entire requested range fits in the live imported buffer.
    let gpu = unsafe { import.buffer.GetGPUVirtualAddress() }.checked_add(bias)?;
    super::counted(false, len);
    Some((
        Placed {
            buffer: import.buffer.clone(),
            heap: import.backing.heap.clone(),
            gpu,
            bias,
        },
        import,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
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
