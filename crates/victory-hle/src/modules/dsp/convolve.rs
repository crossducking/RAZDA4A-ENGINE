//! Partitioned frequency-domain convolution for the console's audio DSP,
//! kept host-independent so its arithmetic is covered on every platform.
//!
//! The title hands each impulse response to `XDspActivate` already in the
//! coprocessor's frequency-domain layout: a run of interleaved `(re, im)`
//! float pairs split into partitions of `block` pairs (`2 * block` floats)
//! each. A stereo IR (`options & 8`) holds one such run per channel. Each
//! partition is the unscaled `2 * block`-point FFT of a `2 * block`-sample
//! window advancing by `block` samples, storing bins `0..block` (the Nyquist
//! bin is omitted and reconstructed via conjugate symmetry). A trailing
//! partition starting with `0xFFFF_ACE1` (or a non-finite word) holds hardware
//! schedule metadata and is not filter data.
//!
//! Each stored partition is converted once at stream activation to a
//! zero-padded `block`-sample time slice so uniform partitioned overlap-add
//! reproduces exact linear convolution without doubling overlapping halves,
//! while keeping zero per-block heap allocations, cached radix-2 twiddle
//! tables, conjugate-symmetric half-spectrum accumulation (bins `0..=block`,
//! including Nyquist), and a silent-ring fast path per channel.

const TRAILER: u32 = 0xFFFF_ACE1;

/// Precomputed tables for a radix-2 FFT of size `n`.
struct FftPlan {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
    rev: Vec<u16>,
}

impl FftPlan {
    fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n > 1 && n <= u16::MAX as usize + 1);
        let bits = n.trailing_zeros();
        let rev = (0..n)
            .map(|i| (i.reverse_bits() >> (usize::BITS - bits)) as u16)
            .collect();
        let (cos, sin) = (0..n / 2)
            .map(|k| {
                let a = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
                (a.cos() as f32, a.sin() as f32)
            })
            .unzip();
        Self { n, cos, sin, rev }
    }

    /// In-place radix-2 FFT. When `inverse` is true, flips the twiddle sign
    /// and scales by `1 / n`.
    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        let n = self.n;
        debug_assert_eq!(re.len(), n);
        debug_assert_eq!(im.len(), n);
        for i in 0..n {
            let j = self.rev[i] as usize;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let sign = if inverse { -1.0 } else { 1.0 };
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let (wr, wi) = (self.cos[k * step], sign * self.sin[k * step]);
                    let (a, b) = (start + k, start + k + half);
                    let (br, bi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                    re[b] = re[a] - br;
                    im[b] = im[a] - bi;
                    re[a] += br;
                    im[a] += bi;
                }
            }
            len *= 2;
        }
        if inverse {
            let inv_n = 1.0 / n as f32;
            for (r, i) in re.iter_mut().zip(im.iter_mut()) {
                *r *= inv_n;
                *i *= inv_n;
            }
        }
    }
}

fn cached_plan(n: usize) -> Option<&'static FftPlan> {
    match n {
        1024 => {
            static PLAN_1024: std::sync::OnceLock<FftPlan> = std::sync::OnceLock::new();
            Some(PLAN_1024.get_or_init(|| FftPlan::new(1024)))
        }
        2048 => {
            static PLAN_2048: std::sync::OnceLock<FftPlan> = std::sync::OnceLock::new();
            Some(PLAN_2048.get_or_init(|| FftPlan::new(2048)))
        }
        _ => None,
    }
}

enum Plan {
    Static(&'static FftPlan),
    Owned(FftPlan),
}

impl Plan {
    fn for_len(n: usize) -> Self {
        match cached_plan(n) {
            Some(plan) => Self::Static(plan),
            None => Self::Owned(FftPlan::new(n)),
        }
    }

