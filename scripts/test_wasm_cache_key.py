#!/usr/bin/env python3
"""Unit tests for scripts/wasm-cache-key.py and cached wrapper scripts."""
import os
import pathlib
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "wasm-cache-key.py"


class WasmCacheKeyTests(unittest.TestCase):
    def test_map_web_includes_external_embedded_json_inputs(self):
        out = subprocess.check_output(
            [
                sys.executable,
                str(SCRIPT),
                "--crate",
                "legatum-map-web",
                "--profile-args=--profile wasm-ci",
                "--script",
                "scripts/build-map-web.sh",
                "--list-files",
            ],
            cwd=ROOT,
            text=True,
        )
        files = set(out.splitlines())
        self.assertIn("app/src/map/cityScale.json", files)
        self.assertIn("app/src/map/worldScale.json", files)
        self.assertIn("scripts/build-map-web.sh", files)
        self.assertIn("scripts/wasm-cache-key.py", files)
        self.assertIn("Cargo.lock", files)

    def test_wasm_engine_scope_excludes_unrelated_crates(self):
        out = subprocess.check_output(
            [
                sys.executable,
                str(SCRIPT),
                "--crate",
                "legatum-wasm",
                "--profile-args=--dev",
                "--script",
                "scripts/build-wasm.sh",
                "--list-files",
            ],
            cwd=ROOT,
            text=True,
        )
        files = set(out.splitlines())
        self.assertIn("crates/wasm/Cargo.toml", files)
        self.assertIn("crates/core/Cargo.toml", files)
        self.assertIn("crates/ai/Cargo.toml", files)
        self.assertFalse(any(f.startswith("crates/sim/") for f in files))

    def test_build_wasm_dev_wrapper_caches_and_misses_on_profile_change(self):
        pkg_dir = ROOT / "app" / "src" / "wasm-pkg"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            backup = None
            if pkg_dir.exists():
                backup = tmp_path / "pkg-backup"
                shutil.move(str(pkg_dir), str(backup))

            stub_bin = tmp_path / "bin"
            stub_bin.mkdir()
            calls_log = tmp_path / "calls.log"
            stub = stub_bin / "wasm-pack"
            stub.write_text(
                f"""#!/usr/bin/env bash
set -euo pipefail
if [ "${{1:-}}" = "--version" ]; then
  echo "wasm-pack 0.15.0"
  exit 0
fi
printf '%s\\n' "$*" >> {str(calls_log)!r}
out_dir=""
out_name=""
prev=""
for arg in "$@"; do
  if [ "$prev" = "--out-dir" ]; then out_dir="$arg"; fi
  if [ "$prev" = "--out-name" ]; then out_name="$arg"; fi
  prev="$arg"
done
crate_dir="$2"
target_dir="$crate_dir/$out_dir"
mkdir -p "$target_dir"
printf 'stub-%s\\n' "$*" > "$target_dir/$out_name.js"
printf 'wasm-%s\\n' "$*" > "$target_dir/${{out_name}}_bg.wasm"
""",
                encoding="utf-8",
            )
            stub.chmod(stub.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

            cache_dir = tmp_path / "wasm-cache"
            env = os.environ.copy()
            env["PATH"] = f"{stub_bin}:{env.get('PATH', '')}"
            env["LEGATUM_WASM_CACHE_DIR"] = str(cache_dir)
            env.pop("LEGATUM_PLAYTEST_PROFILE", None)
            env.pop("LEGATUM_CI_PROFILE", None)
            env.pop("LEGATUM_WASM_NO_OPT", None)

            try:
                # 1. --dev build succeeds (regression for argparse rejecting `--profile-args --dev`)
                r1 = subprocess.run(
                    ["bash", "scripts/build-wasm.sh", "--dev"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("built app/src/wasm-pkg", r1.stdout)
                self.assertEqual(len(calls_log.read_text().splitlines()), 1)

                # 2. Second --dev build hits exact-input cache without invoking wasm-pack
                r2 = subprocess.run(
                    ["bash", "scripts/build-wasm.sh", "--dev"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("restored WASM package from exact-input cache", r2.stdout)
                self.assertEqual(len(calls_log.read_text().splitlines()), 1)

                # 3. Switching to release profile misses cache and invokes wasm-pack again
                r3 = subprocess.run(
                    ["bash", "scripts/build-wasm.sh"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("built app/src/wasm-pkg", r3.stdout)
                self.assertEqual(len(calls_log.read_text().splitlines()), 2)

                # 4. LEGATUM_CI_PROFILE=1 auto-passes --no-opt to wasm-pack
                ci_env = env.copy()
                ci_env["LEGATUM_CI_PROFILE"] = "1"
                r4 = subprocess.run(
                    ["bash", "scripts/build-wasm.sh"],
                    cwd=ROOT,
                    env=ci_env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("built app/src/wasm-pkg", r4.stdout)
                calls = calls_log.read_text().splitlines()
                self.assertEqual(len(calls), 3)
                self.assertIn("--profile wasm-ci", calls[2])
                self.assertIn("--no-opt", calls[2])
            finally:
                if pkg_dir.exists():
                    shutil.rmtree(pkg_dir)
                if backup is not None and backup.exists():
                    shutil.move(str(backup), str(pkg_dir))


if __name__ == "__main__":
    unittest.main()
