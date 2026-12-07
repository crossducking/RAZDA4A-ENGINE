param(
    [Parameter(Mandatory)][string]$Qa,
    [Parameter(Mandatory)][string]$Tools,
    [Parameter(Mandatory)][string]$Texture,
    [Parameter(Mandatory)][string]$Deps,
    [Parameter(Mandatory)][string]$Lock,
    [Parameter(Mandatory)][string]$Tag,
    [switch]$Reverse,
    [switch]$Quick,
    [ValidateSet('local','bridge','regions')][string]$Memory
)
$ErrorActionPreference='Stop'
if ($Tag -notmatch '^[a-zA-Z0-9_-]{1,32}$') { throw 'Bad tag' }
if ($Memory -and $Quick) { throw 'Select Quick or Memory' }
. "$Qa\profile-gate\profile-queue.ps1"
foreach ($scope in 'User','Machine','Process') {
    $v=[Environment]::GetEnvironmentVariable('VICTORY_HEAVY_LOCK',$scope)
    if ($v -and $v -ne $Lock) {throw 'Other lock configured'}
}
$out=Join-Path $PSScriptRoot $Tag
foreach ($p in $Qa,$Tools,$Texture,$Deps,$Lock,$out,$env:TEMP,$env:TMP,$env:USERPROFILE) { Assert-ProfilePath $p }
$busy=@($GpuProcessNames)+@('fold-pass','bary-pass','pass-trace','dotnet','link','cl','wpr','hw01')
function Idle {if(Get-Process -Name $busy -EA SilentlyContinue){throw 'CPU/GPU stand occupied'}}
Idle
$guard=[IO.FileStream]::new($Lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None,4096,[IO.FileOptions]::DeleteOnClose)
try {
    $mutex=Enter-GpuQueue 'HW01'
    try {
        Idle
        $null=New-Item -ItemType Directory -Path $out
        Push-Location $out
        try {
            $env:TEMP=$out
            $env:TMP=$out
            . $Tools
            foreach($name in 'cl.exe','rustc.exe','link.exe'){Assert-ProfilePath (Get-Command $name).Source}
            Copy-Item -LiteralPath $Texture -Destination texture.rs
            Copy-Item -LiteralPath ..\layout.rs, ..\hw01.cpp, ..\host.h, ..\memory.h, ..\verify.py -Destination .
            $z=@(Get-ChildItem -LiteralPath $Deps -Filter 'libzlib_rs-*.rlib')
            if ($z.Count -ne 1) {throw 'Expected one matching zlib_rs rlib from the test build'}
            $lib=$z[0].FullName
            Assert-ProfilePath $lib
            Get-FileHash texture.rs,layout.rs,hw01.cpp,host.h,memory.h,verify.py, ..\run.ps1,$lib | ForEach-Object { $_.Hash+' '+(Split-Path $_.Path -Leaf) } | Set-Content hashes.txt
            & rustc.exe --edition 2024 --crate-type cdylib -C opt-level=3 -C panic=abort -L "dependency=$Deps" --extern "zlib_rs=$lib" layout.rs
            if($LASTEXITCODE){throw 'rustc failed'}
            & cl.exe /nologo /std:c++17 /EHsc /O2 /MD hw01.cpp layout.dll.lib d3d12.lib d3dcompiler.lib dxgi.lib user32.lib /Fehw01.exe
            if($LASTEXITCODE){throw 'cl failed'}
            Idle
            $mode=if($Reverse){'reverse'}else{'forward'}
            $t=[Diagnostics.Stopwatch]::StartNew()
            $suite=if($Memory){$Memory}elseif($Quick){'quick'}else{'full'}
            try {
                if($suite -eq 'full'){
                    & python.exe -B verify.py fixture
                    if($LASTEXITCODE){throw 'fixture generation failed'}
                }
                & .\hw01.exe $mode $suite | Tee-Object -FilePath device.txt
                if($LASTEXITCODE){throw "benchmark failed $LASTEXITCODE"}
                & python.exe -B verify.py $suite
                if($LASTEXITCODE){throw 'invalid measurements'}
            } finally {
                Remove-Item -LiteralPath .\4194304.z,.\16777216.z -ErrorAction SilentlyContinue
            }
            $msg="done $Tag $($t.Elapsed.TotalSeconds) sec"
            $msg | Set-Content -Encoding ascii complete.txt
            Write-Output $msg
        } finally { Pop-Location }
    } finally { Exit-GpuQueue $mutex 'HW01' }
} finally { $guard.Dispose() }
