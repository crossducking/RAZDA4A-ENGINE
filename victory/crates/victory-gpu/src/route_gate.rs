//! One short row per pacing sample for route qualification without Phase 2 profiling.

use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

const EMPTY: u8 = 0;
const RECORDED: u8 = 1;
const DISABLED: u8 = 2;
static MESH: AtomicU8 = AtomicU8::new(DISABLED);
static SUBMITS: AtomicU64 = AtomicU64::new(0);
static PSO_CREATES: AtomicU64 = AtomicU64::new(0);

/// Record presence, with at most one update per frame sample.
pub(crate) fn mesh_recorded() {
    if MESH.load(Relaxed) == EMPTY {
        let _ = MESH.compare_exchange(EMPTY, RECORDED, Relaxed, Relaxed);
    }
}

pub(crate) fn submit_started() {
    if MESH.load(Relaxed) != DISABLED {
        SUBMITS.fetch_add(1, Relaxed);
    }
}

pub(crate) fn pso_create() {
    if MESH.load(Relaxed) != DISABLED {
        PSO_CREATES.fetch_add(1, Relaxed);
    }
}

pub(crate) struct RouteGate {
    writer: BufWriter<std::fs::File>,
    last_flush: Instant,
    frame: u64,
}

impl RouteGate {
    pub(crate) fn open(now: Instant) -> Option<Self> {
        let path = std::env::var_os("VICTORY_ROUTE_GATE_FILE").filter(|path| !path.is_empty())?;
        let writer = (|| {
            let mut writer = BufWriter::with_capacity(16 * 1024, std::fs::File::create(path)?);
            writeln!(
                writer,
                "frame,t_s,draws,presented,mesh_recorded,sub_calls,pso_live_n,dropped_total,tex_uploads_total,tex_upload_bytes_total,tex_due,tex_full_total"
            )?;
            writer.flush()?;
            Ok::<_, std::io::Error>(writer)
        })();
        match writer {
            Ok(writer) => {
                MESH.store(EMPTY, Relaxed);
                Some(Self {
                    writer,
                    last_flush: now,
                    frame: 0,
                })
            }
            Err(error) => {
                tracing::warn!(%error, "could not open route gate telemetry");
                None
            }
        }
    }

    pub(crate) fn record(
        &mut self,
        now: Instant,
        elapsed: Duration,
        draws: u64,
        presented: bool,
    ) -> std::io::Result<()> {
        use crate::draw::{
            HEAP_TEXTURE_BYTES, HEAP_TEXTURES, HEAP_TEXTURES_FULL, HEAP_TEXTURES_QUEUE,
            dropped_total,
        };

        self.frame += 1;
        let mesh = u8::from(MESH.swap(EMPTY, Relaxed) == RECORDED);
        let submits = SUBMITS.swap(0, Relaxed);
        let pso_creates = PSO_CREATES.swap(0, Relaxed);
        writeln!(
            self.writer,
            "{},{:.3},{draws},{},{mesh},{submits},{pso_creates},{},{},{},{},{}",
            self.frame,
            elapsed.as_secs_f64(),
            u8::from(presented),
            dropped_total(),
            HEAP_TEXTURES.load(Relaxed),
            HEAP_TEXTURE_BYTES.load(Relaxed),
            HEAP_TEXTURES_QUEUE[1].load(Relaxed),
            HEAP_TEXTURES_FULL.load(Relaxed),
        )?;
        if now.duration_since(self.last_flush) >= Duration::from_secs(1) {
            self.writer.flush()?;
            self.last_flush = now;
        }
        Ok(())
    }
}

impl Drop for RouteGate {
    fn drop(&mut self) {
        MESH.store(DISABLED, Relaxed);
    }
}
