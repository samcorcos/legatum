#!/usr/bin/env python3
"""A mistyped GitHub noreply number on a commit fails the gate. Run: python3 tools/gates/test_commit_identity.py"""
import importlib.util
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("commit_identity", os.path.join(HERE, "commit_identity.py"))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

GOOD = "2626231+samcorcos@users.noreply.github.com"
SWAPPED = "2662631+samcorcos@users.noreply.github.com"


class CommitIdentity(unittest.TestCase):
    def setUp(self):
        self.repo = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.repo, True)
        self.git("init", "-q", "-b", "master")
        self.commit("base", "t@example.com")
        self.base = self.git("rev-parse", "HEAD")

    def git(self, *args, env=None):
        return subprocess.run(["git", "-C", self.repo, *args], check=True, capture_output=True, text=True,
                              env=env).stdout.strip()

    def commit(self, msg, email):
        env = dict(os.environ, GIT_AUTHOR_NAME="Agent", GIT_AUTHOR_EMAIL=email,
                   GIT_COMMITTER_NAME="Agent", GIT_COMMITTER_EMAIL=email)
        self.git("commit", "-q", "--allow-empty", "-m", msg, env=env)

    def findings(self):
        return gate.check(self.repo, self.base, "HEAD")

    def test_correct_number_passes(self):
        self.commit(f"work\n\nCo-authored-by: Agent <{GOOD}>", GOOD)
        self.assertEqual(self.findings(), [])

    def test_swapped_number_in_author_fails(self):
        self.commit("work", SWAPPED)
        found = self.findings()
        self.assertEqual(len(found), 2)  # author and committer
        self.assertTrue(found[0].endswith("before merging"))
        for f in found:  # the public CI log must not repeat the identity or either number
            for leak in ("samcorcos", "2626231", "2662631", "Agent"):
                self.assertNotIn(leak, f)

    def test_swapped_number_in_trailer_fails(self):
        self.commit(f"work\n\nCo-authored-by: Agent <{SWAPPED}>", "t@example.com")
        self.assertEqual(len(self.findings()), 1)

    def test_unknown_login_and_plain_noreply_pass(self):
        self.commit("work\n\nCo-authored-by: Bot <123+someone@users.noreply.github.com>",
                    "samcorcos@users.noreply.github.com")
        self.assertEqual(self.findings(), [])


if __name__ == "__main__":
    unittest.main()
