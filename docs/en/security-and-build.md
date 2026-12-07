# Engine R P01 · 2026-12-07

Use [Build-P01.ps1](../../Build-P01.ps1) from the root with MSVC, Rust 1.98.1 and .NET 8 SDK. [Full build steps](../../README.md). Run `powershell -File .\Start-P01.ps1 -CheckOnly` to download and verify the pinned release without opening the game. [P01 hashes](../../P01-SHA256SUMS.txt).

---

## Wave 14 · legacy instructions

# Security, Checksums & Building from Source

## Verify binaries

Never trust unsigned binaries blindly. Verify every executable and runtime DLL against [`SHA256SUMS.txt`](../../SHA256SUMS.txt):

```powershell
Get-FileHash .\RAZDA4A_XEN.exe -Algorithm SHA256
```

Metadata for this release (`source_commit`: `4af821b`, Wave 14 Stage 3.8) is recorded in [`WAVE.json`](../../WAVE.json).

## Build from source

Source code is hosted on the [`dev`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/dev) branch (and the independent clean-room rewrite on [`v2-clean`](https://github.com/crossducking/RAZDA4A-ENGINE/tree/v2-clean)):

```bash
git clone --branch dev https://github.com/crossducking/RAZDA4A-ENGINE.git
cd RAZDA4A-ENGINE
```

On Windows with the MSVC Rust toolchain:
1. Run `cargo xtask agility` to stage `D3D12Core.dll`.
2. Set `RUSTFLAGS=-C target-cpu=x86-64-v3` and run `cargo build --release --locked -p victory --bin victory`.
3. Optionally publish the `.NET 8 WPF` launcher from `tools/launcher/Razda4aLauncher.csproj`.

Distributed under [GPL-3.0-or-later](../../LICENSE).
