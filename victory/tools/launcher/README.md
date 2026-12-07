> **Engine R P01** · [Current instructions](../../../README.md). P01 uses a fixed profile in [P01.cs](Services/P01.cs) and supports `--check-p01`. The feature list below is historical.

# RAZDA4A XEN Launcher v1 (.NET 8 WPF)

Portable Windows 10/11 GUI launcher implementing `docs/GUI-LAUNCHER-SPEC.md`:

- **First-Run Setup Wizard**: validates the runtime folder (`RAZDA4A_XEN.exe`, `D3D12\D3D12Core.dll`, `fidelityfx`), validates the unpacked console title folder (`MicrosoftGame.config`, refuses selecting the runtime as the title), detects GPU/VRAM/RAM/pagefile/Smart App Control, and writes `config.bat` + `launcher_prefs.bat` in **UTF-8 without BOM**.
- **Home & Wave Badge**: displays the current Wave from `WAVE.json` + SHA-256 verification against `SHA256SUMS.txt`, official profiles (`Balanced`, `Low-Commit NVMe`, `Max FPS CBV`, `Safe Mode`, `Wave 13 FPS`), independent Frame Generation checkbox (explicitly noting that displayed frames double while native FPS is unchanged), and opt-in `VICTORY_SKIP_INTRO=1`.
- **Settings & Customizer**: exposes only verified runtime switches with a live description panel, JSON preset save/load, `.bat` export, and locked safety invariants (`VICTORY_COMPUTE_WAIT_MS=5000`, `VICTORY_SCALAR_SPLITS=0`, `VICTORY_SKIP_PIPELINES`).
- **Tools**: two-stage shader scan and recorded-pipeline warm-up using the selected launch profile, save backup/restore, confirmed UAC 16 GB pagefile helper, logs folder shortcut, and on-click GitHub Wave check (no auto-download).
- **Offline Sanitized Bug Report**: collects Wave/SHA/hardware/logs, strips personal paths/username/PC name/IP/MAC/emails/tokens, shows a full preview before saving a local `.zip`, with zero background telemetry.

## Build from source

Install the [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0) on Windows and run:

```powershell
dotnet publish tools/launcher/Razda4aLauncher.csproj -c Release -r win-x64 -o dist/launcher
```

This outputs a single portable executable: `dist/launcher/RAZDA4A XEN Launcher.exe`. Place it next to `RAZDA4A_XEN.exe` in your release folder. Existing `.bat` scripts and `RAZDA4A XEN.bat --no-gui` stay fully compatible.
