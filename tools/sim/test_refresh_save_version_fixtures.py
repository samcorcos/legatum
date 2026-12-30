"""Tests for refresh-save-version-fixtures.py: it finds the fixtures from any working directory.

  python3 -I tools/sim/test_refresh_save_version_fixtures.py

The script is copied into a temporary repo layout, so the real fixtures are never rewritten.
"""

import base64
import gzip
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("refresh-save-version-fixtures.py")


class RunsFromAnyDirectory(unittest.TestCase):
    def test_refreshes_the_repo_fixtures_when_run_from_elsewhere(self):
        with tempfile.TemporaryDirectory() as repo, tempfile.TemporaryDirectory() as elsewhere:
            repo = Path(repo)
            (repo / "tools/sim").mkdir(parents=True)
            shutil.copy(SCRIPT, repo / "tools/sim")
            fixture = repo / "crates/wasm/tests/fixtures/save.current.json"
            fixture.parent.mkdir(parents=True)
            fixture.write_text(json.dumps({"save_version": 7}))
            run = subprocess.run([sys.executable, "-I", str(repo / "tools/sim" / SCRIPT.name), "7", "8"],
                                 cwd=elsewhere, capture_output=True, text=True, check=True)
            self.assertIn("refreshed 1 current-rule fixtures", run.stdout)
            self.assertEqual(json.loads(fixture.read_text()), {"save_version": 8})


class PureBump(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.script = self.root / "tools/sim" / SCRIPT.name
        self.script.parent.mkdir(parents=True)
        shutil.copy(SCRIPT, self.script)
        self.core = self.put("crates/core/src/lib.rs", b"pub const RULES_VERSION: u32 = 7;")
        self.ui = self.put("app/src/rules.generated.json", b'{"saveVersion":7,"cost":7}')
        self.state = b'{"save_version":7,"turn":7}'
        self.save = self.put("app/e2e/saves/test.current.legatum.gz",
                             gzip.compress(json.dumps({"game": self.state.decode()}).encode()))
        self.historical = self.put("app/e2e/saves/original.legatum", self.state)
        self.put("scenarios/war/scripts/test.orders.json", b'{"orders":[]}')
        for encoding, data in [("json", self.state.decode()),
                               ("gzip-base64", base64.b64encode(gzip.compress(self.state)).decode())]:
            self.put(f"scenarios/{encoding}.json", json.dumps({
                "state": {"encoding": encoding, "data": data, "hash": "7"},
            }).encode())
        self.git("init", "-q")
        self.git("add", ".")
        self.commit()

    def put(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True)

    def commit(self):
        self.git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qam", "test")

    def run_script(self, *args, ok=True):
        result = subprocess.run([sys.executable, "-I", str(self.script), *args], cwd=self.root,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return result.stdout + result.stderr

    def test_only_versions_change_and_proof_rejects_other_changes(self):
        local = self.put("app/e2e/saves/local.current.json", self.state)
        self.assertIn("verified 5", self.run_script("--bump", "8"))
        self.assertEqual(local.read_bytes(), self.state)
        self.assertEqual(self.historical.read_bytes(), self.state)
        self.assertEqual(json.loads(self.ui.read_bytes()), {"saveVersion": 8, "cost": 7})
        game = json.loads(gzip.decompress(self.save.read_bytes()))["game"]
        self.assertEqual(json.loads(game), {"save_version": 8, "turn": 7})
        for path in (self.root / "scenarios").glob("*.json"):
            state = json.loads(path.read_bytes())["state"]
            data = state["data"]
            if state["encoding"] == "gzip-base64":
                data = gzip.decompress(base64.b64decode(data))
            self.assertEqual(json.loads(data), {"save_version": 8, "turn": 7})
            self.assertEqual(state["hash"], "7")
        self.commit()
        self.run_script("--verify", "HEAD^")
        self.save.write_bytes(gzip.compress(gzip.decompress(self.save.read_bytes()).replace(b":7", b":9")))
        self.assertIn("clean checkout", self.run_script("--verify", "HEAD^", ok=False))
        self.commit()
        self.assertIn("changes beyond", self.run_script("--verify", "HEAD~2", ok=False))
        self.historical.write_bytes(b"{}")
        self.commit()
        self.assertIn("expected only", self.run_script("--verify", "HEAD~3", ok=False))

    def test_uncommitted_restore_cannot_hide_a_committed_edit(self):
        self.run_script("--bump", "8")
        self.historical.write_bytes(b"{}")
        self.commit()
        self.historical.write_bytes(self.state)
        self.assertIn("clean checkout", self.run_script("--verify", "HEAD^", ok=False))

    def test_stale_fixture_stops_before_writing(self):
        self.put("app/e2e/saves/test.current.json", b'{"save_version":4}')
        self.git("add", ".")
        self.commit()
        self.assertIn("expected version 7", self.run_script("--bump", "8", ok=False))
        self.git("diff", "--exit-code")


if __name__ == "__main__":
    unittest.main()
