#!/usr/bin/env python3
"""Unit tests for scripts/wasm-cache-key.py and cached wrapper scripts."""
import importlib.util
import os
import pathlib
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import threading
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "wasm-cache-key.py"

_SPEC = importlib.util.spec_from_file_location("wasm_cache_key", SCRIPT)
wasm_cache_key = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(wasm_cache_key)


class WasmCacheKeyTests(unittest.TestCase):
    def test_embedded_inputs_include_files_outside_crates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "crates/map").mkdir(parents=True)
            (root / "scale.json").write_text("{}")
            (root / "crates/map/lib.rs").write_text('const SCALE: &str = include_str!("../../scale.json");')
            self.assertEqual(
                wasm_cache_key.embedded_inputs(root, ["crates/map/lib.rs"], ["crates/map"]),
                {"scale.json"},
            )

    def test_map_web_includes_unit_scale_and_build_inputs(self):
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
        self.assertIn("crates/render/unitScale.json", files)
        self.assertIn("scripts/build-map-web.sh", files)
        self.assertIn("scripts/wasm-cache-key.py", files)
        self.assertIn("tools/release/build-wasm-opt.sh", files)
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
        self.assertIn("tools/release/build-wasm-opt.sh", files)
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


    def _make_stub_wasm_pack(self, tmp_path):
        stub_bin = tmp_path / "bin"
        stub_bin.mkdir(exist_ok=True)
        stub = stub_bin / "wasm-pack"
        stub.write_text("#!/usr/bin/env bash\necho 'wasm-pack 0.15.0'\n", encoding="utf-8")
        stub.chmod(stub.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return stub_bin

    def _make_valid_stage(self, parent, name, content):
        stage = parent / name
        pkg = stage / "pkg"
        pkg.mkdir(parents=True)
        f = pkg / "legatum_bg.wasm"
        f.write_bytes(content)
        digest = wasm_cache_key.hashlib.sha256(content).hexdigest()
        (stage / "manifest").write_text(f"{digest}  ./legatum_bg.wasm\n", encoding="utf-8")
        (stage / "key").write_text("deadbeef\n", encoding="utf-8")
        return stage

    def test_key_ignores_worktree_orchestration_env_vars(self):
        with tempfile.TemporaryDirectory() as tmp:
            stub_bin = self._make_stub_wasm_pack(pathlib.Path(tmp))
            base_cmd = [
                sys.executable,
                str(SCRIPT),
                "--crate",
                "legatum-wasm",
                "--profile-args=--profile wasm-ci",
                "--no-opt=1",
                "--script",
                "scripts/build-wasm.sh",
            ]
            env1 = os.environ.copy()
            env1["PATH"] = f"{stub_bin}:{env1.get('PATH', '')}"
            env1["CARGO_TARGET_DIR"] = "/tmp/target-alpha"
            env1["CARGO_BUILD_TARGET_DIR"] = "/tmp/target-alpha"
            env1["CARGO_BUILD_JOBS"] = "4"
            env1["RUST_TEST_THREADS"] = "2"
            env1["CARGO_TERM_COLOR"] = "always"
            env1.pop("RUSTC_WRAPPER", None)
            env1.pop("RUSTC_WORKSPACE_WRAPPER", None)
            env1.pop("RUSTFLAGS", None)

            env2 = env1.copy()
            env2["CARGO_TARGET_DIR"] = "/tmp/target-beta"
            env2["CARGO_BUILD_TARGET_DIR"] = "/tmp/target-beta"
            env2["CARGO_BUILD_JOBS"] = "8"
            env2["RUST_TEST_THREADS"] = "6"
            env2["CARGO_TERM_COLOR"] = "never"

            env3 = env1.copy()
            env3["RUSTFLAGS"] = "-C target-feature=+simd128"

            k1 = subprocess.check_output(base_cmd, cwd=ROOT, env=env1, text=True).strip()
            k2 = subprocess.check_output(base_cmd, cwd=ROOT, env=env2, text=True).strip()
            k3 = subprocess.check_output(base_cmd, cwd=ROOT, env=env3, text=True).strip()
            self.assertEqual(k1, k2)
            self.assertNotEqual(k1, k3)

    def test_key_distinguishes_custom_rustc_wrapper_and_flag_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            stub_bin = self._make_stub_wasm_pack(tmp_path)
            wrapper = tmp_path / "sccache"
            wrapper.write_text(
                "#!/usr/bin/env bash\n"
                'if [ "${1:-}" = "--version" ]; then echo "sccache 0.19.0"; exit 0; fi\n'
                'exec "$@" -C target-feature=+simd128\n',
                encoding="utf-8",
            )
            wrapper.chmod(wrapper.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

            base_cmd = [
                sys.executable,
                str(SCRIPT),
                "--crate",
                "legatum-wasm",
                "--profile-args=--profile wasm-ci",
                "--no-opt=1",
                "--script",
                "scripts/build-wasm.sh",
            ]
            env_unwrapped = os.environ.copy()
            env_unwrapped["PATH"] = f"{stub_bin}:{env_unwrapped.get('PATH', '')}"
            env_unwrapped.pop("RUSTC_WRAPPER", None)
            env_unwrapped.pop("RUSTC_WORKSPACE_WRAPPER", None)

            env_empty = env_unwrapped.copy()
            env_empty["RUSTC_WRAPPER"] = ""
            env_empty["RUSTC_WORKSPACE_WRAPPER"] = ""

            env_custom = env_unwrapped.copy()
            env_custom["RUSTC_WRAPPER"] = str(wrapper)

            env_workspace = env_unwrapped.copy()
            env_workspace["RUSTC_WORKSPACE_WRAPPER"] = str(wrapper)

            k_unwrapped = subprocess.check_output(base_cmd, cwd=ROOT, env=env_unwrapped, text=True).strip()
            k_empty = subprocess.check_output(base_cmd, cwd=ROOT, env=env_empty, text=True).strip()
            k_custom = subprocess.check_output(base_cmd, cwd=ROOT, env=env_custom, text=True).strip()
            k_workspace = subprocess.check_output(base_cmd, cwd=ROOT, env=env_workspace, text=True).strip()

            # Empty wrapper equals unwrapped, but a custom script (even named `sccache`) must NOT collide.
            self.assertEqual(k_unwrapped, k_empty)
            self.assertFalse(wasm_cache_key.is_verified_transparent_wrapper(str(wrapper)))
            self.assertNotEqual(k_unwrapped, k_custom)
            self.assertNotEqual(k_unwrapped, k_workspace)

            # Editing the wrapper's injected flags changes its hashed contents and therefore the key.
            wrapper.write_text(
                "#!/usr/bin/env bash\n"
                'if [ "${1:-}" = "--version" ]; then echo "sccache 0.19.0"; exit 0; fi\n'
                'exec "$@" -C opt-level=s\n',
                encoding="utf-8",
            )
            k_custom_v2 = subprocess.check_output(base_cmd, cwd=ROOT, env=env_custom, text=True).strip()
            self.assertNotEqual(k_custom, k_custom_v2)

            # A verified native sccache binary (if installed on this host) normalizes to unwrapped.
            real_sccache = shutil.which("sccache")
            if real_sccache and wasm_cache_key.is_verified_transparent_wrapper(real_sccache):
                env_sccache = env_unwrapped.copy()
                env_sccache["RUSTC_WRAPPER"] = real_sccache
                k_sccache = subprocess.check_output(base_cmd, cwd=ROOT, env=env_sccache, text=True).strip()
                self.assertEqual(k_unwrapped, k_sccache)

    def test_publish_concurrent_race_has_no_nested_temp_dirs(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache_dir = pathlib.Path(tmp)
            dest = cache_dir / "engine-racekey"
            stage_a = self._make_valid_stage(cache_dir, ".tmp-engine-racekey.aaa", b"payload-a")
            stage_b = self._make_valid_stage(cache_dir, ".tmp-engine-racekey.bbb", b"payload-b")
            # Synchronize before acquiring the per-key lock so both enter publish_entry together.
            start = threading.Barrier(2)
            results = []
            errors = []

            def worker(stage):
                try:
                    start.wait(timeout=10)
                    res = wasm_cache_key.publish_entry(stage, dest)
                    results.append(res)
                except BaseException as exc:
                    errors.append(exc)

            t1 = threading.Thread(target=worker, args=(stage_a,))
            t2 = threading.Thread(target=worker, args=(stage_b,))
            t1.start()
            t2.start()
            t1.join(timeout=10)
            t2.join(timeout=10)

            self.assertEqual(errors, [])
            self.assertEqual(sorted(results), ["kept_existing", "published"])
            self.assertTrue(wasm_cache_key.is_valid_cache_entry(dest))
            # Neither publisher may nest its temp directory inside dest or leave stray temps behind.
            self.assertEqual(sorted(p.name for p in dest.iterdir()), ["key", "manifest", "pkg"])
            self.assertEqual(
                sorted(p.name for p in cache_dir.iterdir()),
                [".publish-engine-racekey.lock", "engine-racekey"],
            )

    def test_publish_concurrent_repair_preserves_winner(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache_dir = pathlib.Path(tmp)
            dest = cache_dir / "engine-repairkey"
            (dest / "pkg").mkdir(parents=True)
            (dest / "pkg" / "legatum_bg.wasm").write_bytes(b"corrupt-partial")

            stage_a = self._make_valid_stage(cache_dir, ".tmp-engine-repairkey.aaa", b"winner-a")
            stage_b = self._make_valid_stage(cache_dir, ".tmp-engine-repairkey.bbb", b"second-b")
            a_paused = threading.Event()
            b_started = threading.Event()
            results = {}
            errors = []

            def worker_a():
                try:
                    def pause_before_quarantine():
                        a_paused.set()
                        b_started.wait(timeout=5)
                        # Give B time to block on the per-key flock before A finishes quarantine + rename.
                        threading.Event().wait(0.05)

                    results["a"] = wasm_cache_key.publish_entry(
                        stage_a, dest, post_invalid_hook=pause_before_quarantine
                    )
                except BaseException as exc:
                    errors.append(exc)

            def worker_b():
                try:
                    a_paused.wait(timeout=5)
                    b_started.set()
                    results["b"] = wasm_cache_key.publish_entry(stage_b, dest)
                except BaseException as exc:
                    errors.append(exc)

            t1 = threading.Thread(target=worker_a)
            t2 = threading.Thread(target=worker_b)
            t1.start()
            t2.start()
            t1.join(timeout=10)
            t2.join(timeout=10)

            self.assertEqual(errors, [])
            self.assertEqual(results, {"a": "published", "b": "kept_existing"})
            self.assertTrue(wasm_cache_key.is_valid_cache_entry(dest))
            self.assertEqual((dest / "pkg" / "legatum_bg.wasm").read_bytes(), b"winner-a")
            self.assertFalse(stage_a.exists())
            self.assertFalse(stage_b.exists())

    def test_publish_recovers_from_incomplete_entries(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache_dir = pathlib.Path(tmp)
            for case in (
                "empty_dir",
                "missing_manifest",
                "corrupt_manifest",
                "non_utf8_manifest",
                "missing_trailing_newline",
            ):
                dest = cache_dir / f"engine-{case}"
                dest.mkdir()
                if case == "missing_manifest":
                    (dest / "pkg").mkdir()
                    (dest / "pkg" / "legatum_bg.wasm").write_bytes(b"partial")
                elif case == "corrupt_manifest":
                    (dest / "pkg").mkdir()
                    (dest / "pkg" / "legatum_bg.wasm").write_bytes(b"actual")
                    (dest / "manifest").write_text("0" * 64 + "  ./legatum_bg.wasm\n", encoding="utf-8")
                elif case == "non_utf8_manifest":
                    (dest / "pkg").mkdir()
                    (dest / "pkg" / "legatum_bg.wasm").write_bytes(b"actual")
                    (dest / "manifest").write_bytes(bytes([255]))
                elif case == "missing_trailing_newline":
                    (dest / "pkg").mkdir()
                    (dest / "pkg" / "legatum_bg.wasm").write_bytes(b"actual")
                    d = wasm_cache_key.hashlib.sha256(b"actual").hexdigest()
                    (dest / "manifest").write_text(f"{d}  ./legatum_bg.wasm", encoding="utf-8")

                self.assertFalse(wasm_cache_key.is_valid_cache_entry(dest))
                stage = self._make_valid_stage(cache_dir, f".tmp-engine-{case}.xyz", b"good-payload")
                res = wasm_cache_key.publish_entry(stage, dest)
                self.assertEqual(res, "published")
                self.assertTrue(wasm_cache_key.is_valid_cache_entry(dest))
                self.assertEqual((dest / "pkg" / "legatum_bg.wasm").read_bytes(), b"good-payload")
                self.assertEqual(sorted(p.name for p in dest.iterdir()), ["key", "manifest", "pkg"])

    def test_publish_refuses_unrecognized_stage_without_deleting_sentinel(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache_dir = pathlib.Path(tmp)
            dest = cache_dir / "engine-safe"
            unrelated = cache_dir / "unrelated-dir"
            unrelated.mkdir()
            sentinel = unrelated / "keep-me.txt"
            sentinel.write_text("do not delete\n", encoding="utf-8")

            # Unrecognized stage name must raise without touching the directory or sentinel file.
            with self.assertRaises(ValueError):
                wasm_cache_key.publish_entry(unrelated, dest)
            self.assertTrue(sentinel.is_file())
            self.assertEqual(sentinel.read_text(encoding="utf-8"), "do not delete\n")

            # Swapped (dest, stage) arguments must also raise without deleting the existing entry.
            valid = self._make_valid_stage(cache_dir, "engine-existing", b"live-entry")
            tmp_target = cache_dir / ".tmp-engine-existing.swap"
            with self.assertRaises(ValueError):
                wasm_cache_key.publish_entry(valid, tmp_target)
            self.assertTrue(wasm_cache_key.is_valid_cache_entry(valid))

    def test_build_wasm_does_not_deadlock_when_flock_is_on_path(self):
        pkg_dir = ROOT / "app" / "src" / "wasm-pkg"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            backup = None
            if pkg_dir.exists():
                backup = tmp_path / "pkg-backup"
                shutil.move(str(pkg_dir), str(backup))

            stub_bin = tmp_path / "bin"
            stub_bin.mkdir()
            # Stand-in `flock <fd>` matching util-linux flock(1) descriptor locking even on macOS.
            flock_stub = stub_bin / "flock"
            flock_stub.write_text(
                f"#!{sys.executable}\n"
                "import fcntl, sys\n"
                "fcntl.flock(int(sys.argv[1]), fcntl.LOCK_EX)\n",
                encoding="utf-8",
            )
            flock_stub.chmod(flock_stub.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

            wasm_stub = stub_bin / "wasm-pack"
            wasm_stub.write_text(
                """#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "--version" ]; then
  echo "wasm-pack 0.15.0"
  exit 0
fi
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
printf 'stub\\n' > "$target_dir/$out_name.js"
printf 'wasm\\n' > "$target_dir/${out_name}_bg.wasm"
""",
                encoding="utf-8",
            )
            wasm_stub.chmod(wasm_stub.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

            cache_dir = tmp_path / "wasm-cache"
            env = os.environ.copy()
            env["PATH"] = f"{stub_bin}:{env.get('PATH', '')}"
            env["LEGATUM_WASM_CACHE_DIR"] = str(cache_dir)
            env.pop("LEGATUM_PLAYTEST_PROFILE", None)
            env.pop("LEGATUM_CI_PROFILE", None)
            env.pop("LEGATUM_WASM_NO_OPT", None)

            try:
                r = subprocess.run(
                    ["bash", "scripts/build-wasm.sh", "--dev"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=30,
                    check=True,
                )
                self.assertIn("built app/src/wasm-pkg", r.stdout)
            finally:
                if pkg_dir.exists():
                    shutil.rmtree(pkg_dir)
                if backup is not None and backup.exists():
                    shutil.move(str(backup), str(pkg_dir))

    def test_build_map_web_wrapper_caches_and_recovers_incomplete_entry(self):
        pkg_dir = ROOT / "app" / "src" / "wasm-pkg"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            backup = None
            if pkg_dir.exists():
                backup = tmp_path / "pkg-backup"
                shutil.move(str(pkg_dir), str(backup))

            stub_bin = tmp_path / "bin"
            stub_bin.mkdir()
            calls_log = tmp_path / "map-calls.log"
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
printf 'map-js-%s\\n' "$*" > "$target_dir/$out_name.js"
printf 'map-wasm-%s\\n' "$*" > "$target_dir/${{out_name}}_bg.wasm"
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
                # 1. Pre-populate an incomplete cache entry (missing manifest) and verify publish recovers it.
                map_key = subprocess.check_output(
                    [
                        sys.executable,
                        str(SCRIPT),
                        "--crate",
                        "legatum-map-web",
                        "--profile-args=--profile wasm-release",
                        "--no-opt=0",
                        "--script",
                        "scripts/build-map-web.sh",
                    ],
                    cwd=ROOT,
                    env=env,
                    text=True,
                ).strip()
                broken = cache_dir / f"map-{map_key}"
                (broken / "pkg").mkdir(parents=True)
                (broken / "pkg" / "stale.wasm").write_bytes(b"stale")

                subprocess.run(
                    ["bash", "scripts/build-map-web.sh", "--map-only"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertEqual(len(calls_log.read_text().splitlines()), 1)
                self.assertTrue(wasm_cache_key.is_valid_cache_entry(broken))

                # 2. Second invocation restores from the recovered cache without running wasm-pack.
                r2 = subprocess.run(
                    ["bash", "scripts/build-map-web.sh", "--map-only"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertIn("restored 3D map WASM package from exact-input cache", r2.stdout)
                self.assertEqual(len(calls_log.read_text().splitlines()), 1)
            finally:
                if pkg_dir.exists():
                    shutil.rmtree(pkg_dir)
                if backup is not None and backup.exists():
                    shutil.move(str(backup), str(pkg_dir))

    def test_web_deploy_key_matches_the_build_scripts(self):
        """deploy-web.yml names its saved engine and 3D map with the key the build scripts look for."""
        workflow = (ROOT / ".github/workflows/deploy-web.yml").read_text(encoding="utf-8")
        commands = re.findall(r'^ +(engine|map)="\$\((python3 scripts/wasm-cache-key\.py .+)\)"$', workflow, re.M)
        self.assertEqual([name for name, _ in commands], ["engine", "map"])
        pkg_dir = ROOT / "app" / "src" / "wasm-pkg"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            backup = tmp_path / "pkg-backup"
            if pkg_dir.exists():
                shutil.move(str(pkg_dir), str(backup))
            stub_bin = tmp_path / "bin"
            stub_bin.mkdir()
            stub = stub_bin / "wasm-pack"
            stub.write_text(
                """#!/usr/bin/env bash
set -euo pipefail
if [ "$1" = "--version" ]; then echo "wasm-pack 0.15.0"; exit 0; fi
crate_dir="$2"
while [ $# -gt 0 ]; do
  case "$1" in --out-dir) out_dir="$2" ;; --out-name) out_name="$2" ;; esac
  shift
done
mkdir -p "$crate_dir/$out_dir"
echo js > "$crate_dir/$out_dir/$out_name.js"
echo wasm > "$crate_dir/$out_dir/${out_name}_bg.wasm"
""",
                encoding="utf-8",
            )
            stub.chmod(0o755)
            cache_dir = tmp_path / "wasm-release"
            env = {k: v for k, v in os.environ.items() if not k.startswith("LEGATUM_")}
            env["PATH"] = f"{stub_bin}:{env.get('PATH', '')}"
            build_env = {**env, "LEGATUM_WASM_CACHE_DIR": str(cache_dir), "LEGATUM_WASM_CACHE_PRUNE": "1"}
            try:
                for _ in range(2):  # the second round restores both
                    for script in ("scripts/build-wasm.sh", "scripts/build-map-web.sh"):
                        out = subprocess.run(["bash", script], cwd=ROOT, env=build_env, capture_output=True, text=True, check=True)
                self.assertIn("restored 3D map WASM package from exact-input cache", out.stdout)
                for name, command in commands:
                    key = subprocess.check_output(["bash", "-c", command], cwd=ROOT, env=env, text=True).strip()
                    self.assertTrue(wasm_cache_key.is_valid_cache_entry(cache_dir / f"{name}-{key}"), name)
            finally:
                shutil.rmtree(pkg_dir, ignore_errors=True)
                if backup.exists():
                    shutil.move(str(backup), str(pkg_dir))


if __name__ == "__main__":
    unittest.main()
