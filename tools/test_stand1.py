"""Check the Windows test selection against Rust source, without executing it."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
PLAN = (ROOT / "tools/stand1-memory.ps1").read_text(encoding="utf-8")


class Selection(unittest.TestCase):
    def test_exact_names_resolve_to_tests(self):
        groups = re.findall(r"'(victory-\w+)' = @\((.*?)\n    \)", PLAN, re.S)
        suites = {pkg: re.findall(r"'([\w:]+)'", body) for pkg, body in groups}
        self.assertEqual({p: len(names) for p, names in suites.items()},
                         {"victory-gpu": 28, "victory-hle": 3, "victory-pe": 4})
        warp = re.findall(r"\$suites\['victory-gpu'\] \+= '([\w:]+)'", PLAN)
        self.assertEqual(len(warp), 1)
        suites["victory-gpu"].extend(warp)
        for pkg, names in suites.items():
            self.assertEqual(len(names), len(set(names)))
            for name in names:
                with self.subTest(pkg=pkg, name=name):
                    *path, module, func = name.split("::")
                    file = (ROOT / "victory/crates" / pkg / "src").joinpath(*path).with_suffix(".rs")
                    code = file.read_text(encoding="utf-8")
                    body = code.split(f"mod {module} {{", 1)[1].split("\n}", 1)[0]
                    self.assertRegex(body, rf"#\[test\]\s+fn {func}\(\)")
        self.assertIn("::native_buffer_keeps_the_section_range_after_shadow_release", warp[0])
