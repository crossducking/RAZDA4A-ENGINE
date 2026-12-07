param(
    [Parameter(Mandatory)][string]$QaRoot,
    [Parameter(Mandatory)][string]$Work,
    [Parameter(Mandatory)][string]$Lock,
    [Parameter(Mandatory)][string]$Target,
    [Parameter(Mandatory)][string]$Tools,
    [Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]{1,32}$')][string]$Tag,
    [ValidatePattern('^[a-zA-Z0-9_-]{1,32}$')][string]$Build='build01',
    [ValidateRange(1,50)][int]$Rounds=1,
    [ValidateRange(1,8)][int]$Threads=4,
    [switch]$Compile,[switch]$Trace,[switch]$Reverse,[switch]$Workers,[switch]$Late
)
$ErrorActionPreference='Stop'
if($Workers -and $Late){throw 'Choose one subset'}
$c=$QaRoot
$q=Join-Path $c 'qa-control\profile-gate\profile-queue.ps1'
$z=$Work
$l=$Lock
if($z -notmatch '^D:\\' -or $c -notmatch '^C:\\' -or $z -eq $c){throw 'isolated D workspace and C sources required'}
. $q
$busy=@($GpuProcessNames)+@('fold-pass','bary-pass','pass-trace','cargo','rustc','dotnet','wpr','hw01','hw04','runner','larp','scarletmaster','link','cl')
foreach ($scope in 'User','Machine','Process') {
    $v=[Environment]::GetEnvironmentVariable('VICTORY_HEAVY_LOCK',$scope)
    if ($v -and $v -ne $l) {throw 'Other lock configured'}
}
foreach($p in $z,$target,$tools,"$c\victory",$l,$env:TEMP,$env:TMP,$env:USERPROFILE,(Get-Command python.exe).Source){Assert-ProfilePath $p}
if(Get-Process -Name $busy -EA SilentlyContinue){throw 'stand occupied'}
$guard=[IO.FileStream]::new($l,[IO.FileMode]::CreateNew,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None,4096,[IO.FileOptions]::DeleteOnClose)
try{
    $mu=Enter-GpuQueue 'HW04' 6>$null
    try{
        if(Get-Process -Name $busy -EA SilentlyContinue){throw 'busy'}
        if($Compile){
            # Only the isolated copy gets the test module and registration shim.
            if(Test-Path $z){throw 'new dedicated workspace required'}
            $src="$c\victory"
            if(Get-ChildItem $src -Recurse -Force -Attributes ReparsePoint|select -first 1){throw 'reparse'}
            $null=mkdir $z
            Copy-Item -LiteralPath $src -Recurse -Destination "$z\victory"
            $payload=[IO.File]::ReadAllText("$PSScriptRoot\hw04.rs")
            $exeDir="$z\victory\crates\victory-gpu\src"; $dest="$exeDir\host\hw04.rs"
            foreach($p in $dest,$target,$tools,"$HOME\.cargo","$HOME\.rustup"){Assert-ProfilePath $p}
            $utf=New-Object System.Text.UTF8Encoding($false)
            [IO.File]::WriteAllText($dest,$payload,$utf)
            foreach($name in 'shadow.rs','host\send.rs') {
                $pristine="$c\victory\crates\victory-gpu\src\$name"
                $add=if($name -eq 'shadow.rs'){'#[cfg(test)] pub(crate) fn hw04_register(s: &Arc<Shadow>){register_carded(s)}'}else{'#[cfg(test)] mod hw04 {include!("hw04.rs");}'}
                [IO.File]::WriteAllText("$exeDir\$name",[IO.File]::ReadAllText($pristine)+[environment]::NewLine+$add+[environment]::NewLine,$utf)
            }
            . $tools
            if($env:CARGO_BUILD_BUILD_DIR){throw 'custom build'}
            $env:CARGO_TARGET_DIR=$target
            $env:CARGO_BUILD_TARGET=$null
            $env:CARGO_BUILD_JOBS='4'
            $env:CARGO_NET_OFFLINE='true'
            foreach($p in $env:CARGO_HOME,$env:RUSTUP_HOME){if($p){Assert-ProfilePath $p}}
            foreach($cmd in 'cargo.exe','rustc.exe','link.exe'){Assert-ProfilePath (Get-Command $cmd -CommandType Application|select -First 1).Source}
            if(!(rustc -vV|select-string 'host: x86_64-pc-windows-msvc')){throw 'wrong target'}
            if(Get-ChildItem $target -Recurse -Force -Attributes ReparsePoint|select -First 1){throw 'reparse point'}
            $run=Join-Path $z $Tag
            $null=mkdir $run;$env:TMP=$run;$env:TEMP=$run;cd "$z\victory"
            $env:VSCMD_SKIP_SENDTELEMETRY='1'
            $p=Start-Process 'cargo.exe' -ArgumentList 'test --offline --locked --profile diag -p victory-gpu --features diagnostics --lib --no-run --message-format=json' -NoNewWindow -PassThru -RedirectStandardOutput "$run\cargo.jsonl" -RedirectStandardError "$run\stderr.txt"
            $handle=$p.Handle
            $p.WaitForExit()
            (gc "$run\stderr.txt" -Tail 5)
            if($p.ExitCode -or !(gc "$run\cargo.jsonl" -Tail 1|ConvertFrom-Json).success){gc "$run\cargo.jsonl"|?{$_ -match '"level":"error"'}|%{($_|ConvertFrom-Json).message.rendered}|select -first 4;throw 'build failed'}
            $exe=gc "$run\cargo.jsonl" |?{$_ -match '"executable":"'}|%{($_|ConvertFrom-Json).executable}|?{$_ -match 'victory_gpu-.*exe$'}|select -last 1
            Assert-ProfilePath $exe
            $sdk="$c\package01\D3D12"
            Assert-ProfilePath $sdk
            if(ls $sdk -Recurse -Attributes ReparsePoint){throw 'reparse'}
            Copy-Item -LiteralPath $sdk -Destination "$z\D3D12" -Recurse
            Assert-ProfilePath "$z\D3D12\D3D12Core.dll"
            if((Get-FileHash "$z\D3D12\D3D12Core.dll").Hash -ne (Get-FileHash "$target\diag\D3D12\D3D12Core.dll").Hash){throw 'SDK mismatch'}
            Copy-Item -LiteralPath $exe "$run\hw04.exe"
            (Get-FileHash "$run\hw04.exe").Hash
            & "$run\hw04.exe" --list |? {$_ -match 'hw04'}

        }else{
            # Run in a fresh process so static worker pools use the requested size.
            $traceEnabled=[bool]$Trace; $mode=if($Workers){'workers'}elseif($Late){'late'}else{'all'}
            $run="$z\$tag";$exe="$z\$build\hw04.exe";$source="$c\hw04-input-$tag"
            $pf="$c\cpu03.wprp"; $wpr=(Get-Command wpr.exe).Source;$dot=(Get-Command dotnet.exe).Source;$extract="$c\smoke02\Extract.dll"
            foreach($p in $source,$exe,$run,$pf,$wpr,$dot,$extract){Assert-ProfilePath $p}
            if(!(Test-Path -LiteralPath $exe) -or (Test-Path $source) -or (Test-Path $run)){throw 'path check'}
            if((Get-PSDrive C).Free -lt 4GB -or (Get-PSDrive D).Free -lt 12GB){throw 'space'}
            $null=mkdir $source
            $null=mkdir $run
            $null=mkdir "$run\tmp"
            $env:TMP="$run\tmp"
            $env:TEMP=$env:TMP
            $env:HW04_SOURCE=$source
            $env:HW04_OUT="$run\samples.csv"
            $env:HW04_ROUNDS=[string]$Rounds
            $env:HW04_ORDER=$(if($Reverse){'reverse'}else{'forward'})
            $env:HW04_SET=$mode
            $env:VICTORY_PORT_GUARD='1'
            $env:VICTORY_RELAY='2'
            $env:VICTORY_RELAY_COPY='1'
            $env:VICTORY_CLOSED_PLAN='1'
            $env:VICTORY_WIDE_SPIN='0'
            $env:VICTORY_SEND_BAR='0'
            $env:VICTORY_LAND_THREADS='2'
            $env:VICTORY_WAIT_RESIDENT='textures'
            $env:VICTORY_UNDER_THREADS=[string]$Threads
            $env:VICTORY_SUBMIT_PROBE='0'
            $instance='HW04'+[DateTime]::UtcNow.Ticks
            $ids=[Collections.Generic.HashSet[int]]::new()
            cd $run
            if($traceEnabled){
                & $wpr -start "$pf!Cpu03.light" -filemode -recordtempto "$run\tmp" -instancename $instance *> "$run\start.txt"
                if($LASTEXITCODE){throw 'WPR failed'}
            }
            try{
                $p=Start-Process $exe -ArgumentList 'replay_hw04 --ignored --nocapture --test-threads=1' -WorkingDirectory $run -PassThru -NoNewWindow -RedirectStandardOutput "$run\stdout.txt" -RedirectStandardError "$run\stderr.txt"
                $handle=$p.Handle
                while(!$p.HasExited){
                    $p.Refresh()
                    foreach($t in $p.Threads){$null=$ids.Add($t.Id)}
                    $null=$p.WaitForExit(100)
                }
                $p.WaitForExit()
            }finally{
                if($traceEnabled){
                    & $wpr -stop "$run\schedule.etl" -skipPdbGen -instancename $instance *> "$run\stop.txt"
                    if($LASTEXITCODE){throw 'WPR stop failed'}
                }
            }
            gc "$run\stdout.txt" -Tail 8;gc "$run\stderr.txt" -Tail 12
            if(($null -ne $p.ExitCode -and $p.ExitCode -ne 0) -or !(Test-Path $env:HW04_OUT) -or (gc "$run\stdout.txt" -Raw) -notmatch 'test result: ok. 1 passed'){throw "exit $($p.ExitCode)"}
            $rows=Import-Csv $env:HW04_OUT
            if($rows.Count -ne ((1+[int]$env:HW04_ROUNDS)*$(if($mode -eq 'all'){24}else{4}))){throw 'incomplete run'}
            'rows='+$rows.Count+' exe='+(Get-FileHash $exe).Hash
            if($traceEnabled){
                $null=$ids.Add([int]$rows[0].tid)
                $ids|Set-Content "$run\ids.txt" -Encoding ASCII
                $env:DOTNET_CLI_TELEMETRY_OPTOUT='1'
                $env:DOTNET_CLI_HOME="$run\tmp"
                & $dot $extract "$run\schedule.etl" "$run\ids.txt" "$run\schedule.csv"|Tee-Object -FilePath "$run\extract.txt"
                if($LASTEXITCODE){throw 'extract failed'}
            }
            if(!(ls $source -Force)){[IO.Directory]::Delete($source)}

        }
    } finally {Exit-GpuQueue $mu 'HW04' 6>$null}
}finally{$guard.Dispose()}
