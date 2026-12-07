# Engine R P01 · 2026-12-07

The measured 155 s manual walk delivered 15.79 native FPS, p99 171.8 ms and 28 intervals above 150 ms with FG disabled. [Measurements and caveats](../../benchmarks/hw06-game.md).

---

## Wave 14 · legacy instructions

# Performance (Wave 14)

Native FPS (Frame Generation OFF) is always reported separately from FSR 3.1.6 Frame Generation 2x display FPS.

## 1. Primary 6-core test system (16 GB RAM / 16 GB VRAM)

**Hardware:** AMD Ryzen 5 5600 (6C/12T), Radeon RX 9060 XT 16 GB, 16 GB DDR4, NVMe SSD, Windows 10 (19045) + Agility SDK `1.620.2`, 1080p, RT OFF, warm shader cache.

| Workload / Profile | Native FPS (med / peak) | Frame time (`p50` / `p99`) | Draws/frame | Display FPS (FG 2x) |
|---|---:|---:|---:|---:|
| Open-world scene — Wave 14 Main (`FG=0`) | **17.8 / 19.9** | **52.0–56.1 ms / 77.8–92.1 ms** | 4,300–7,700 | **35–40** |
| Dense urban scene (10k draws) — Wave 14 Main | **16.3 / 17.0** | **58.4–59.6 ms / 83.3–95.8 ms** | **10,000+** | **32–34** |
| Dense urban scene — Wave 13 baseline | 12.9 / 15.9 | 77.7 ms / 124+ ms | 10,070 | 26–32 |

Extended 8.5-minute continuous run completed with `0` crashes and `0` OOM events.

## 2. 8-core X3D reference

**Hardware:** AMD Ryzen 7 7800X3D + Radeon RX 9060 XT 16 GB.
- Native (FG OFF): **~31 FPS**
- Display (FSR FG 2x): **62–63 FPS**

## 3. Safe Mode on 8 GB VRAM

**Hardware:** AMD Ryzen 5 5500X3D, Radeon RX 7600 8 GB, 32 GB DDR4, Windows 11, 1080p, `presets\4_Safe_Mode_8GB_12GB_VRAM.bat`, 180 s run.
- Native FPS: **12.7** (up from 3.67), FG 2x: **24.86 FPS**
- Frame time: `p50` 68.90 ms, `p99` **242.26 ms**
- Peak VRAM: **6,169 MB** (`0` errors, `0` OOM)
