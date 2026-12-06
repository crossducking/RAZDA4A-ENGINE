"""Portable checks for the research index, independent of Windows and private data."""
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Handoff(unittest.TestCase):
    def test_foundation_decisions(self):
        decisions = (ROOT / "decisions/0001-engineering.md").read_text(encoding="utf-8")
        ids = re.findall(r"^\| (\d{2}) \|", decisions, re.M)
        self.assertEqual([int(x) for x in ids], list(range(1, 45)))

    def test_current_task_has_one_registry_entry(self):
        status = (ROOT / "STATUS.md").read_text(encoding="utf-8")
        registry = (ROOT / "research/hypotheses.md").read_text(encoding="utf-8")
        tasks = re.findall(r"^## Следующий шаг · ([A-Z]+-\d+)", status, re.M)
        ids = re.findall(r"^\| ([A-Z]+-\d+) ·", registry, re.M)
        self.assertEqual(len(tasks), 1)
        self.assertEqual(len(set(ids)), len(ids))
        self.assertIn(tasks[0], ids)

    def test_research_links(self):
        docs = list(ROOT.glob("*.md"))
        for name in ("architecture", "research", "decisions", "benchmarks"):
            docs.extend((ROOT / name).rglob("*.md"))
        docs.extend((ROOT / "victory/AGENTS.md", ROOT / "victory/docs/research/INDEX.md"))
        line_counts = {}
        for doc in docs:
            for link in re.findall(r"\]\(([^)]+)\)", doc.read_text(encoding="utf-8")):
                if link.startswith(("https://", "http://", "#")):
                    continue
                with self.subTest(doc=doc.name, link=link):
                    path, _, fragment = link.partition("#")
                    target = (doc.parent / path).resolve()
                    self.assertTrue(target.is_relative_to(ROOT) and target.exists())
                    if re.fullmatch(r"L\d+", fragment):
                        if target not in line_counts:
                            line_counts[target] = len(target.read_bytes().splitlines())
                        self.assertTrue(0 < int(fragment[1:]) <= line_counts[target])

    def test_control_manifest(self):
        control = json.loads((ROOT / "benchmarks/control.json").read_text(encoding="utf-8"))
        self.assertRegex(control["revision"], r"^[a-f0-9]{40}$")
        self.assertRegex(control["exe_sha256"], r"^[A-F0-9]{64}$")
        self.assertEqual(set(control["runs"]), set(control["input_digests"]))
        self.assertEqual(len(set(control["runs"].values())), 6)
        for rank, arm in control["runs"].items():
            self.assertRegex(arm, r"^bench120-[\w-]+/[AB]$")
            self.assertRegex(control["input_digests"][rank], r"^[a-f0-9]{64}$")
