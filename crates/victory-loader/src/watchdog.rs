//! The title's own hang watchdog, turned off at load (`VICTORY_TITLE_WATCHDOG=1`
//! keeps it), plus Code Integrity / Smart App Control (`0xC0E90002`) load
//! diagnostics for prepared images (`cache\images\victory-image-*.dll`).
//!
//! The title starts a hang watchdog thread (`+0x2215a60`) that aborts the
//! process by writing to address `0` (`+0x2215c35` / `+0x23cf683`) if the main
//! loop stalls past 30 s during cold shader compilation. Turning its initial
//! `jne` exit check into an unconditional `jmp` lets the thread exit cleanly.

use std::path::Path;

use crate::frame_rate::Patched;
use crate::resolution::Site;

/// NTSTATUS `STATUS_SYSTEM_INTEGRITY_POLICY_VIOLATION` (`0xC0E90002`), raised
/// when Windows Smart App Control / WDAC / Device Guard blocks loading an
/// unsigned prepared DLL such as `cache\images\victory-image-*.dll`.
pub const STATUS_SYSTEM_INTEGRITY_POLICY_VIOLATION: u32 = 0xC0E9_0002;
/// Win32 error returned by `RtlNtStatusToDosError(0xC0E90002)` / `LoadLibraryExW`.
pub const ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION: u32 = 4551;
/// HRESULT form (`HRESULT_FROM_WIN32(4551)`).
pub const HRESULT_SYSTEM_INTEGRITY_POLICY_VIOLATION: u32 = 0x8007_11C7;
/// Win32 `ERROR_INVALID_IMAGE_HASH`.
const ERROR_INVALID_IMAGE_HASH: u32 = 577;
/// Win32 `ERROR_ACCESS_DISABLED_BY_POLICY`.
const ERROR_ACCESS_DISABLED_BY_POLICY: u32 = 1260;

/// +0x2215ab8: `mov al, [+0x71b6340] ; test al, 1 ; jne +0x2215dce`.
pub const STOP_CHECK: Site = Site {
    at: 0x2215_ab8,
    what: "the title's hang watchdog",
    bytes: &[
        0x8a, 0x05, 0x82, 0x08, 0xfa, 0x04, 0xa8, 0x01, 0x0f, 0x85, 0x08, 0x03, 0x00, 0x00,
    ],
};

/// Same bytes with the `jne` (6 bytes) turned into a `jmp` (5 bytes) + `nop` to the same exit.
pub fn stop_now_code() -> Vec<u8> {
    let mut code = STOP_CHECK.bytes[..8].to_vec();
    let rel = i32::from_le_bytes(STOP_CHECK.bytes[10..14].try_into().unwrap()) + 1;
    code.push(0xe9);
    code.extend(rel.to_le_bytes());
    code.push(0x90);
    code
}

/// Returns true (disable watchdog) unless `VICTORY_TITLE_WATCHDOG=1`.
pub fn asked_off() -> bool {
    !std::env::var("VICTORY_TITLE_WATCHDOG").is_ok_and(|v| v.trim() == "1")
}

/// Whether `raw_code` (Win32 error, HRESULT, or NTSTATUS) indicates a Windows
/// Code Integrity / Smart App Control / WDAC block (`0xC0E90002` / Win32 `4551`).
pub fn is_code_integrity_block(raw_code: u32) -> bool {
    matches!(
        raw_code,
        STATUS_SYSTEM_INTEGRITY_POLICY_VIOLATION
            | ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION
            | HRESULT_SYSTEM_INTEGRITY_POLICY_VIOLATION
            | ERROR_INVALID_IMAGE_HASH
            | ERROR_ACCESS_DISABLED_BY_POLICY
    )
}

/// Reads `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState`
/// (`0` = Off, `1` = Enforced, `2` = Evaluation) without extra crate dependencies.
#[cfg(windows)]
pub fn smart_app_control_state() -> Option<u32> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut c_void,
            pcb_data: *mut u32,
        ) -> i32;
    }

    let sub_key: Vec<u16> = std::ffi::OsStr::new(r"SYSTEM\CurrentControlSet\Control\CI\Policy")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let value: Vec<u16> = std::ffi::OsStr::new("VerifiedAndReputablePolicyState")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    // SAFETY: valid NUL-terminated UTF-16 registry key/value names and DWORD buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(not(windows))]
pub fn smart_app_control_state() -> Option<u32> {
    None
}

fn sac_label(state: Option<u32>) -> &'static str {
    match state {
        Some(0) => "Off (0)",
        Some(1) => "Enforced (1)",
        Some(2) => "Evaluation (2)",
        Some(_) => "Custom/Unknown",
        None => "Unavailable",
    }
}