    fn run(&self, re: &mut [f32], im: &mut [f32], inverse: bool) {
        match self {
            Self::Static(plan) => plan.run(re, im, inverse),
            Self::Owned(plan) => plan.run(re, im, inverse),
        }
    }
}

/// Per-channel filter partitions, input spectrum ring, and overlap-add tail.
struct ChannelState {
    /// Stored filter spectra: `parts * half_bins` (`half_bins = block + 1`,
    /// covering bins `0..=block` including Nyquist).
    h_re: Vec<f32>,
    h_im: Vec<f32>,
    /// Ring of the last `parts` input spectra (`parts * half_bins`); `head` is newest.
    x_re: Vec<f32>,
    x_im: Vec<f32>,
    head: usize,
    /// Consecutive silent input blocks; once `> parts`, both the ring and
    /// overlap tail are empty so the output is silence with zero arithmetic.
    quiet: usize,
    /// Overlap-add tail of `block` samples carried into the next block.
    tail: Vec<f32>,
}

/// One stream's mono or stereo partitioned overlap-add convolution state.
pub(super) struct Convolver {
    block: usize,
    fft_len: usize,
    /// `block + 1` unique bins of a real `2 * block`-point FFT (DC..=Nyquist).
    half_bins: usize,
    parts: usize,
    plan: Plan,
    channels: Vec<ChannelState>,
    /// Reusable FFT scratch buffers (zero heap allocations per block).
    scratch_re: Vec<f32>,
    scratch_im: Vec<f32>,
    sum_re: Vec<f32>,
    sum_im: Vec<f32>,
}

impl Convolver {
    /// Builds a convolver from `ir`, holding `ir_floats` floats per channel.
    /// When `stereo_ir` is true, each channel reads its own filter run;
    /// otherwise channel 0's filter feeds all channels.
    pub(super) fn new(
        ir: &[f32],
        ir_floats: usize,
        block: usize,
        channels: usize,
        stereo_ir: bool,
    ) -> Option<Self> {
        if !block.is_power_of_two()
            || block == 0
            || block > (u16::MAX as usize + 1) / 2
            || !(1..=2).contains(&channels)
        {
            return None;
        }
        let fft_len = block * 2;
        let half_bins = block + 1;
        let partition_floats = fft_len;
        let mut blocks = ir_floats / partition_floats;
        let needed_floats = ir_floats.checked_mul(if stereo_ir { channels } else { 1 })?;
        if blocks == 0 || ir.len() < needed_floats {
            return None;
        }

        // The console's IRs end in a metadata/schedule partition starting with
        // `0xFFFF_ACE1` (or a non-finite word). Stop at the first such partition
        // in any channel's IR run.
        for src_ch in 0..if stereo_ir { channels } else { 1 } {
            let base = src_ch * ir_floats;
            if let Some(first) = (0..blocks).find(|&part| {
                let at = base + part * partition_floats;
                ir.get(at)
                    .is_some_and(|v| v.to_bits() == TRAILER || !v.is_finite())
            }) {
                blocks = blocks.min(first);
            }
        }
        if blocks == 0 {
            return None;
        }

        // Trim trailing all-zero partitions across all source channels so long
        // zero-padded buffers do not waste per-block CPU cycles.
        while blocks > 1 {
            let last = blocks - 1;
            let all_zero = (0..if stereo_ir { channels } else { 1 }).all(|src_ch| {
                let start = src_ch * ir_floats + last * partition_floats;
                ir[start..start + partition_floats]
                    .iter()
                    .all(|&v| v == 0.0)
            });
            if all_zero {
                blocks -= 1;
            } else {
                break;
            }
        }

        let plan = Plan::for_len(fft_len);
        let mut scratch_re = vec![0.0f32; fft_len];
        let mut scratch_im = vec![0.0f32; fft_len];

        let mut ch_states = Vec::with_capacity(channels);
        for channel in 0..channels {
            let source = if stereo_ir { channel } else { 0 };
            let base = source * ir_floats;
            let mut h_re = vec![0.0f32; blocks * half_bins];
            let mut h_im = vec![0.0f32; blocks * half_bins];
            for part in 0..blocks {
                let start = base + part * partition_floats;
                let stored = &ir[start..start + partition_floats];
                scratch_re.fill(0.0);
                scratch_im.fill(0.0);
                for bin in 0..block {
                    let r = stored[2 * bin];
                    let i = stored[2 * bin + 1];
                    scratch_re[bin] = if r.is_finite() { r } else { 0.0 };
                    scratch_im[bin] = if i.is_finite() { i } else { 0.0 };
                }
                // Bin 0 (DC) is real; bin `block` (Nyquist) was not stored and
                // stays 0; upper half mirrors lower half by conjugate symmetry.
                scratch_im[0] = 0.0;
                for bin in 1..block {
                    scratch_re[fft_len - bin] = scratch_re[bin];
                    scratch_im[fft_len - bin] = -scratch_im[bin];
                }
                // Convert 2-block overlapping hardware window to a zero-padded
                // `block`-sample slice for exact overlap-add without double
                // counting the overlap.
                plan.run(&mut scratch_re, &mut scratch_im, true);
                scratch_re[block..].fill(0.0);
                scratch_im.fill(0.0);
                plan.run(&mut scratch_re, &mut scratch_im, false);
                let dst = part * half_bins;
                h_re[dst..dst + half_bins].copy_from_slice(&scratch_re[..half_bins]);
                h_im[dst..dst + half_bins].copy_from_slice(&scratch_im[..half_bins]);
            }
            ch_states.push(ChannelState {
                h_re,
                h_im,
                x_re: vec![0.0f32; blocks * half_bins],
                x_im: vec![0.0f32; blocks * half_bins],
                head: 0,
                quiet: usize::MAX,
                tail: vec![0.0f32; block],
            });
        }

        Some(Self {
            block,
            fft_len,
            half_bins,
            parts: blocks,
            plan,
            channels: ch_states,
            scratch_re,
            scratch_im,
            sum_re: vec![0.0f32; fft_len],
            sum_im: vec![0.0f32; fft_len],
        })
    }

