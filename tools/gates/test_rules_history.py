"""Exercise the real entry counter and gate on two independent branches."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).parent))
from rules_history import ROOT, check_history, history
import check


class RulesHistory(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Path(tmp.name)
        self.entries = self.repo / ROOT
        self.entries.mkdir(parents=True)
        self.git("init", "-q", "-b", "master")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "user.name", "Test")
        (self.entries / "BASE").write_text("203\n")
        self.commit()

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True).strip()

    def commit(self):
        self.git("add", "crates")
        self.git("commit", "-qm", "test")

    def test_independent_changes_merge_and_count_in_a_shallow_clone(self):
        for branch in ("first", "second"):
            self.git("switch", "-qc", branch, "master")
            (self.entries / f"{branch}.md").write_text(f"Change {branch}\n")
            self.commit()
            self.assertEqual(check_history(self.repo, "master", branch), (203, 204))
        self.git("switch", "-q", "master")
        self.git("merge", "-q", "--ff-only", "first")
        self.git("merge", "-q", "--no-edit", "second")
        self.assertEqual(check_history(self.repo, "first", "master"), (204, 205))
        self.assertEqual(check_history(self.repo, "first^", "master"), (203, 205))
        with tempfile.TemporaryDirectory() as clone:
            self.git("clone", "-q", "--depth=1", self.repo.as_uri(), clone)
            self.assertEqual(history(clone, "HEAD")[0], 205)

    def test_existing_entries_are_immutable(self):
        entry = self.entries / "first.md"
        entry.write_text("First\n")
        self.commit()
        self.git("branch", "base")
        for operation in ("edit", "rename", "delete", "base"):
            with self.subTest(operation=operation):
                self.git("switch", "-qc", "probe-" + operation, "base")
                if operation == "edit":
                    entry.write_text("Changed\n")
                elif operation == "rename":
                    entry.rename(self.entries / "other.md")
                elif operation == "delete":
                    entry.unlink()
                else:
                    (self.entries / "BASE").write_text("202\n")
                self.commit()
                with self.assertRaisesRegex(ValueError, "must not"):
                    check_history(self.repo, "base", "HEAD")

    def test_invalid_entries_and_gate_routing(self):
        path = ROOT + "new-rule.md"
        kinds = check.classify(self.repo, "HEAD", "HEAD", files=[path])
        for kind in ("engine", "code", "design"):
            self.assertIn(path, kinds[kind])
        for i, name in enumerate(("README.md", ".hidden.md", "sub/file.md", "link.md")):
            with self.subTest(name=name):
                self.git("switch", "-qc", f"invalid-{i}", "master")
                path = self.entries / name
                path.parent.mkdir(exist_ok=True)
                if name == "link.md":
                    path.symlink_to("BASE")
                else:
                    path.write_text("Invalid\n")
                self.commit()
                with self.assertRaisesRegex(ValueError, "invalid"):
                    history(self.repo, "HEAD")


if __name__ == "__main__":
    unittest.main()
