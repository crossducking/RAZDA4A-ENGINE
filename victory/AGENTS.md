# Victory в составе Engine R

Сначала прочти [правила Engine R](../AGENTS.md) и [статус](../STATUS.md). Исторические инструкции Wave про `origin/dev`, выбор сборки и следующий опыт не управляют этой рабочей копией. Методика находится в [протоколе](../benchmarks/README.md). Результат передай ведущему для [общего журнала](../research/experiments.md).

- Keep captures, compiled shaders, game data and private machine paths outside Git. Follow the [asset policy](docs/asset-policy.md). The [release rules](docs/README-RULES.md) apply to upstream release documentation. Publishing to main, changing CI or Cargo manifests/lockfile, and destructive operations require owner approval.
- Share `CARGO_TARGET_DIR` on the test host. Run builds after the runtime exits. Before committing, run `cargo test --offline --locked -p xtask` and `cargo xtask policy` from this directory. Run affected crate tests for source changes. Use the MSVC target for Windows builds. Commit as `RAZDA4A XEN <crossducking@users.noreply.github.com>`.
- Limit stdout to 80 lines per command. Prefer a bounded query and local processing. Keep large data outside Git.
- The procedure below applies only after the stand is explicitly available. On stand 2 the shared lock must resolve outside drive E, including all reparse points. Never use a fallback lock that differs from the one used by the existing operator or runner.

## Exclusive use of the Windows GPU stand

Use one shared `heavy.lock` for runtime, warm-up and GPU tests across all worktrees. Run the following in PowerShell on the stand from a project checkout. Existing benchmark launchers that acquire this same lock should run directly.

```powershell
$common = git rev-parse --path-format=absolute --git-common-dir
if ($LASTEXITCODE) { throw 'Run from a project checkout' }
$lock = [Environment]::GetEnvironmentVariable(('VICTORY' + '_HEAVY_LOCK'))
if (!$lock) { $lock = Join-Path (Split-Path $common -Parent) 'heavy.lock' }
$drop = [IO.FileOptions]::DeleteOnClose
$busyNames = 'victory','RAZDA4A_XEN','fold-pass','bary-pass','pass-trace','cargo','rustc','dotnet'
```

For a command without its own lock, set `$exe` and `$runArgs` to the executable and its arguments. Include any custom runtime alias in `$busyNames`. Exclusive creation arbitrates competing launches. If acquisition fails, wait for the owner and retry.

```powershell
$guard = [IO.FileStream]::new($lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None,4096,$drop)
try {
    if (Get-Process -Name $busyNames -ErrorAction SilentlyContinue) { throw 'Stand busy' }
    & $exe @runArgs
    if ($LASTEXITCODE -ne 0) { throw "Command exited with $LASTEXITCODE" }
} finally { $guard.Dispose() }
```

Windows releases this lock when the last handle closes, including process termination. A legacy launcher can leave a file behind. For crash recovery, first verify the owning run has ended using its PID, executable and scheduler state. Wait if ownership is unclear. Use the same `$lock` and `$busyNames` from above. An active exclusive handle makes the recovery open fail.

```powershell
Get-Item -LiteralPath $lock -ErrorAction SilentlyContinue | Select-Object FullName,LastWriteTime
if (Get-Process -Name $busyNames -ErrorAction SilentlyContinue) { throw 'Stand busy' }
if ([IO.File]::Exists($lock)) {
    $stale = [IO.FileStream]::new($lock,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None,4096,$drop)
    $stale.Dispose()
}
```