    /// Clears the block history and overlap tail (used by tests).
    #[cfg(test)]
    pub(super) fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.x_re.fill(0.0);
            ch.x_im.fill(0.0);
            ch.tail.fill(0.0);
            ch.head = 0;
            ch.quiet = usize::MAX;
        }
    }

    /// Convolves one block of `block * channels` samples. `input` and `output`
    /// are interleaved unless the matching `deinterleaved_*` flag is set.
    /// `gains` is `[begin, end]` (`beginScale`/`endScale`), ramped linearly
    /// across the block.
    pub(super) fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        gains: [f32; 2],
        deinterleaved_input: bool,
        deinterleaved_output: bool,
    ) -> bool {
        let num_channels = self.channels.len();
        let needed = self.block * num_channels;
        if input.len() < needed || output.len() < needed {
            return false;
        }
        let block = self.block;
        let fft_len = self.fft_len;
        let half_bins = self.half_bins;
        let parts = self.parts;
        let begin_gain = if gains[0].is_finite() { gains[0] } else { 0.0 };
        let end_gain = if gains[1].is_finite() { gains[1] } else { 0.0 };
        let step = (end_gain - begin_gain) / block as f32;

        for (channel, ch) in self.channels.iter_mut().enumerate() {
            let mut silent = true;
            for frame in 0..block {
                let index = if deinterleaved_input {
                    channel * block + frame
                } else {
                    frame * num_channels + channel
                };
                let sample = input[index];
                let clean = if sample.is_finite() { sample } else { 0.0 };
                if clean != 0.0 {
                    silent = false;
                }
                self.scratch_re[frame] = clean;
            }

            ch.quiet = if silent {
                ch.quiet.saturating_add(1)
            } else {
                0
            };
            ch.head = (ch.head + 1) % parts;
            let slot = ch.head * half_bins;

            if silent {
                ch.x_re[slot..slot + half_bins].fill(0.0);
                ch.x_im[slot..slot + half_bins].fill(0.0);
                // After more than `parts` consecutive silent blocks, both the
                // spectral ring and the 1-block overlap tail are drained.
                if ch.quiet > parts {
                    ch.tail.fill(0.0);
                    for frame in 0..block {
                        let index = if deinterleaved_output {
                            channel * block + frame
                        } else {
                            frame * num_channels + channel
                        };
                        output[index] = 0.0;
                    }
                    continue;
                }
            } else {
                self.scratch_re[block..].fill(0.0);
                self.scratch_im.fill(0.0);
                self.plan
                    .run(&mut self.scratch_re, &mut self.scratch_im, false);
                ch.x_re[slot..slot + half_bins].copy_from_slice(&self.scratch_re[..half_bins]);
                ch.x_im[slot..slot + half_bins].copy_from_slice(&self.scratch_im[..half_bins]);
            }

            self.sum_re[..half_bins].fill(0.0);
            self.sum_im[..half_bins].fill(0.0);
            for k in 0..parts {
                let x_off = ((ch.head + parts - k) % parts) * half_bins;
                let h_off = k * half_bins;
                let xr = &ch.x_re[x_off..x_off + half_bins];
                let xi = &ch.x_im[x_off..x_off + half_bins];
                let hr = &ch.h_re[h_off..h_off + half_bins];
                let hi = &ch.h_im[h_off..h_off + half_bins];
                for bin in 0..half_bins {
                    self.sum_re[bin] += xr[bin] * hr[bin] - xi[bin] * hi[bin];
                    self.sum_im[bin] += xr[bin] * hi[bin] + xi[bin] * hr[bin];
                }
            }
            // Reconstruct the upper half by conjugate symmetry (bins `1..block`;
            // DC at 0 and Nyquist at `block` are real).
            self.sum_im[0] = 0.0;
            self.sum_im[block] = 0.0;
            for bin in 1..block {
                self.sum_re[fft_len - bin] = self.sum_re[bin];
                self.sum_im[fft_len - bin] = -self.sum_im[bin];
            }
            self.plan.run(&mut self.sum_re, &mut self.sum_im, true);

            for frame in 0..block {
                let wet = self.sum_re[frame] + ch.tail[frame];
                let g = begin_gain + step * frame as f32;
                let index = if deinterleaved_output {
                    channel * block + frame
                } else {
                    frame * num_channels + channel
                };
                output[index] = wet * g;
                ch.tail[frame] = self.sum_re[block + frame];
            }
        }
        true
    }
}

