# Run after prepare.py and compilation. Each child owns both QA locks.
param(
    [Parameter(Mandatory)][string]$QaRoot,
    [Parameter(Mandatory)][string]$Work,
    [Parameter(Mandatory)][string]$Lock,
    [Parameter(Mandatory)][string]$Target,
    [Parameter(Mandatory)][string]$Tools,
    [ValidateRange(1,50)][int]$Rounds=12
)
$ErrorActionPreference='Stop'
$oldHint=$env:VICTORY_DIRECT_PREFETCH
$oldBurst=$env:VICTORY_DIRECT_BURST
$runner=Join-Path $PSScriptRoot 'run.ps1'
try {
    foreach($tag in 'A1','P1','B1','X1','X2','B2','P2','A2') {
        $env:VICTORY_DIRECT_PREFETCH=[int]($tag.Substring(0,1) -in 'P','X')
        $env:VICTORY_DIRECT_BURST=[int]($tag.Substring(0,1) -in 'B','X')
        $direction=@(if($tag.EndsWith('2')){'-Reverse'})
        $log = & powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $runner -QaRoot $QaRoot -Work $Work -Lock $Lock -Target $Target -Tools $Tools -Tag $tag -Rounds $Rounds -Threads 4 @direction
        if($LASTEXITCODE -or !($log -match 'test result: ok. 1 passed')) {
            $log | Select-Object -Last 8
            throw "Replay failed in $tag"
        }
        "$tag " + ($log | Where-Object {$_ -match '^rows='})
    }
} finally {
    $env:VICTORY_DIRECT_PREFETCH=$oldHint
    $env:VICTORY_DIRECT_BURST=$oldBurst
}