/// Formats an actionable B12 diagnostic when Windows Code Integrity / Smart App
/// Control (`0xC0E90002` / Win32 `4551`) blocks loading a prepared image such
/// as `cache\images\victory-image-*.dll`.
pub fn diagnose_image_load_error(path: &Path, raw_code: u32) -> Option<String> {
    diagnose_image_load_error_with_sac(path, raw_code, smart_app_control_state())
}

fn diagnose_image_load_error_with_sac(
    path: &Path,
    raw_code: u32,
    sac_state: Option<u32>,
) -> Option<String> {
    if !is_code_integrity_block(raw_code) {
        return None;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("victory-image-*.dll");
    let is_prepared = file_name.starts_with("victory-image-") && file_name.ends_with(".dll");
    let target_note = if is_prepared {
        format!(
            "Prepared image `{}` (locally patched unsigned PE copy in cache\\images\\) was blocked by Windows Code Integrity / Smart App Control.",
            path.display()
        )
    } else {
        format!(
            "Image `{}` was blocked by Windows Code Integrity / Smart App Control.",
            path.display()
        )
    };
    Some(format!(
        "[B12 / 0xC0E90002] {target_note} \
         Error code: {raw_code} ({raw_code:#010x}; NTSTATUS 0xC0E90002 / Win32 4551 ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION). \
         Smart App Control state: {}. \
         Fix: turn off Windows Smart App Control (Windows Security -> App & browser control -> Smart App Control -> Off; folder exclusions cannot bypass SAC), \
         or allow unsigned locally generated DLLs in cache\\images\\ under your WDAC / Device Guard / antivirus policy, then relaunch.",
        sac_label(sac_state)
    ))
}

/// Turns the title's watchdog off unless explicitly kept.
///
/// # Safety
/// The image stays mapped and no title thread is running its code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) {
    if !asked_off() {
        println!("watchdog       left on (VICTORY_TITLE_WATCHDOG=1)");
        return;
    }
    // SAFETY: caller's contract.
    let done = unsafe { crate::resolution::write(base, size, &STOP_CHECK, &stop_now_code()) };
    match done {
        Patched::Done => {
            tracing::info!(
                "watchdog: title hang watchdog disabled (VICTORY_TITLE_WATCHDOG=1 keeps it)"
            );
        }
        Patched::Differs => {
            tracing::warn!("watchdog: not patched (bytes differ, another build?)");
        }
        Patched::Failed(why) => {
            tracing::warn!(why, "watchdog: not patched");
        }
    }
    println!("watchdog       title+{:#x}: {done:?}", STOP_CHECK.at);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jump_goes_where_the_branch_went() {
        let target = |end: usize, rel: &[u8]| {
            (end as i64 + i64::from(i32::from_le_bytes(rel.try_into().unwrap()))) as usize
        };
        let code = stop_now_code();
        assert_eq!(code.len(), STOP_CHECK.bytes.len());
        assert_eq!(code[..8], STOP_CHECK.bytes[..8]);
        assert_eq!(code[8], 0xe9);
        assert_eq!(code[13], 0x90);
        assert_eq!(
            target(STOP_CHECK.at + 14, &STOP_CHECK.bytes[10..14]),
            0x2215_dce
        );
        assert_eq!(target(STOP_CHECK.at + 13, &code[9..13]), 0x2215_dce);
    }

    #[test]
    fn diagnoses_c0e90002_and_win32_4551_on_victory_image_dll() {
        let img = Path::new(r"E:\cache\images\victory-image-0123456789abcdef.dll");
        for code in [
            STATUS_SYSTEM_INTEGRITY_POLICY_VIOLATION,
            ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION,
            HRESULT_SYSTEM_INTEGRITY_POLICY_VIOLATION,
            ERROR_INVALID_IMAGE_HASH,
            ERROR_ACCESS_DISABLED_BY_POLICY,
        ] {
            let msg = diagnose_image_load_error_with_sac(img, code, Some(1))
                .expect("code integrity error must produce B12 diagnostic");
            assert!(msg.contains("0xC0E90002"), "{msg}");
            assert!(msg.contains("victory-image-0123456789abcdef.dll"), "{msg}");
            assert!(msg.contains("Enforced (1)"), "{msg}");
            assert!(msg.contains("Smart App Control"), "{msg}");
        }
        // Unrelated loader errors (e.g. ERROR_MOD_NOT_FOUND = 126) do not trigger B12.
        assert!(diagnose_image_load_error_with_sac(img, 126, Some(0)).is_none());
    }
}
