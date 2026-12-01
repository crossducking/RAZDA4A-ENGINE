//! The console's audio DSP (`chad.dll`): streams that convolve blocks of
//! float samples with an impulse response (reverb), or run other block
//! transforms, on a coprocessor.
//!
//! A title connects once with a memory block for the DSP, activates
//! streams, and submits one command per block (gains, an input and an
//! output buffer). Activation hands back a status block whose second word is
//! the ticket of the last completed command and whose fourth is its result;
//! the title checks it one block later and treats a late command as an
//! overrun. Commands complete when submitted here.
//!
//! Convolution runs on the host with the console's partitioned
//! frequency-domain impulse responses ([`convolve`]): reverb, and speakers in
//! the world (TVs, room radios, phone calls), whose sound goes through the DSP
//! alone. Both mono and stereo streams (interleaved or deinterleaved, 512- or
//! 1024-frame blocks, and long IRs exceeding the connection block) are
//! supported. `VICTORY_DSP_CONVOLUTION=0` (or `VICTORY_DSP_CONVOLVE=0`) turns
//! it off; `VICTORY_DSP_GAIN` overrides the output scale (default `1.0`).
//! The FFT and IFFT transforms, and any stream whose filter cannot be read,
//! return silence.
#![allow(non_snake_case)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use super::xasync::E_INVALIDARG;
use super::xgameruntime::{HRESULT, S_OK};
use crate::{HleModule, hle_export};

mod convolve;

/// Whether host convolution is active (default on; `VICTORY_DSP_CONVOLUTION=0`
/// or `VICTORY_DSP_CONVOLVE=0` disables it).
static HOST_CONVOLUTION: LazyLock<bool> = LazyLock::new(|| {
    std::env::var_os("VICTORY_DSP_CONVOLUTION").is_none_or(|v| v != "0")
        && std::env::var_os("VICTORY_DSP_CONVOLVE").is_none_or(|v| v != "0")
});

/// Optional output scale override (`VICTORY_DSP_GAIN`, default `1.0`).
fn gain() -> f32 {
    static GAIN_SET: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *GAIN_SET.get_or_init(|| {
        std::env::var("VICTORY_DSP_GAIN")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f32| v.is_finite())
            .unwrap_or(1.0)
    })
}

/// Convolution streams built, and refused (silent), for the log.
static BUILT: AtomicU32 = AtomicU32::new(0);
static REFUSED: AtomicU32 = AtomicU32::new(0);

const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_OUTOFMEMORY: HRESULT = 0x8007_000E_u32 as i32;

const CONVOLUTION: u32 = 1;
/// Option bits that need a stereo stream, and one convolution refuses.
const DEINTERLEAVED: u32 = 2;
const STEREO_IR: u32 = 8;
const STEREO_OPTIONS: u32 = DEINTERLEAVED | STEREO_IR;
const NOT_FOR_CONVOLUTION: u32 = 4;
const SAMPLE_RATE: usize = 48_000;
const MAX_BLOCK_SAMPLES: usize = 0x800;

pub struct Dsp {
    max_streams: u32,
    ir_seconds: usize,
    active: Mutex<u32>,
}

/// What activation describes.
#[repr(C, packed)]
pub struct StreamDesc {
    kind: u32,
    options: u32,
    frames: u32,
    channels: u32,
    ir_floats: u32,
    ir: *const f32,
}

/// The status block a stream's owner polls.
#[repr(C)]
pub struct Status {
    submitted: u32,
    completed: u32,
    reserved: u32,
    result: HRESULT,
}

pub struct Stream {
    dsp: *mut Dsp,
    frames: u32,
    channels: u32,
    status: Box<Status>,
    /// `None` for the FFT/IFFT transforms and refused filters: silence.
    convolver: Option<convolve::Convolver>,
    deinterleaved: bool,
}

/// One block of work.
#[repr(C)]
pub struct Command {
    gains: [f32; 2],
    input: *const f32,
    output: *mut f32,
    reserved: u64,
}

