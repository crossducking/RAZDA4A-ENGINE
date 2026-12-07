"""Extend the isolated HW-04 runner with the HW-06 Victory source overlay."""
from pathlib import Path

here = Path(__file__).resolve().parent
base = here.parent / 'hw04'


def replace(src, before, after):
    if src.count(before) != 1:
        raise ValueError(f'Unexpected HW-04 version at {before}')
    return src.replace(before, after)


src = (base / 'hw04.rs').read_text(encoding='utf8')
src = replace(src, '        "dense" =>', '        "small" => vec![(0, 65536)],\n        "dense" =>')
src = replace(src, '    let late = mode == "late";', '''    assert_eq!(mode, "all");
    let late = false;''')
src = replace(src, 't_again_end,resent{}', 't_again_end,resent,samples,missing,hinted,burst{}')
src = src[:src.index('    let mut cases = Vec::new();')] + '''    let mut cases = vec![
        (true, "dense", "hot"), (true, "dense", "soft"), (true, "dense", "mixed"),
        (true, "dense", "cold"), (true, "split", "cold"), (true, "small", "cold"),
    ];
''' + src[src.index('    if reverse {'):]
src = replace(src, '            if late {\n                for (i, page)', '            {\n                for (i, page)')
src = replace(src, 'matches!(kind, "hot" | "soft")', 'matches!(kind, "hot" | "soft" | "mixed")')
src = replace(src, 'for i in (0..BYTES).step_by(4096) {', '''let hot = if kind == "mixed" { BYTES / 2 } else { BYTES };
                for i in (0..hot).step_by(4096) {''')
src = replace(src, '            let sent = own.used;', '''            let decision = super::cold::LAST.get();
            let sent = own.used;''')
src = replace(src, '{resent}{extra}', '{resent},{},{},{},{}{extra}')
src = replace(src, 'if direct{"direct"}else{"staged"}).unwrap();',
              'if direct{"direct"}else{"staged"},decision.samples,decision.missing,decision.hinted,u8::from(decision.parallel)).unwrap();')
(here / 'hw04.rs').write_text(src, encoding='utf8')

runner = (base / 'run.ps1').read_text(encoding='utf8')
runner = replace(runner, r'$pristine="$c\victory\crates\victory-gpu\src\$name"', r'$pristine="$exeDir\$name"')
runner = replace(runner, '            $utf=New-Object', r'''            $null=mkdir "$exeDir\host\send"
            foreach($name in 'land.rs','host\send.rs','host\send\cold.rs'){
                $new=Join-Path $PSScriptRoot $name
                Assert-ProfilePath $new
                Copy-Item -LiteralPath $new -Destination "$exeDir\$name" -Force
                if((Get-FileHash "$exeDir\$name").Hash -ne (Get-FileHash $new).Hash){throw 'overlay failed'}
            }
            $utf=New-Object''')
runner = replace(runner, "$(if($mode -eq 'all'){24}else{4})", "6")
(here / 'run.ps1').write_text(runner, encoding='utf8')
