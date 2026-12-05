param(
    [Parameter(Mandatory)][string]$PlaceOff,
    [Parameter(Mandatory)][string]$PlaceOn
)
$ErrorActionPreference = 'Stop'
$fixed = [ordered]@{
    VICTORY_FIDELITYFX_FRAMEGEN = '0'
    VICTORY_PHASE2_PROFILE = '1'
    VICTORY_PORT_CONSTANTS = '1'
    VICTORY_PORT_CBV = '1'
    VICTORY_PORT_CBV_SHADOW = '0'
    VICTORY_STAGE3_INPLACE_TABLES = '1'
    VICTORY_STAGE3_DIRECT_CBV = '0'
    VICTORY_DSTORAGE_STAGING_MB = '0'
}
$runPaths = @(
    'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_FILE_PHYSICAL_DIR',
    'VICTORY_FRAME_CSV', 'VICTORY_FRAME_TIMES_FILE'
)

function Read-Arm([string]$Path, [string]$Place) {
    $result = Get-Content -LiteralPath (Join-Path $Path 'result.json') -Raw | ConvertFrom-Json
    if ($result.status -ne 'complete' -or $result.exit_code -ne 0) {
        throw "$Path did not complete the route and ordinary exit"
    }
    $envFile = Join-Path $Path 'env.json'
    if ((Get-FileHash -LiteralPath $envFile).Hash -ne $result.effective_profile_sha256) {
        throw "$Path env.json differs from its effective profile hash"
    }
    $profile = Get-Content -LiteralPath $envFile -Raw | ConvertFrom-Json
    if ($profile.VICTORY_PORT_CBV_PLACE -cne $Place -or
        $profile.PSObject.Properties['VICTORY_AB'] -or
        $profile.PSObject.Properties['VICTORY_SKIP_PIPELINES']) {
        throw "$Path has an unexpected PLACE value, live toggle, or pipeline exclusion"
    }
    foreach ($key in $fixed.Keys) {
        if ($profile.$key -cne $fixed[$key]) { throw "$Path has an unexpected value for $key" }
    }
    $settings = [ordered]@{}
    foreach ($property in $profile.PSObject.Properties) {
        if ($property.Name -notin $runPaths -and $property.Name -ne 'VICTORY_PORT_CBV_PLACE') {
            $settings[$property.Name] = $property.Value
        }
    }
    $log = Join-Path $Path 'runtime.log'
    $funnel = @(Select-String -LiteralPath $log -SimpleMatch 'PHASE2_CBV:').Count
    $fills = @(Select-String -LiteralPath $log -SimpleMatch 'PHASE2_CBV_SLOT_FILLS:').Count
    if (!$funnel -or !$fills) { throw "$Path lacks CBV funnel or slot-fill telemetry" }
    return @{ result=$result; settings=$settings; funnel=$funnel; fills=$fills }
}

$off = Read-Arm $PlaceOff '0'
$on = Read-Arm $PlaceOn '1'
if ($off.settings.Count -ne $on.settings.Count) { throw 'A/B profiles differ outside PLACE and run-specific paths' }
foreach ($key in $off.settings.Keys) {
    if (!$on.settings.Contains($key) -or $off.settings[$key] -cne $on.settings[$key]) {
        throw "A/B settings differ for $key"
    }
}
foreach ($key in 'exe_sha256', 'save_inventory_sha256', 'route_sha256', 'warm_result_sha256', 'warm_fingerprint') {
    if (!$off.result.$key -or $off.result.$key -ne $on.result.$key) { throw "A/B $key mismatch" }
}
if ($off.result.warm_quarantined_pipeline -cne $on.result.warm_quarantined_pipeline) {
    throw 'A/B applied different pipeline quarantines'
}
$offBooks = @($off.result.cache_books.PSObject.Properties)
$onBooks = @($on.result.cache_books.PSObject.Properties)
if (!$offBooks.Count -or $offBooks.Count -ne $onBooks.Count) { throw 'A/B cache book count mismatch' }
foreach ($book in $offBooks) {
    $peer = $on.result.cache_books.PSObject.Properties[$book.Name]
    if (!$peer -or !$book.Value -or $book.Value -ne $peer.Value) { throw "A/B cache book mismatch for $($book.Name)" }
}
"Verified A/B inputs. CBV telemetry rows, funnel/slot fills: off $($off.funnel)/$($off.fills), on $($on.funnel)/$($on.fills)."
