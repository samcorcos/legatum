#!/usr/bin/env python3
"""The gates read master's rules at the ref the branch lands on. CI checks out the PR with origin/master and no local
master, so these repos have only refs/remotes/origin/master. Run: python3 tools/gates/test_landing_ref.py"""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
spec = importlib.util.spec_from_file_location("check_gate", os.path.join(HERE, "check.py"))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True).stdout.strip()


def write(repo, path, text):
    full = os.path.join(repo, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w") as f:
        f.write(text)


def position(save_version):
    return json.dumps({"format": "legatum-scenario", "version": 1, "id": "probe", "title": "Probe",
                       "objective": {"summary": "Hold", "turns": 5, "score": [1]},
                       "state": {"encoding": "json", "hash": "1", "data": json.dumps({"save_version": save_version})}})


class LandingRef(unittest.TestCase):
    def setUp(self):
        self.repo = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.repo, True)
        git(self.repo, "init", "-q", "-b", "pr")
        git(self.repo, "config", "user.email", "t@example.com")
        git(self.repo, "config", "user.name", "t")
        for path in ("tools/release/export-public.sh", "tools/release/scrub-patterns.txt"):
            with open(os.path.join(ROOT, path)) as f:
                write(self.repo, path, f.read())
        write(self.repo, "crates/core/src/lib.rs", "pub const RULES_VERSION: u32 = 87;\n")
        write(self.repo, "scenarios/lab/probe.json", position(87))
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "master")
        git(self.repo, "update-ref", "refs/remotes/origin/master", "HEAD")

    def gates(self):
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "branch")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            check.main(["HEAD", "--repo", self.repo, "--base", "origin/master", "--checks-only", "--skip", "art"])
        return out.getvalue()

    def test_a_position_only_branch_reads_the_rules_version_on_origin_master(self):
        write(self.repo, "scenarios/lab/probe.json", position(87) + "\n")
        os.environ["LEGATUM_SCENARIO_ENGINE"] = "true"
        self.addCleanup(os.environ.pop, "LEGATUM_SCENARIO_ENGINE", None)
        self.assertIn("scenario: PASS", self.gates())

    def test_a_branch_cannot_weaken_the_personal_data_rules_it_is_checked_with(self):
        patterns = os.path.join(self.repo, "tools/release/scrub-patterns.txt")
        with open(patterns) as f:
            text = f.read()
        with open(patterns, "w") as f:
            f.write(text.replace("/Users/[A-Za-z]", "/NoSuchPath/[A-Za-z]"))
        home = "/" + "Users" + "/someone"  # assembled so this file does not match the pattern itself
        write(self.repo, "docs/note.md", f"Built in {home}/legatum.\n")
        out = self.gates()
        self.assertIn("hygiene: FAIL", out)
        self.assertIn("docs/note.md:1: [personal]", out)


if __name__ == "__main__":
    unittest.main()