pub extern "system" fn XDspConnectWithMaximumStreamLimit(
    base: *mut c_void,
    base_length: u32,
    ir_seconds: u32,
    max_streams: u32,
    max_channels: u32,
    out: *mut *mut Dsp,
) -> HRESULT {
    if base.is_null()
        || !(0x1_0000..=0x1F40_0000).contains(&base_length)
        || ir_seconds > 0x80
        || max_streams > 0x100
        || max_channels > 2
    {
        return E_INVALIDARG;
    }
    if out.is_null() {
        return E_POINTER;
    }
    tracing::info!(
        base_length,
        ir_seconds,
        max_streams,
        max_channels,
        host_convolution = *HOST_CONVOLUTION,
        "audio DSP connected"
    );
    let dsp = Box::new(Dsp {
        max_streams,
        ir_seconds: ir_seconds as usize,
        active: Mutex::new(0),
    });
    // SAFETY: checked non-null.
    unsafe { out.write(Box::into_raw(dsp)) };
    S_OK
}

pub extern "system" fn XDspDisconnect(dsp: *mut Dsp) -> HRESULT {
    if dsp.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspConnectWithMaximumStreamLimit`; disconnected
    // once, after its streams.
    drop(unsafe { Box::from_raw(dsp) });
    S_OK
}

fn valid(desc: &StreamDesc) -> bool {
    let (kind, options, frames, channels) = (desc.kind, desc.options, desc.frames, desc.channels);
    let shape = if kind == CONVOLUTION {
        (1..=2).contains(&channels)
            && matches!(frames, 0x200 | 0x400)
            && options & NOT_FOR_CONVOLUTION == 0
    } else {
        channels == 1 && matches!(frames, 0x200 | 0x400 | 0x800)
    };
    shape && (options & STEREO_OPTIONS == 0 || channels == 2)
}

/// Copies title memory, failing cleanly instead of faulting on an unreadable range.
#[cfg(windows)]
fn read_samples(source: *const f32, samples: &mut [f32]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    if source.is_null() {
        return false;
    }
    let bytes = size_of_val(samples);
    let mut read = 0;
    // SAFETY: Windows validates the source range in this process. The
    // destination is an owned slice of exactly `bytes` bytes.
    let result = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            source.cast(),
            samples.as_mut_ptr().cast(),
            bytes,
            &mut read,
        )
    };
    result != 0 && read == bytes
}

#[cfg(not(windows))]
fn read_samples(_source: *const f32, _samples: &mut [f32]) -> bool {
    false
}

fn make_convolver(dsp: &Dsp, desc: &StreamDesc) -> Option<convolve::Convolver> {
    let frames = desc.frames as usize;
    let channels = desc.channels as usize;
    let stereo_ir = desc.options & STEREO_IR != 0;
    let ir_floats = desc.ir_floats as usize;
    let partition = 2 * frames;
    // Bound by the connection's declared longest IR (rounded up to a
    // partition) plus the trailing metadata partition, NOT by `base_length`:
    // IRs live in title memory and reach ~213k floats (>384 KiB connection block).
    let maximum = 2 * (dsp.ir_seconds * SAMPLE_RATE).next_multiple_of(frames) + partition;
    let total = ir_floats.checked_mul(if stereo_ir { channels } else { 1 })?;
    if ir_floats < partition || ir_floats > maximum || desc.ir.is_null() {
        return None;
    }
    let mut ir = Vec::new();
    ir.try_reserve_exact(total).ok()?;
    ir.resize(total, 0.0f32);
    if !read_samples(desc.ir, &mut ir) {
        return None;
    }
    convolve::Convolver::new(&ir, ir_floats, frames, channels, stereo_ir)
}

pub extern "system" fn XDspActivate(
    dsp: *mut Dsp,
    desc: *const StreamDesc,
    status: *mut *const Status,
    stream: *mut *mut Stream,
) -> HRESULT {
    if status.is_null() || stream.is_null() {
        return E_POINTER;
    }
    if dsp.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its description.
    let desc = unsafe { &*desc };
    if !valid(desc) {
        return E_INVALIDARG;
    }
    let (kind, options, frames, channels, ir_floats) = (
        desc.kind,
        desc.options,
        desc.frames,
        desc.channels,
        desc.ir_floats,
    );
    // SAFETY: a connection from `XDspConnectWithMaximumStreamLimit`.
    let connection = unsafe { &*dsp };
    {
        let mut active = connection.active.lock().unwrap_or_else(|e| e.into_inner());
        if *active >= connection.max_streams {
            return E_OUTOFMEMORY;
        }
        *active += 1;
    }
    let convolver = if kind == CONVOLUTION && *HOST_CONVOLUTION {
        let made = make_convolver(connection, desc);
        if made.is_some() {
            if BUILT.fetch_add(1, Ordering::Relaxed) == 0 {
                tracing::info!(
                    ir_floats,
                    frames,
                    channels,
                    options,
                    "audio DSP: first convolution stream on the host"
                );
            }
        } else if REFUSED.fetch_add(1, Ordering::Relaxed) < 16 {
            tracing::warn!(
                ir_floats,
                frames,
                channels,
                options,
                "audio DSP: convolution filter not usable, stream is silent"
            );
        }
        made
    } else {
        None
    };
    tracing::debug!(
        kind,
        options,
        frames,
        channels,
        ir_floats,
        computed = convolver.is_some(),
        "audio DSP stream activated"
    );
    let new = Box::new(Stream {
        dsp,
        frames: desc.frames,
        channels: desc.channels,
        status: Box::new(Status {
            submitted: 0,
            completed: 0,
            reserved: 0,
            result: S_OK,
        }),
        convolver,
        deinterleaved: options & DEINTERLEAVED != 0,
    });
    // SAFETY: checked non-null.
    unsafe {
        status.write(&*new.status);
        stream.write(Box::into_raw(new));
    }
    S_OK
}

pub extern "system" fn XDspDeactivate(stream: *mut Stream) -> HRESULT {
    if stream.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: made by `XDspActivate`; deactivated once.
    let stream = unsafe { Box::from_raw(stream) };
    // SAFETY: the connection outlives its streams.
    let dsp = unsafe { &*stream.dsp };
    *dsp.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
    S_OK
}

/// Convolves one block into the command's output. Input is copied out through
/// `ReadProcessMemory` first, so in-place blocks (`input == output`) and
/// unreadable pointers are handled safely. Non-finite samples become `0.0` and
/// finite output is clamped to `[-1.0, 1.0]`.
fn write_convolution(stream: &mut Stream, command: &Command, samples: usize) -> bool {
    let Some(convolver) = &mut stream.convolver else {
        return false;
    };
    if samples > MAX_BLOCK_SAMPLES {
        return false;
    }
    let mut input = [0.0f32; MAX_BLOCK_SAMPLES];
    let mut output = [0.0f32; MAX_BLOCK_SAMPLES];
    let input = &mut input[..samples];
    let output = &mut output[..samples];
    let scale = gain();
    let gains = [command.gains[0] * scale, command.gains[1] * scale];
    if !read_samples(command.input, input)
        || !convolver.process(
            input,
            output,
            gains,
            stream.deinterleaved,
            stream.deinterleaved,
        )
    {
        return false;
    }
    for sample in output.iter_mut() {
        *sample = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }
    // SAFETY: the title's output buffer holds one block of the stream.
    unsafe { std::ptr::copy(output.as_ptr(), command.output, samples) };
    true
}

/// Completes the command at once: its output block is the convolution where
/// it is computed, silence otherwise.
pub extern "system" fn XDspSubmitCommand(
    stream: *mut Stream,
    command: *const Command,
    ticket: *mut u32,
) -> HRESULT {
    if stream.is_null() || command.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: a stream from `XDspActivate`, the title's command.
    let (stream, command) = unsafe { (&mut *stream, &*command) };
    if !command.output.is_null() {
        let samples = (stream.frames * stream.channels) as usize;
        if !write_convolution(stream, command, samples) {
            // SAFETY: the title's output buffer holds one block of the stream.
            unsafe { std::ptr::write_bytes(command.output, 0, samples) };
        }
    }
    let status = &mut *stream.status;
    let next = status.submitted.wrapping_add(1);
    // SAFETY: the status block is read by title code on other threads.
    unsafe {
        std::ptr::write_volatile(&mut status.submitted, next);
        std::ptr::write_volatile(&mut status.result, S_OK);
        std::ptr::write_volatile(&mut status.completed, next);
    }
    if !ticket.is_null() {
        // SAFETY: optional out parameter.
        unsafe { ticket.write(next) };
    }
    S_OK
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "dsp",
        dlls: &["chad.dll"],
        exports: vec![
            hle_export!(XDspConnectWithMaximumStreamLimit),
            hle_export!(XDspDisconnect),
            hle_export!(XDspActivate),
            hle_export!(XDspDeactivate),
            hle_export!(XDspSubmitCommand),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convolution_stream_as_the_title_drives_it() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                0x80,
                1,
                &mut dsp
            ),
            S_OK
        );
        let ir = vec![0f32; 0x800];
        // Stereo convolution with option 2, as the title asks for.
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 2,
            frames: 0x400,
            channels: 2,
            ir_floats: 0x800,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let mut output = vec![1f32; 0x800];
        let input = vec![0.5f32; 0x800];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        let mut ticket = 0;
        assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
        // SAFETY: the stream's status block.
        let (completed, result) = unsafe { ((*status).completed, (*status).result) };
        assert_eq!((completed, result), (ticket, S_OK));
        // An all-zero filter is silent, convolved or not.
        assert!(output.iter().all(|&s| s == 0.0));
        assert_eq!(XDspDeactivate(stream), S_OK);

        // Mono streams refuse stereo options; transforms are mono only.
        let bad = StreamDesc {
            channels: 1,
            ..desc
        };
        assert_eq!(
            XDspActivate(dsp, &bad, &mut status, &mut stream),
            E_INVALIDARG
        );
        let transform = StreamDesc {
            kind: 2,
            options: 0,
            channels: 1,
            ir_floats: 0,
            ir: std::ptr::null(),
            ..desc
        };
        assert_eq!(
            XDspActivate(dsp, &transform, &mut status, &mut stream),
            S_OK
        );
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    #[cfg(windows)]
    #[test]
    fn convolution_accepts_a_bounded_impulse_and_processes_in_place() {
        let mut pulse = [0.0f32; 0x200];
        pulse[0] = 1.0;
        let ir = convolve::encode_ir(&pulse, 0x200);
        let dsp = Dsp {
            max_streams: 1,
            ir_seconds: 1,
            active: Mutex::new(0),
        };
        let mut desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: 0x200,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let mut stream = Stream {
            dsp: std::ptr::null_mut(),
            frames: desc.frames,
            channels: desc.channels,
            status: Box::new(Status {
                submitted: 0,
                completed: 0,
                reserved: 0,
                result: S_OK,
            }),
            convolver: make_convolver(&dsp, &desc),
            deinterleaved: false,
        };
        let mut samples = [0.25f32; 0x200];
        let mut reference = make_convolver(&dsp, &desc).unwrap();
        let mut expected = [0.0f32; 0x200];
        let scale = gain();
        assert!(reference.process(&samples, &mut expected, [scale; 2], false, false));
        for s in &mut expected {
            *s = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
        }
        assert!(expected.iter().any(|sample| sample.abs() > 0.1));
        let command = Command {
            gains: [1.0; 2],
            input: samples.as_ptr(),
            output: samples.as_mut_ptr(),
            reserved: 0,
        };
        assert!(write_convolution(&mut stream, &command, samples.len()));
        assert_eq!(samples, expected);
        desc.ir_floats = u32::MAX;
        assert!(make_convolver(&dsp, &desc).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn a_mono_convolution_is_computed_and_clamps_output() {
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                0x10_0000,
                24,
                0x80,
                1,
                &mut dsp
            ),
            S_OK
        );
        // A response of one sample, 0.5, two samples late.
        let ir = convolve::title_ir(&[0.0, 0.0, 0.5], 0x400);
        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: 0x400,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);
        let input: Vec<f32> = (0..0x400).map(|i| (i % 7) as f32 / 7.0).collect();
        let mut output = vec![0f32; 0x400];
        let command = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        let mut ticket = 0;
        assert_eq!(XDspSubmitCommand(stream, &command, &mut ticket), S_OK);
        for n in 2..0x400 {
            let want = (input[n - 2] * 0.5 * gain()).clamp(-1.0, 1.0);
            assert!(
                (output[n] - want).abs() < 2e-3,
                "sample {n}: {} vs {want}",
                output[n]
            );
        }
        // Extreme gain clamps cleanly to [-1.0, 1.0], and NaN input yields finite output.
        let mut hot_input = vec![1.0f32; 0x400];
        hot_input[0] = f32::NAN;
        let hot_cmd = Command {
            gains: [10.0, 10.0],
            input: hot_input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        assert_eq!(XDspSubmitCommand(stream, &hot_cmd, &mut ticket), S_OK);
        assert!(output.iter().all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    /// Real title IRs reach ~213k floats (>384 KiB connection block). Verify a
    /// long IR exceeding `base_length` plays accurately through the API.
    #[cfg(windows)]
    #[test]
    fn a_long_ir_exceeding_connection_block_plays_through_api() {
        const FRAMES: usize = 0x400;
        // 384 KiB connection block (same as retail title)
        let mut base = vec![0u8; 393_216];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                base.len() as u32,
                24,
                0x80,
                2,
                &mut dsp
            ),
            S_OK
        );
        // 105 partitions (~215k floats, ~860 KiB > 384 KiB connection block),
        // with an echo tap placed deep inside the filter (block 104, sample 5).
        let mut time = vec![0.0f32; FRAMES * 105];
        time[FRAMES * 2 + 3] = 0.5;
        time[FRAMES * 104 + 5] = 0.25;
        let ir = convolve::title_ir(&time, FRAMES);
        assert!(ir.len() > 213_000, "IR should exceed 213k floats");
        assert!(ir.len() * size_of::<f32>() > base.len());

        let desc = StreamDesc {
            kind: CONVOLUTION,
            options: 0,
            frames: FRAMES as u32,
            channels: 1,
            ir_floats: ir.len() as u32,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(XDspActivate(dsp, &desc, &mut status, &mut stream), S_OK);

        let mut impulse = vec![0.0f32; FRAMES];
        impulse[0] = 1.0;
        let quiet = vec![0.0f32; FRAMES];
        let mut out = vec![0.0f32; FRAMES];

        for block_idx in 0..=104 {
            let src = if block_idx == 0 { &impulse } else { &quiet };
            let cmd = Command {
                gains: [1.0, 1.0],
                input: src.as_ptr(),
                output: out.as_mut_ptr(),
                reserved: 0,
            };
            assert_eq!(XDspSubmitCommand(stream, &cmd, std::ptr::null_mut()), S_OK);
            if block_idx == 2 {
                let want = (0.5 * gain()).clamp(-1.0, 1.0);
                assert!(
                    (out[3] - want).abs() < 5e-3,
                    "early tap mismatch: got {} vs {want}",
                    out[3]
                );
            } else if block_idx == 104 {
                let want = (0.25 * gain()).clamp(-1.0, 1.0);
                assert!(
                    (out[5] - want).abs() < 5e-3,
                    "deep tap at block 104 mismatch: got {} vs {want}",
                    out[5]
                );
            }
        }
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }

    /// Stereo convolution (both interleaved and deinterleaved, with per-channel
    /// stereo IRs) works end-to-end through `XDspActivate` / `XDspSubmitCommand`.
    #[cfg(windows)]
    #[test]
    fn stereo_interleaved_and_deinterleaved_play_through_api() {
        const FRAMES: usize = 0x400;
        let mut base = vec![0u8; 0x10_0000];
        let mut dsp = std::ptr::null_mut();
        assert_eq!(
            XDspConnectWithMaximumStreamLimit(
                base.as_mut_ptr().cast(),
                base.len() as u32,
                24,
                0x80,
                2,
                &mut dsp
            ),
            S_OK
        );

        let mut left_time = vec![0.0f32; FRAMES];
        left_time[2] = 0.6;
        let mut right_time = vec![0.0f32; FRAMES];
        right_time[7] = 0.4;
        let mut ir = convolve::title_ir(&left_time, FRAMES);
        let per_channel = ir.len();
        ir.extend(convolve::title_ir(&right_time, FRAMES));

        // 1. Interleaved stereo with STEREO_IR (options = 8)
        let desc_interleaved = StreamDesc {
            kind: CONVOLUTION,
            options: STEREO_IR,
            frames: FRAMES as u32,
            channels: 2,
            ir_floats: per_channel as u32,
            ir: ir.as_ptr(),
        };
        let (mut status, mut stream) = (std::ptr::null(), std::ptr::null_mut());
        assert_eq!(
            XDspActivate(dsp, &desc_interleaved, &mut status, &mut stream),
            S_OK
        );
        let mut input = vec![0.0f32; FRAMES * 2];
        input[0] = 1.0; // L[0]
        input[1] = 1.0; // R[0]
        let mut output = vec![0.0f32; FRAMES * 2];
        let cmd = Command {
            gains: [1.0, 1.0],
            input: input.as_ptr(),
            output: output.as_mut_ptr(),
            reserved: 0,
        };
        assert_eq!(XDspSubmitCommand(stream, &cmd, std::ptr::null_mut()), S_OK);
        let want_l = (0.6 * gain()).clamp(-1.0, 1.0);
        let want_r = (0.4 * gain()).clamp(-1.0, 1.0);
        assert!(
            (output[2 * 2] - want_l).abs() < 5e-3,
            "interleaved L[2]: {} vs {want_l}",
            output[2 * 2]
        );
        assert!(
            output[2 * 2 + 1].abs() < 5e-3,
            "interleaved R[2] should be silent: {}",
            output[2 * 2 + 1]
        );
        assert!(
            (output[7 * 2 + 1] - want_r).abs() < 5e-3,
            "interleaved R[7]: {} vs {want_r}",
            output[7 * 2 + 1]
        );
        assert_eq!(XDspDeactivate(stream), S_OK);

        // 2. Deinterleaved stereo with STEREO_IR | DEINTERLEAVED (options = 10)
        let desc_deint = StreamDesc {
            options: STEREO_IR | DEINTERLEAVED,
            ..desc_interleaved
        };
        assert_eq!(
            XDspActivate(dsp, &desc_deint, &mut status, &mut stream),
            S_OK
        );
        let mut deint_in = vec![0.0f32; FRAMES * 2];
        deint_in[0] = 1.0; // L[0]
        deint_in[FRAMES] = 1.0; // R[0]
        let mut deint_out = vec![0.0f32; FRAMES * 2];
        let cmd2 = Command {
            gains: [1.0, 1.0],
            input: deint_in.as_ptr(),
            output: deint_out.as_mut_ptr(),
            reserved: 0,
        };
        assert_eq!(XDspSubmitCommand(stream, &cmd2, std::ptr::null_mut()), S_OK);
        assert!(
            (deint_out[2] - want_l).abs() < 5e-3,
            "deinterleaved L[2]: {} vs {want_l}",
            deint_out[2]
        );
        assert!(
            deint_out[FRAMES + 2].abs() < 5e-3,
            "deinterleaved R[2] should be silent: {}",
            deint_out[FRAMES + 2]
        );
        assert!(
            (deint_out[FRAMES + 7] - want_r).abs() < 5e-3,
            "deinterleaved R[7]: {} vs {want_r}",
            deint_out[FRAMES + 7]
        );
        assert_eq!(XDspDeactivate(stream), S_OK);
        assert_eq!(XDspDisconnect(dsp), S_OK);
    }
}
