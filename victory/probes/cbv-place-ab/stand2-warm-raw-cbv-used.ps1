param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$ExeSha256,
    [Parameter(Mandatory)][string]$SourceRun,
    [Parameter(Mandatory)][string]$QueueScript,
    [switch]$PrimeUsed
)
$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $SourceRun).Path
$root = Split-Path -Parent $source
$baseline = Get-Content -LiteralPath (Join-Path $source 'result.json') -Raw | ConvertFrom-Json
$envPath = Join-Path $source 'env.json'
if ((Get-FileHash -LiteralPath $envPath).Hash -ne $baseline.effective_profile_sha256) {
    throw 'The verified native profile changed'
}
$bin = (Resolve-Path -LiteralPath $Executable).Path
$sha = (Get-FileHash -LiteralPath $bin).Hash
if ($sha -ne $ExeSha256) { throw 'The selected executable differs from the build record' }
$profile = Get-Content -LiteralPath $envPath -Raw | ConvertFrom-Json
if ($profile.VICTORY_FIDELITYFX_FRAMEGEN -ne '0' -or
    $profile.PSObject.Properties['VICTORY_SKIP_PIPELINES']) { throw 'Unexpected native profile' }
$runName = 'bench-raw-cbv-warm-' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ') + '-' + $PID
$run = Join-Path $root $runName
$cache = Join-Path $run 'cache'
$book = Join-Path $cache 'pipelines'
$guard = $null
$status = [ordered]@{
    status='starting'; cache=$cache; source=$source; exe_path=$bin; exe_sha256=$sha
    source_files=[ordered]@{}; steps=[ordered]@{}; fingerprint=$null; effective_profile_sha256=$null; failure=$null
}
function Save-Status {
    $status | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $run 'result.json') -Encoding UTF8
}
function Get-UsedCoverage([string]$Fingerprint) {
    $early = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($key in Get-Content -LiteralPath (Join-Path $book 'early-pipelines.txt')) {
        if ($key -cmatch '^[0-9a-f]{32}$') { $null = $early.Add($key) }
    }
    $done = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $donePath = Join-Path $book 'warm-done.txt'
    if (Test-Path -LiteralPath $donePath) {
        foreach ($line in Get-Content -LiteralPath $donePath) {
            $parts = $line -csplit ' ', 2
            if ($parts.Length -eq 2 -and $parts[0] -ceq $Fingerprint -and $early.Contains($parts[1])) {
                $null = $done.Add($parts[1])
            }
        }
    }
    $bad = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    if ($env:VICTORY_WARM_BAD -ne '0') {
        foreach ($line in Get-Content -LiteralPath (Join-Path $book 'warm-bad.txt')) {
            $trimmed = $line.TrimStart()
            if (!$trimmed -or $trimmed.StartsWith('#')) { continue }
            $parts = $trimmed -csplit '\s+', 3
            $key = $parts[0]
            if ($parts.Length -ge 2 -and $parts[1] -cmatch '^fp=([0-9a-fA-F]{16})$') {
                if ($Matches[1] -cne $Fingerprint) { continue }
            } elseif ($parts.Length -ge 2 -and $parts[0] -cmatch '^[0-9a-fA-F]{16}$' -and
                      $parts[1] -cmatch '^[0-9a-fA-F]{32}$') {
                if ($parts[0] -cne $Fingerprint) { continue }
                $key = $parts[1]
            }
            if ($early.Contains($key)) { $null = $bad.Add($key) }
        }
    }
    return @{ used=$early.Count; done=$done.Count; bad=$bad.Count }
}
function Invoke-Warm([string]$Label, [string[]]$Arguments) {
    $stdout = Join-Path $run ($Label + '.stdout.log')
    $stderr = Join-Path $run ($Label + '.stderr.log')
    $status.status = $Label
    Save-Status
    $job = Start-Process -FilePath $bin -ArgumentList $Arguments -WorkingDirectory $run `
        -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $null = $job.Handle
    $job.WaitForExit()
    $summary = @(Select-String -LiteralPath $stdout -Pattern 'pipelines known|have no host pipeline' |
        ForEach-Object Line)
    $status.steps[$Label] = [ordered]@{ exit_code=$job.ExitCode; summary=$summary }
    Save-Status
    if ($job.ExitCode -ne 0 -or $summary.Count -ne 2) { throw "Incomplete warm step $Label" }
    $selection = [regex]::Match($summary[0], '^(\d+) pipelines known, (\d+) made before \(([^)]+)\), (\d+) bad; (\d+) to make')
    $completion = [regex]::Match($summary[1], '(\d+) have no host pipeline, (\d+) ended their process')
    if (!$selection.Success -or !$completion.Success) { throw "Unrecognized warm summary $Label" }
    $reported = $selection.Groups[3].Value
    if ($status.fingerprint -and $reported -ne $status.fingerprint) { throw "Pipeline fingerprint changed at $Label" }
    $status.fingerprint = $reported
    $known = [int]$selection.Groups[1].Value
    $madeBefore = [int]$selection.Groups[2].Value
    $bad = [int]$selection.Groups[4].Value
    $pending = [int]$selection.Groups[5].Value
    $refused = [int]$completion.Groups[1].Value
    $crashed = [int]$completion.Groups[2].Value
    $status.steps[$Label].pending = $pending
    $coverage = Get-UsedCoverage $reported
    $status.steps[$Label].bad_global = $bad
    $status.steps[$Label].used = $coverage.used
    $status.steps[$Label].used_done = $coverage.done
    $status.steps[$Label].bad = $coverage.bad
    $status.steps[$Label].made_before = $madeBefore
    $status.steps[$Label].refused = $refused
    $status.steps[$Label].crashed = $crashed
    Save-Status
    if (!$known -or !$coverage.used -or $coverage.bad -or $refused -or $crashed -or
        ($Label -like '*control*' -and ($pending -or $coverage.done -ne $coverage.used))) {
        throw "Warm step $Label did not establish a complete, usable raw cache"
    }
}
New-Item -ItemType Directory -Path $book | Out-Null
Set-Content -LiteralPath (Join-Path $root 'bench-raw-cbv-warm.latest.txt') -Value $run -Encoding ASCII
try {
    . (Resolve-Path -LiteralPath $QueueScript).Path
    $guard = Enter-GpuQueue 'offline-warm-raw-cbv'
    $busyNames = @('victory','RAZDA4A_XEN','cargo','rustc',[IO.Path]::GetFileNameWithoutExtension($bin))
    if (Get-Process -Name $busyNames -ErrorAction SilentlyContinue) { throw 'The stand already has a runtime or build process' }
    foreach ($name in 'known-shaders.bin','known-pipelines.bin','early-pipelines.txt','warm-bad.txt') {
        $path = Join-Path $source ('cache\pipelines\' + $name)
        $destination = Join-Path $book $name
        $expected = (Get-FileHash -LiteralPath $path).Hash
        Copy-Item -LiteralPath $path -Destination $destination
        if ((Get-FileHash -LiteralPath $destination).Hash -ne $expected) {
            throw "Input cache book changed: $name"
        }
        $status.source_files[$name] = $expected
    }
    $settings = [ordered]@{}
    foreach ($property in $profile.PSObject.Properties) {
        $settings[$property.Name] = [string]$property.Value
    }
    foreach ($name in 'VICTORY_FRAME_CSV','VICTORY_FRAME_TIMES_FILE','VICTORY_AB','VICTORY_FILE_PHYSICAL_DIR') {
        $settings.Remove($name)
    }
    $settings.VICTORY_CACHE_DIR = $cache
    $settings.VICTORY_DATA_DIR = Join-Path $run 'data'
    $settings.VICTORY_PORT_CONSTANTS = '1'
    $settings.VICTORY_PORT_CBV = '1'
    $settings.VICTORY_PORT_CBV_SHADOW = '0'
    $settings.VICTORY_PORT_CBV_PLACE = '0'
    $settings.VICTORY_STAGE3_INPLACE_TABLES = '1'
    $settings.VICTORY_STAGE3_DIRECT_CBV = '0'
    $settings.VICTORY_DSTORAGE_STAGING_MB = '0'
    $settings.VICTORY_PHASE2_PROFILE = '1'
    Get-ChildItem Env: | Where-Object { $_.Name -like 'VICTORY_*' } | ForEach-Object {
        Remove-Item -LiteralPath ('Env:\' + $_.Name)
    }
    foreach ($entry in $settings.GetEnumerator()) { Set-Item -LiteralPath ('Env:\' + $entry.Key) -Value $entry.Value }
    $effective = Join-Path $run 'env.json'
    $settings | ConvertTo-Json | Set-Content -LiteralPath $effective -Encoding UTF8
    $status.effective_profile_sha256 = (Get-FileHash -LiteralPath $effective).Hash
    Invoke-Warm 'raw-used-probe' @('warm','--used','--limit','0','--jobs','1')
    if ($PrimeUsed) {
        Invoke-Warm 'raw-used-prime' @('warm','--used','--jobs','4')
        Invoke-Warm 'raw-used-control-off' @('warm','--used','--jobs','1')
        try {
            $env:VICTORY_PORT_CBV_PLACE = '1'
            Invoke-Warm 'raw-used-control-on' @('warm','--used','--jobs','1')
        } finally {
            $env:VICTORY_PORT_CBV_PLACE = '0'
        }
        $status.status = 'complete'
    } else {
        $status.status = 'probe-only'
    }
} catch {
    $status.status = 'failed'
    $status.failure = $_.Exception.ToString()
    throw
} finally {
    try { Save-Status } finally { if ($guard) { Exit-GpuQueue $guard 'offline-warm-raw-cbv' } }
}
Write-Output (Join-Path $run 'result.json')
