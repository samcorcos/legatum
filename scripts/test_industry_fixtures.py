"""List the checked-in positions that still depend on the old tree (#3932)."""

import base64
from collections import Counter
import gzip
import json
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
# Expected flagless positions, including multiple positions in the same file.
LEGACY = {
    "scenarios": 61,
    "tools/sim/fixtures/human-games": 24,
    "app/e2e/saves": 10,
    "app/src/test/fixtures": 3,
    "crates/core/tests/fixtures": 2,
    "crates/wasm/tests/fixtures": 17,
    "crates/sim/data": 2,
    "crates/sim/tests/fixtures": 17,
    "crates/sim/tests/fixtures-rules49": 1,
    "crates/sim/tests/fixtures-rules50": 1,
    "crates/ai/tests/fixtures": 20,
    "crates/ai/src/fixtures": 4,
    "crates/ai/src/search/fixtures": 5,
}


def setups(doc, key=""):
    """Some AI fixtures bundle multiple positions under turn names or case numbers."""
    if isinstance(doc, dict):
        if "setup" in doc:
            yield key, doc
        else:
            for name, child in doc.items():
                yield from setups(child, f"{key}/{name}")
    elif isinstance(doc, list):
        for i, child in enumerate(doc):
            yield from setups(child, f"{key}/{i}")


def positions():
    for folder in LEGACY:
        for path in sorted((ROOT / folder).rglob("*")):
            if path.suffix not in (".json", ".gz", ".zst", ".legatum"):
                continue
            if path.suffix == ".zst":
                raw = subprocess.check_output(["zstd", "-dc", path])
            elif path.suffix == ".gz":
                raw = gzip.decompress(path.read_bytes())
            else:
                raw = path.read_bytes()
            doc = json.loads(raw)
            if folder == "crates/sim/data":
                doc = {"setup": doc}
            if ".legatum" in path.suffixes:
                doc = json.loads(doc["game"])
            if isinstance(doc, dict) and doc.get("state", {}).get("encoding") == "gzip-base64":
                doc = json.loads(gzip.decompress(base64.b64decode(doc["state"]["data"])))
            for key, state in setups(doc):
                setup = state["setup"]
                yield folder, f"{path.relative_to(ROOT)}{key}", state.get("save_version"), (
                    setup.get("industry"), setup.get("rule_experiments", {}).get("industry")
                )


class IndustryFixtures(unittest.TestCase):
    def test_old_positions(self):
        old = Counter()
        for folder, name, version, flags in positions():
            if flags == (True, True):
                continue
            self.assertEqual(flags, (None, None), name)
            if folder in ("scenarios", "app/e2e/saves"):
                self.assertEqual(version, "current", name)
            if folder == "tools/sim/fixtures/human-games":
                self.assertEqual(version, 184, name)
            old[folder] += 1
        self.assertEqual(dict(old), LEGACY)


if __name__ == "__main__":
    for _, name, version, flags in positions():
        print(name, version, *flags, sep="\t")
