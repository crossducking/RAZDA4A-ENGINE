# Fetch only the tagged release. No administrator account or game data needed.
[CmdletBinding()]
param([switch]$CheckOnly, [string]$ArchivePath)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $PSScriptRoot 'dist\P01.1'
$manifest = Join-Path $PSScriptRoot 'P01-SHA256SUMS.txt'
$asset = 'RAZDA4A-ENGINE-P01.1-win-x64.zip'
function Check-Package([string]$folder) {
    $count = 0
    foreach ($line in (Get-Content -LiteralPath $manifest)) {
        if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw 'Malformed P01 checksum list.' }
        $expected, $name = $Matches[1], $Matches[2]
        $file = Join-Path $folder $name
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
            throw "P01 checksum mismatch: $name"
        }
        $count++
    }
    if ($count -ne 6) { throw 'Incomplete P01 checksum list.' }
}
if (!(Test-Path -LiteralPath $dir)) {
    $base = Split-Path -Parent $dir
    New-Item -ItemType Directory -Path $base -Force | Out-Null
    $tmp = Join-Path $base ([guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    if (!$ArchivePath) {
        $ArchivePath = Join-Path $tmp $asset
        $url = "https://github.com/crossducking/RAZDA4A-ENGINE/releases/download/engine-r-p01.1/$asset"
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -Uri $url -UseBasicParsing -OutFile $ArchivePath
    }
    $zipHash = (Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash
    if ($zipHash -ne 'c31d8d07d9d2059e701e48793d0cdea711c1bb812b2e4942602a93166dcbe8b4') { throw 'Unexpected P01.1 archive checksum.' }
    $stage = Join-Path $tmp 'package'
    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $stage
    Check-Package $stage
    [IO.Directory]::Move($stage, $dir)
    # Only files created by this invocation can remain in the staging directory.
    $download = Join-Path $tmp $asset
    if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download }
    [IO.Directory]::Delete($tmp)
}
Check-Package $dir
$launcher = Join-Path $dir 'RAZDA4A XEN Launcher.exe'
if ($CheckOnly) {
    $p = Start-Process -FilePath $launcher -WorkingDirectory $dir -ArgumentList '--check-p01' -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "Launcher check failed ($($p.ExitCode))" }
    Write-Output 'P01 integrity and launcher checks passed.'
} else {
    Start-Process -FilePath $launcher -WorkingDirectory $dir
}
