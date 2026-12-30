"""Tests for refresh-save-version-fixtures.py: it finds the fixtures from any working directory.

  python3 -I tools/sim/test_refresh_save_version_fixtures.py

The script is copied into a temporary repo layout, so the real fixtures are never rewritten.
"""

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

    def test_a_new_mission_edition_goes_with_the_version_unless_a_mission_is_recorded(self):
        with tempfile.TemporaryDirectory() as repo:
            repo = Path(repo)
            (repo / "tools/sim").mkdir(parents=True)
            shutil.copy(SCRIPT, repo / "tools/sim")
            fixture = repo / "crates/wasm/tests/fixtures/save.current.json"
            fixture.parent.mkdir(parents=True)
            command = [sys.executable, "-I", str(repo / "tools/sim" / SCRIPT.name), "7", "8", "2", "3"]
            fixture.write_text(json.dumps({"save_version": 7, "mission_edition": 2}))
            subprocess.run(command, capture_output=True, check=True)
            self.assertEqual(json.loads(fixture.read_text()), {"save_version": 8, "mission_edition": 3})
            old = json.dumps({"save_version": 7, "mission_edition": 2, "missions": {"1-1": {"base_population": 4}}})
            fixture.write_text(old)
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            self.assertEqual(fixture.read_text(), old)


if __name__ == "__main__":
    unittest.main()
