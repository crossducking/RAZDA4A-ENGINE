# Engine R P01 · 2026-12-07

If P01 is absent from the profile list, open the launcher inside the P01 package. Check the .NET 8 Desktop Runtime x64, [checksums](../../P01-SHA256SUMS.txt), available space and logs/last_run.log. Never publish raw logs.

---

## Wave 14 · legacy instructions

# Troubleshooting

- **Launcher does not open:** Install the .NET 8 Desktop Runtime, or start via `RAZDA4A XEN.bat` (PowerShell UI fallback).
- **Out of memory / black screen on 8–12 GB VRAM or 16 GB RAM:** Switch to `presets\4_Safe_Mode_8GB_12GB_VRAM.bat` (enables `VICTORY_FILE_PHYSICAL=1` and tighter VRAM caps) and configure a 32–48 GB SSD pagefile (`pagefile_16gb_ram.ps1`).
- **Why are `VICTORY_FILE_PHYSICAL` and `VICTORY_STAGING_BAR` disabled by default in `RAZDA4A XEN.bat`?** Windows 10 WDDM 2.7 and non-ReBAR setups do not expose GPU upload BAR heaps, and file-backed physical sections can stall slower drives. Main defaults to `0` for broad stability; Safe Mode turns `VICTORY_FILE_PHYSICAL=1` on when needed.
- **Windows Defender false positives:** Unsigned open-source binaries commonly trigger ML warnings. Verify every binary against [`SHA256SUMS.txt`](../../SHA256SUMS.txt) or build from [`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev).
- **Bug reports:** Run `collect_logs.bat` (redacts personal usernames/paths) and attach the report to a [GitHub Issue](https://github.com/crossducking/RAZDA4A-ENGINE/issues).
