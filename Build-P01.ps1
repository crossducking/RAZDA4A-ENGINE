# Run in a Windows x64 MSVC developer shell. No game or installed copy needed.
[CmdletBinding()]
param(
    [string]$OutputDir = (Join-Path $PSScriptRoot 'dist\P01-local'),
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir)
if (Test-Path -LiteralPath $out) { throw "Choose a new output folder. Already exists: $out" }
if ($env:CARGO_BUILD_TARGET) { throw 'Use the default x86_64-pc-windows-msvc host. Clear CARGO_BUILD_TARGET first.' }
$target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $root 'victory\target' }
$previousTarget = $env:CARGO_TARGET_DIR
$env:CARGO_TARGET_DIR = $target
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
# Keep local paths out of panic strings and the executable's CodeView entry.
$flags = @("--remap-path-prefix=$root\victory=src", "--remap-path-prefix=$target=target",
           "--remap-path-prefix=$env:USERPROFILE=home", '-Clink-arg=/PDBALTPATH:%_PDB%')
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
Push-Location (Join-Path $root 'victory')
try {
    $native = 'D3D12/D3D12Core.dll','fidelityfx/amd_fidelityfx_framegeneration_dx12.dll',
        'fidelityfx/amd_fidelityfx_loader_dx12.dll','fidelityfx/amd_fidelityfx_upscaler_dx12.dll'
    $sums = Get-Content -LiteralPath "$root\SHA256SUMS.txt"
    foreach ($name in $native) {
        $hash = (Get-FileHash -LiteralPath "$root\$name" -Algorithm SHA256).Hash
        if ($sums -notcontains "$hash  $name") { throw "Dependency checksum mismatch: $name" }
    }
    $cargoOptions = @('--locked')
    if ($Offline) { $cargoOptions += '--offline' }
    $sdk = Join-Path $target 'diag\D3D12'
    New-Item -ItemType Directory -Path $sdk -Force | Out-Null
    Copy-Item -LiteralPath "$root\D3D12\D3D12Core.dll" -Destination $sdk
    cargo build @cargoOptions --profile diag -p victory --features diagnostics
    if ($LASTEXITCODE) { throw "Cargo failed ($LASTEXITCODE)" }
    $RuntimePath = Join-Path $target 'diag\victory.exe'
    $publish = @('publish','tools\launcher\Razda4aLauncher.csproj','-c','Release','-r','win-x64',
        '--self-contained','false','--disable-build-servers','-p:UseSharedCompilation=false','-o',$out)
    if ($Offline) { $publish += '--no-restore' }
    dotnet @publish
    if ($LASTEXITCODE) { throw "Launcher build failed ($LASTEXITCODE)" }
    Copy-Item -LiteralPath $RuntimePath -Destination "$out\RAZDA4A_XEN.exe"
    foreach ($name in $native) {
        New-Item -ItemType Directory -Path (Split-Path "$out\$name") -Force | Out-Null
        Copy-Item -LiteralPath "$root\$name" -Destination "$out\$name"
    }
    foreach ($name in 'LICENSE','pagefile_16gb_ram.ps1','backup_saves.bat','P01.txt') {
        Copy-Item -LiteralPath "$root\$name" -Destination $out
    }
    Copy-Item -LiteralPath "$root\P01.json" -Destination "$out\WAVE.json"
    $outFiles = @('RAZDA4A_XEN.exe','RAZDA4A XEN Launcher.exe') + $native
    foreach ($file in $outFiles) {
        if (!(Test-Path -LiteralPath "$out\$file" -PathType Leaf)) { throw "Missing: $file" }
    }
    $outFiles | ForEach-Object {
        (Get-FileHash -Algorithm SHA256 -LiteralPath "$out\$_").Hash.ToLowerInvariant() + '  ' + $_
    } | Set-Content -Encoding ASCII -LiteralPath "$out\SHA256SUMS.txt"
    $cfg = & "$out\RAZDA4A_XEN.exe" config
    if ($LASTEXITCODE -or !($cfg -match 'D3D12Core\.dll \(version 620\)')) {
        throw 'Missing Agility SDK exports. Use a fresh CARGO_TARGET_DIR and rebuild.'
    }
    $check = Start-Process -FilePath "$out\RAZDA4A XEN Launcher.exe" -ArgumentList '--check-p01' -Wait -PassThru
    if ($check.ExitCode -ne 0) { throw "Launcher check failed ($($check.ExitCode))" }
    Write-Output "Verified P01 package: $out"
} finally {
    Pop-Location
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
}
