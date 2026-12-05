param(
    [Parameter(Mandatory)][string]$PrimeResult,
    [Parameter(Mandatory)][string]$QueueScript
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$key = '0629334fc89d66f8cd24f4f5d4b88871'
$resultPath = (Resolve-Path -LiteralPath $PrimeResult).Path
$run = Split-Path -Parent $resultPath
$qualified = Join-Path $run 'qualified-result.json'
if (Test-Path -LiteralPath $qualified) { throw 'A qualifying result already exists' }
$existing = Get-Content -LiteralPath $resultPath -Raw | ConvertFrom-Json
$prime = $existing.steps.'raw-used-prime'
if ($existing.status -ne 'failed' -or
    $existing.fingerprint -notmatch '^[0-9a-f]{16}$' -or
    $existing.cache -ne (Join-Path $run 'cache') -or
    $prime.exit_code -ne 0 -or $prime.used -ne 5049 -or $prime.used_done -ne 5048 -or
    $prime.bad -ne 1 -or $prime.refused -ne 0 -or $prime.crashed -ne 1) {
    throw 'The completed prime differs from the expected single known failure'
}
$envFile = Join-Path $run 'env.json'
if ((Get-FileHash -LiteralPath $envFile).Hash -ne $existing.effective_profile_sha256 -or
    (Get-FileHash -LiteralPath $existing.exe_path).Hash -ne $existing.exe_sha256) {
    throw 'The prime environment or executable changed'
}
$envProfile = Get-Content -LiteralPath $envFile -Raw | ConvertFrom-Json
if ($envProfile.VICTORY_PORT_CBV -ne '1' -or $envProfile.VICTORY_PORT_CBV_PLACE -ne '0' -or
    $envProfile.VICTORY_DSTORAGE_STAGING_MB -ne '0' -or $envProfile.VICTORY_WARM_BAD -eq '0') {
    throw 'Expected the raw-off/on placement profile with quarantine and title-sized DirectStorage'
}
$book = Join-Path $existing.cache 'pipelines'
$guard = $null
$status = [ordered]@{}
foreach ($property in $existing.PSObject.Properties) { $status[$property.Name] = $property.Value }
$status.status = 'initializing'
$status.prime_result = $resultPath
$status.prime_result_sha256 = (Get-FileHash -LiteralPath $resultPath).Hash
$status.quarantined_key = $key
$status.failure = $null
$status.steps = [ordered]@{}
foreach ($property in $existing.steps.PSObject.Properties) {
    $status.steps[$property.Name] = $property.Value
}
function Save-Qualification {
    $status | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath $qualified -Encoding UTF8
}
function Verify-Used {
    $used = @(Get-Content -LiteralPath (Join-Path $book 'early-pipelines.txt') |
        Where-Object { $_ -cmatch '^[0-9a-f]{32}$' } | Sort-Object -Unique)
    $done = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($line in Get-Content -LiteralPath (Join-Path $book 'warm-done.txt')) {
        $parts = $line -csplit ' ', 2
        if ($parts.Length -eq 2 -and $parts[0] -ceq $existing.fingerprint) { $null = $done.Add($parts[1]) }
    }
    $missing = @($used | Where-Object { !$done.Contains($_) })
    $badPattern = '^' + $key + ' fp=' + $existing.fingerprint + '( |$)'
    if ($used.Count -ne 5049 -or $missing.Count -ne 1 -or $missing[0] -cne $key -or
        !(Select-String -Quiet -LiteralPath (Join-Path $book 'warm-bad.txt') -CaseSensitive -Pattern $badPattern)) {
        throw 'The stable used coverage or known quarantine differs from the approved key'
    }
}
function Invoke-Control([string]$Label, [string]$Place) {
    $env:VICTORY_PORT_CBV_PLACE = $Place
    $stdout = Join-Path $run "$Label.stdout.log"
    $stderr = Join-Path $run "$Label.stderr.log"
    $proc = Start-Process -FilePath $existing.exe_path -ArgumentList @('warm','--used','--jobs','1') `
        -WorkingDirectory $run -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $null = $proc.Handle
    $proc.WaitForExit()
    $summary = @(Select-String -LiteralPath $stdout -Pattern 'pipelines known|have no host pipeline' | ForEach-Object Line)
    $headerPattern = '5048 made before \(' + $existing.fingerprint + '\), \d+ bad; 0 to make,'
    if ($proc.ExitCode -ne 0 -or $summary.Count -ne 2 -or
        $summary[0] -cnotmatch $headerPattern -or $summary[1] -cnotmatch '\(0 have no host pipeline, 0 ended their process\)') {
        throw "The $Label control disagreed with the warmed fingerprint or attempted compilation"
    }
    Verify-Used
    $status.steps[$Label] = [ordered]@{
        exit_code=$proc.ExitCode; summary=$summary; pending=0; used=5049; used_done=5048
        bad=1; refused=0; crashed=0; made_before=5048
    }
    Save-Qualification
}

. (Resolve-Path -LiteralPath $QueueScript).Path
try {
    $guard = Enter-GpuQueue 'offline-cbv-quarantine-controls'
    if (Get-Process -Name victory,cargo,rustc -ErrorAction SilentlyContinue) { throw 'The stand already has a runtime or build process' }
    foreach ($name in 'known-shaders.bin','known-pipelines.bin','early-pipelines.txt') {
        if ((Get-FileHash -LiteralPath (Join-Path $book $name)).Hash -ne $existing.source_files.PSObject.Properties[$name].Value) {
            throw "Input cache book changed: $name"
        }
    }
    Verify-Used
    Get-ChildItem Env: | Where-Object Name -Like 'VICTORY_*' | ForEach-Object {
        Remove-Item -LiteralPath ('Env:\' + $_.Name)
    }
    foreach ($property in $envProfile.PSObject.Properties) {
        Set-Item -LiteralPath ('Env:\' + $property.Name) -Value ([string]$property.Value)
    }
    Invoke-Control 'raw-used-control-off' '0'
    Invoke-Control 'raw-used-control-on' '1'
    $status.status = 'known-quarantine-verified'
} catch {
    $status.status = 'failed'
    $status.failure = $_.Exception.ToString()
    throw
} finally {
    try { Save-Qualification } finally { if ($guard) { Exit-GpuQueue $guard 'offline-cbv-quarantine-controls' } }
}
Write-Output $qualified
