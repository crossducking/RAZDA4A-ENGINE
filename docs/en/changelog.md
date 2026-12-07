# Engine R P01 · 2026-12-07

P01 adds selective prefetch to direct copies, a fixed launcher profile and a [reproducible build procedure](../../README.md). [Early submission](../../benchmarks/hw07.md) remains experimental.

---

## Wave 14 · legacy instructions

# Technical changelog

## Wave 14 (Stage 3.8 — Stable Main)

Selected as the stable `main` release because it predates the post-Wave 14 descriptor/mesh regression (`9712f03`) while delivering peak Stage 3.8 native frame rates and memory stability.

- **`ro_tex_epoch` SRV invariance & 256-slot `FreshTable` bitmask:** read-only world textures are no longer invalidated on RTV/DSV/UAV changes; duplicate `early_textures` pass removed (`-93.5%` `early_t`).
- **`SharedShadowPool` & 16 GB RAM pool protection:** deferred buffer reuse via `victory-bury` and protection against periodic `UPLOAD_POOL` resets (`-542x` WDDM kernel allocations, `-3.7 GB` RAM working set).
- **Thread affinity virtualization (`VICTORY_STAGE3_UNPIN_AFFINITY=1`) & 6-core balance:** balanced worker scheduling (`THIN_THREADS=5`, `LAND_THREADS=2`, `WIDE_SPIN=0`, `LANE_CORE=1`).
- **Coherency & zero-hitch PSO pacing:** `VICTORY_WC_KEEP_STORES=1`, `VICTORY_WC_NO_BACK_MIN_KB=256`, `VICTORY_JOIN_PARTS=12`, FrameGen EMA smoothing (`VICTORY_FRAMEGEN_EMA=1`), and bounded first-wait cold PSO handling.
- **Safe default launch script (`RAZDA4A XEN.bat`):** Main profile defaults to `VICTORY_FILE_PHYSICAL=0` and `VICTORY_STAGING_BAR=0` for broader Windows 10/11 and non-ReBAR compatibility; Safe Mode enables `VICTORY_FILE_PHYSICAL=1` and tighter VRAM budgets.
- **Includes Wave 11–13 foundations:** portable `x86-64-v3` binary, raw-twin foliage/prop geometry fix, `.NET 8 WPF` GUI launcher v1, optional intro skip, live shader compilation banner, bundled Agility SDK `1.620.2`, and 8 GB VRAM Safe Mode.

### Wave 14 Hotfix (Windows 10 Agility SDK)

- **Fixed immediate startup crash on Windows 10 (`hr=0x80070057` / `0xc0000005`):** rebuilt `RAZDA4A_XEN.exe` from the same Wave 14 (`4af821b`) source with `D3D12\D3D12Core.dll` present at build time so PE exports `D3D12SDKVersion=620` and `D3D12SDKPath=".\D3D12\"` are embedded and Windows 10 loads the bundled Agility SDK `1.620.2` instead of the in-box SM 6.5 runtime.