/// Builds a frequency-domain IR from time-domain samples (zero-padded single
/// blocks, `block` complex pairs per partition), for tests.
#[cfg(test)]
pub(super) fn encode_ir(time: &[f32], block: usize) -> Vec<f32> {
    let blocks = time.len().div_ceil(block);
    let fft_len = block * 2;
    let plan = Plan::for_len(fft_len);
    let mut out = Vec::with_capacity(blocks * fft_len);
    let mut re = vec![0.0f32; fft_len];
    let mut im = vec![0.0f32; fft_len];
    for block_index in 0..blocks {
        re.fill(0.0);
        im.fill(0.0);
        let start = block_index * block;
        let end = (start + block).min(time.len());
        re[..end - start].copy_from_slice(&time[start..end]);
        plan.run(&mut re, &mut im, false);
        for bin in 0..block {
            out.push(re[bin]);
            out.push(if bin == 0 { 0.0 } else { im[bin] });
        }
    }
    out
}

/// Builds an IR in the title's 2-block overlapping window layout with a
/// trailing `0xFFFF_ACE1` metadata partition, for tests.
#[cfg(test)]
pub(super) fn title_ir(time: &[f32], block: usize) -> Vec<f32> {
    let blocks = time.len().div_ceil(block);
    let fft_len = block * 2;
    let plan = Plan::for_len(fft_len);
    let mut out = Vec::with_capacity((blocks + 1) * fft_len);
    let mut re = vec![0.0f32; fft_len];
    let mut im = vec![0.0f32; fft_len];
    for block_index in 0..blocks {
        re.fill(0.0);
        im.fill(0.0);
        for (i, slot) in re.iter_mut().enumerate() {
            *slot = time.get(block_index * block + i).copied().unwrap_or(0.0);
        }
        plan.run(&mut re, &mut im, false);
        for bin in 0..block {
            out.push(re[bin]);
            out.push(if bin == 0 { 0.0 } else { im[bin] });
        }
    }
    let mut trailer = vec![0.0f32; fft_len];
    trailer[0] = f32::from_bits(TRAILER);
    out.extend(trailer);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn direct(input: &[f32], ir: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0f32; input.len()];
        for (i, &x) in input.iter().enumerate() {
            for (j, &h) in ir.iter().enumerate() {
                if i + j < out.len() {
                    out[i + j] += x * h;
                }
            }
        }
        out
    }

    #[test]
    fn fft_round_trips_a_real_signal() {
        let plan = Plan::for_len(16);
        let orig: Vec<f32> = (0..16).map(|i| (i as f32 * 0.3).sin()).collect();
        let mut re = orig.clone();
        let mut im = vec![0.0f32; 16];
        plan.run(&mut re, &mut im, false);
        plan.run(&mut re, &mut im, true);
        for (a, (b, c)) in re.iter().zip(orig.iter().zip(im.iter())) {
            assert!((a - b).abs() < 1e-4 && c.abs() < 1e-4);
        }
    }

    #[test]
    fn matches_a_direct_convolution_across_blocks() {
        const BLOCK: usize = 1024;
        let ir: Vec<f32> = (0..2500)
            .map(|i| ((i * 37 % 101) as f32 - 50.0) / 400.0 * (-(i as f32) / 900.0).exp())
            .collect();
        let encoded = title_ir(&ir, BLOCK);
        let mut c = Convolver::new(&encoded, encoded.len(), BLOCK, 1, false).unwrap();
        let input: Vec<f32> = (0..BLOCK * 5)
            .map(|i| ((i * 13 % 29) as f32 - 14.0) / 20.0)
            .collect();
        let mut got = vec![0.0f32; BLOCK * 5];
        for (i, o) in input.chunks(BLOCK).zip(got.chunks_mut(BLOCK)) {
            assert!(c.process(i, o, [1.0, 1.0], false, false));
        }
        let want = direct(&input, &ir);
        for (n, (&g, &w)) in got.iter().zip(&want).enumerate() {
            assert!((g - w).abs() < 5e-3, "sample {n}: {g} vs {w}");
        }
    }

    #[test]
    fn matches_direct_convolution_with_512_frame_blocks() {
        const BLOCK: usize = 512;
        let input: Vec<f32> = (0..BLOCK * 4)
            .map(|i| (i as f32 * 0.07).sin() * 0.6)
            .collect();
        let ir: Vec<f32> = (0..BLOCK * 2)
            .map(|i| (-(i as f32) / 300.0).exp() * (i as f32 * 0.11).sin() * 0.2)
            .collect();
        let encoded = title_ir(&ir, BLOCK);
        let mut c = Convolver::new(&encoded, encoded.len(), BLOCK, 1, false).unwrap();
        let mut got = vec![0.0f32; input.len()];
        for (i, o) in input.chunks(BLOCK).zip(got.chunks_mut(BLOCK)) {
            assert!(c.process(i, o, [1.0, 1.0], false, false));
        }
        let want = direct(&input, &ir);
        let err = got
            .iter()
            .zip(&want)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 0.02, "largest error {err}");
    }

    #[test]
    fn stereo_streams_interleaved_and_deinterleaved_keep_channels() {
        const BLOCK: usize = 512;
        let mut ir_left = vec![0.0f32; BLOCK];
        ir_left[0] = 1.0;
        let mut ir_right = vec![0.0f32; BLOCK];
        ir_right[4] = 0.5;
        let mut encoded = encode_ir(&ir_left, BLOCK);
        let per_channel = encoded.len();
        encoded.extend(encode_ir(&ir_right, BLOCK));

        // Interleaved stereo
        let mut convolver = Convolver::new(&encoded, per_channel, BLOCK, 2, true).unwrap();
        let mut input = vec![0.0f32; BLOCK * 2];
        input[0] = 1.0;
        input[1] = 1.0;
        let mut output = vec![0.0f32; BLOCK * 2];
        assert!(convolver.process(&input, &mut output, [1.0, 1.0], false, false));
        assert!((output[0] - 1.0).abs() < 2e-3, "left passed through");
        assert!(output[1].abs() < 2e-3, "right delayed by 4 frames");
        assert!((output[4 * 2 + 1] - 0.5).abs() < 2e-3, "right echo");

        // Deinterleaved stereo
        convolver.reset();
        let mut deint_in = vec![0.0f32; BLOCK * 2];
        deint_in[0] = 1.0; // left frame 0
        deint_in[BLOCK] = 1.0; // right frame 0
        let mut deint_out = vec![0.0f32; BLOCK * 2];
        assert!(convolver.process(&deint_in, &mut deint_out, [1.0, 1.0], true, true));
        assert!((deint_out[0] - 1.0).abs() < 2e-3, "deinterleaved left");
        assert!(deint_out[BLOCK].abs() < 2e-3, "deinterleaved right delay");
        assert!(
            (deint_out[BLOCK + 4] - 0.5).abs() < 2e-3,
            "deinterleaved right echo"
        );
    }

    #[test]
    fn ramps_gain_linearly_from_begin_to_end() {
        const BLOCK: usize = 1024;
        let mut ir = vec![0.0f32; BLOCK];
        ir[0] = 1.0;
        let encoded = encode_ir(&ir, BLOCK);
        let mut c = Convolver::new(&encoded, encoded.len(), BLOCK, 1, false).unwrap();
        let input = vec![1.0f32; BLOCK];
        let mut out = vec![0.0f32; BLOCK];
        assert!(c.process(&input, &mut out, [0.25, 0.75], false, false));
        for (i, &v) in out.iter().enumerate() {
            let expected = 0.25 + (0.75 - 0.25) * (i as f32 / BLOCK as f32);
            assert!(
                (v - expected).abs() < 5e-3,
                "sample {i}: {v} vs {expected}"
            );
        }
        c.reset();
        out.fill(0.0);
        assert!(c.process(&input, &mut out, [1.0, 1.0], false, false));
        assert!((out[0] - 1.0).abs() < 5e-3, "reset clears history");
    }

    #[test]
    fn a_silent_ring_gives_silence_after_tail_drains() {
        const BLOCK: usize = 1024;
        let mut ir = vec![0.0f32; BLOCK];
        ir[BLOCK - 1] = 0.5;
        let encoded = encode_ir(&ir, BLOCK);
        let mut c = Convolver::new(&encoded, encoded.len(), BLOCK, 1, false).unwrap();
        let mut impulse = vec![0.0f32; BLOCK];
        impulse[10] = 1.0;
        let mut out = vec![0.0f32; BLOCK];
        assert!(c.process(&impulse, &mut out, [1.0, 1.0], false, false));
        // Tail sample lands at block 1, frame 9 (10 + 1023 - 1024 = 9).
        assert!(c.process(&[0.0; BLOCK], &mut out, [1.0, 1.0], false, false));
        assert!(
            (out[9] - 0.5).abs() < 5e-3,
            "tail must drain before silent fast path: got {}",
            out[9]
        );
        // Subsequent silent blocks drain cleanly to zero.
        for _ in 0..3 {
            assert!(c.process(&[0.0; BLOCK], &mut out, [1.0, 1.0], false, false));
        }
        assert!(out.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn rejects_bad_layouts_and_buffers() {
        const BLOCK: usize = 512;
        let encoded = encode_ir(&vec![0.0f32; BLOCK], BLOCK);
        assert!(Convolver::new(&encoded, encoded.len(), 0, 1, false).is_none());
        assert!(Convolver::new(&encoded, encoded.len(), BLOCK, 3, false).is_none());
        assert!(Convolver::new(&encoded, 4, BLOCK, 1, false).is_none());
        let mut convolver = Convolver::new(&encoded, encoded.len(), BLOCK, 1, false).unwrap();
        let short = Vec::new();
        let mut output = Vec::new();
        assert!(!convolver.process(&short, &mut output, [1.0, 1.0], false, false));
    }
}
