#!/usr/bin/env python3
"""Compute an exact-input SHA-256 cache key for a WASM crate build (`legatum-wasm` or `legatum-map-web`).

Hashes:
- Cargo workspace manifests (`Cargo.toml`, `Cargo.lock`), `.cargo/`, `rust-toolchain*`, and build scripts
- Every file in the crate's wasm32 normal/build workspace dependency closure
- Every file embedded from outside `crates/` via `include_str!` / `include_bytes!` (e.g. `app/src/map/cityScale.json`)
- Profile args, `LEGATUM_WASM_NO_OPT`, toolchain versions (`rustc`, `wasm-pack`, `wasm-bindgen`, `wasm-opt`),
  and relevant Cargo/Rust/C build environment variables (excluding `LEGATUM_WASM_CACHE_DIR` / `LEGATUM_WASM_CACHE_PRUNE`)

Exits non-zero on any metadata or I/O failure so callers never build a partial/stale cache key.
Note: intentionally omits `git rev-parse HEAD` (`LEGATUM_ENGINE_COMMIT` in `crates/wasm/build.rs`) so UI-only
commits can reuse a build, in CI and in web deploys (`deploy-web.yml`). A reused engine reports the commit it was built from.
"""
import argparse
import errno
import fcntl
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import uuid

INCLUDE_SIMPLE = re.compile(r'\binclude_(?:str|bytes)!\s*\(\s*"([^"]+)"\s*,?\s*\)')
INCLUDE_MANIFEST = re.compile(
    r'\binclude_(?:str|bytes)!\s*\(\s*concat!\s*\(\s*env!\s*\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*"([^"]+)"\s*,?\s*\)\s*,?\s*\)'
)
ENV_KEEP = re.compile(r'^(CARGO|RUST|LEGATUM_WASM|CC=|CXX=|AR=|CFLAGS=|CXXFLAGS=|LDFLAGS=|PKG_CONFIG)')
ENV_SKIP = re.compile(
    r'^(?:LEGATUM_WASM_CACHE_(?:DIR|PRUNE)|CARGO_TARGET_DIR|CARGO_BUILD_TARGET_DIR|'
    r'CARGO_BUILD_JOBS|RUST_TEST_THREADS|CARGO_TERM_[A-Z0-9_]+)='
)
WRAPPER_VARS = ("RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER")
SCCACHE_VERSION_RE = re.compile(r'^sccache\s+\d+\.\d+')


def is_verified_transparent_wrapper(value):
    """Return True only for a verified native `sccache` executable (never arbitrary scripts)."""
    if not value:
        return False
    resolved = shutil.which(value)
    if not resolved:
        return False
    path = pathlib.Path(resolved).resolve()
    if path.name.lower() not in ("sccache", "sccache.exe") or not path.is_file():
        return False
    try:
        with path.open("rb") as fh:
            head = fh.read(4)
        # Never treat a script wrapper (#!) as transparent; scripts can mutate rustc flags.
        if head.startswith(b"#!"):
            return False
        res = subprocess.run([str(path), "--version"], check=True, capture_output=True, text=True, timeout=5)
    except (OSError, subprocess.SubprocessError):
        return False
    return bool(SCCACHE_VERSION_RE.match(res.stdout.strip()))


def hash_manifest_map(pkg_dir):
    """Return `{rel_posix_path: sha256_hex}` for every file under `pkg_dir`, or None if invalid."""
    pkg_dir = pathlib.Path(pkg_dir)
    if not pkg_dir.is_dir():
        return None
    out = {}
    for p in pkg_dir.rglob("*"):
        if p.is_file():
            rel = p.relative_to(pkg_dir).as_posix()
            out[rel] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out


def parse_manifest_map(text):
    """Parse `sha256sum` / `shasum -a 256` output into `{rel_posix_path: sha256_hex}`."""
    out = {}
    for line in text.splitlines():
        if not line.strip():
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            return None
        digest, rel = parts[0].lower(), parts[1].lstrip("*").strip()
        if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest):
            return None
        if rel.startswith("./"):
            rel = rel[2:]
        out[rel] = digest
    return out


def is_valid_cache_entry(entry_dir):
    """Return True iff `entry_dir` contains a non-empty `pkg/` matching its `manifest`."""
    entry_dir = pathlib.Path(entry_dir)
    pkg_dir = entry_dir / "pkg"
    manifest_file = entry_dir / "manifest"
    if not pkg_dir.is_dir() or not manifest_file.is_file():
        return False
    try:
        raw_text = manifest_file.read_text("utf-8")
    except (OSError, UnicodeDecodeError):
        return False
    # Align with shell `cmp` against `sha256sum`/`shasum -a 256`, which always terminates with `\n`.
    if not raw_text or not raw_text.endswith("\n"):
        return False
    expected = parse_manifest_map(raw_text)
    if not expected:
        return False
    actual = hash_manifest_map(pkg_dir)
    return actual is not None and actual == expected


def remove_path(path):
    path = pathlib.Path(path)
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path, ignore_errors=True)
    else:
        try:
            path.unlink()
        except FileNotFoundError:
            pass


def validate_publish_paths(stage, dest):
    """Ensure `stage` is a distinct temporary sibling belonging to `dest` before any cleanup."""
    if not (dest.name.startswith("engine-") or dest.name.startswith("map-")):
        raise ValueError(f"unexpected cache destination name: {dest}")
    stage_parent = stage.parent.resolve()
    dest_parent = dest.parent.resolve()
    if stage_parent != dest_parent or stage.resolve() == dest.resolve():
        raise ValueError(f"stage {stage} must be a distinct sibling of {dest}")
    expected_prefix = f".tmp-{dest.name}."
    if not stage.name.startswith(expected_prefix):
        raise ValueError(f"stage {stage.name!r} does not match expected prefix {expected_prefix!r}")


def publish_entry(stage_dir, dest_dir, *, pre_rename_hook=None, post_invalid_hook=None):
    """Atomically publish `stage_dir` to exact destination `dest_dir`.

    Serializes validation and replacement per key with `fcntl.flock` on `.publish-<dest>.lock`
    (works on both Linux and macOS), uses `os.rename(stage, dest)` so a concurrent publisher
    can never nest `stage_dir` inside `dest_dir`, quarantines and replaces incomplete/corrupt
    existing entries safely under the lock, and never deletes unrecognized `stage_dir` paths.
    """
    stage = pathlib.Path(stage_dir)
    dest = pathlib.Path(dest_dir)
    # Reject unrecognized or swapped paths BEFORE touching or removing anything.
    validate_publish_paths(stage, dest)
    if not is_valid_cache_entry(stage):
        remove_path(stage)
        raise RuntimeError(f"refusing to publish incomplete cache stage: {stage}")

    # Use a distinct lock file from the shell wrapper's `<dest.name>.lock` (held via `flock 9`
    # until the parent shell exits) so parent and child never self-deadlock on Linux, and keep
    # the leading dot outside `engine-*`/`map-*` prune globs.
    lock_path = dest.parent / f".publish-{dest.name}.lock"
    try:
        with lock_path.open("a+b") as lock_fh:
            fcntl.flock(lock_fh.fileno(), fcntl.LOCK_EX)
            try:
                if pre_rename_hook is not None:
                    pre_rename_hook()
                for attempt in range(2):
                    try:
                        os.rename(stage, dest)
                        return "published"
                    except OSError as err:
                        if err.errno not in (errno.EEXIST, errno.ENOTEMPTY, errno.EISDIR):
                            raise
                        if is_valid_cache_entry(dest):
                            remove_path(stage)
                            return "kept_existing"
                        if post_invalid_hook is not None and attempt == 0:
                            post_invalid_hook()
                        if attempt == 1:
                            raise
                        # Incomplete or corrupt existing entry: quarantine it atomically under lock.
                        stale = dest.parent / f".stale-{dest.name}-{os.getpid()}-{uuid.uuid4().hex[:8]}"
                        try:
                            os.rename(dest, stale)
                        except FileNotFoundError:
                            pass
                        else:
                            remove_path(stale)
                raise RuntimeError(f"failed to publish cache entry to {dest}")
            finally:
                fcntl.flock(lock_fh.fileno(), fcntl.LOCK_UN)
    except BaseException:
        remove_path(stage)
        raise


def run_text(cmd, *, optional=False):
    try:
        res = subprocess.run(cmd, check=True, capture_output=True, text=True)
        return res.stdout
    except (OSError, subprocess.CalledProcessError):
        if optional:
            return None
        raise


def crate_closure(root, crate_name):
    raw = run_text(["cargo", "metadata", "--format-version", "1", "--filter-platform", "wasm32-unknown-unknown"])
    workspace = json.loads(raw)
    packages = {p["id"]: p for p in workspace["packages"]}
    nodes = {n["id"]: n for n in workspace["resolve"]["nodes"]}
    target = next((p for p in workspace["packages"] if p["name"] == crate_name), None)
    if target is None:
        raise RuntimeError(f"crate {crate_name!r} not found in cargo metadata")

    todo = [target["id"]]
    compiled = set()
    while todo:
        pkg_id = todo.pop()
        if pkg_id in compiled:
            continue
        compiled.add(pkg_id)
        for dep in nodes[pkg_id]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])

    workspace_members = set(workspace["workspace_members"])
    crate_dirs = {}
    root_resolved = root.resolve()
    for pkg_id in compiled & workspace_members:
        manifest_dir = pathlib.Path(packages[pkg_id]["manifest_path"]).parent.resolve()
        rel = manifest_dir.relative_to(root_resolved).as_posix()
        crate_dirs[packages[pkg_id]["name"]] = rel
    if crate_name not in crate_dirs:
        raise RuntimeError(f"crate {crate_name!r} is not a workspace member")
    return sorted(set(crate_dirs.values()))


def embedded_inputs(root, rs_files, crate_dirs):
    """Find files referenced via include_str!/include_bytes! from workspace Rust files."""
    root_resolved = root.resolve()
    crate_dir_paths = [(root_resolved / d).resolve() for d in crate_dirs]
    found = set()
    for rel in rs_files:
        src_path = (root_resolved / rel).resolve()
        try:
            text = src_path.read_text("utf-8", "replace")
        except OSError:
            continue
        manifest_dir = next((d for d in crate_dir_paths if src_path.is_relative_to(d)), src_path.parent)
        for m in INCLUDE_SIMPLE.finditer(text):
            cand = (src_path.parent / m.group(1)).resolve()
            if cand.is_file() and cand.is_relative_to(root_resolved):
                found.add(cand.relative_to(root_resolved).as_posix())
        for m in INCLUDE_MANIFEST.finditer(text):
            suffix = m.group(1).lstrip("/")
            cand = (manifest_dir / suffix).resolve()
            if cand.is_file() and cand.is_relative_to(root_resolved):
                found.add(cand.relative_to(root_resolved).as_posix())
    return found


def input_files(root, crate_name, script_paths):
    crate_dirs = crate_closure(root, crate_name)
    raw_files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=root
    ).split(b"\0")
    all_names = sorted(set(p.decode("utf-8") for p in raw_files if p))

    selected = set()
    rs_in_scope = []
    script_set = set(script_paths) | {"scripts/wasm-cache-key.py", "tools/release/build-wasm-opt.sh"}
    for name in all_names:
        in_crate = any(name.startswith(d + "/") for d in crate_dirs)
        if (
            name in ("Cargo.toml", "Cargo.lock")
            or name in script_set
            or in_crate
            or name.startswith(".cargo/")
            or pathlib.Path(name).name in ("rust-toolchain", "rust-toolchain.toml")
        ):
            selected.add(name)
            if in_crate and name.endswith(".rs"):
                rs_in_scope.append(name)

    selected.update(embedded_inputs(root, rs_in_scope, crate_dirs))
    return sorted(selected)


def compute_key(root, crate_name, profile_args, no_opt, script_paths):
    digest = hashlib.sha256()
    digest.update(f"v1\0crate={crate_name}\0profile={profile_args}\0no_opt={no_opt}\0".encode())
    for name in input_files(root, crate_name, script_paths):
        digest.update(name.encode())
        digest.update(b"\0")
        p = root / name
        if p.exists():
            digest.update(p.read_bytes())
        else:
            digest.update(b"<deleted>")
        digest.update(b"\0")

    digest.update(run_text(["rustc", "-Vv"]).encode())
    digest.update(b"\0")
    digest.update(run_text(["wasm-pack", "--version"]).encode())
    digest.update(b"\0")
    wb = run_text(["wasm-bindgen", "--version"], optional=True) or "managed-by-wasm-pack\n"
    wo = run_text(["wasm-opt", "--version"], optional=True) or "managed-by-wasm-pack\n"
    digest.update(f"wasm-bindgen={wb}wasm-opt={wo}".encode())
    if no_opt == "1":
        digest.update(b"wasm-opt=disabled\n")
    for k in sorted(os.environ):
        val = os.environ[k]
        if k in WRAPPER_VARS:
            stripped = val.strip()
            if not stripped or is_verified_transparent_wrapper(stripped):
                continue
            digest.update(f"{k}={val}\n".encode())
            resolved = shutil.which(stripped)
            if resolved:
                try:
                    wbytes = pathlib.Path(resolved).read_bytes()
                    digest.update(f"{k}_sha256={hashlib.sha256(wbytes).hexdigest()}\n".encode())
                except OSError:
                    pass
            continue
        entry = f"{k}={val}"
        if ENV_KEEP.match(entry) and not ENV_SKIP.match(entry):
            digest.update(entry.encode())
            digest.update(b"\n")
    return digest.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--publish", nargs=2, metavar=("STAGE", "DEST"))
    ap.add_argument("--crate")
    ap.add_argument("--profile-args")
    ap.add_argument("--no-opt", default="0")
    ap.add_argument("--script", action="append", default=[])
    ap.add_argument("--list-files", action="store_true")
    args = ap.parse_args()
    if args.publish:
        publish_entry(args.publish[0], args.publish[1])
        return
    if not args.crate or args.profile_args is None:
        ap.error("--crate and --profile-args are required unless --publish is set")
    root = pathlib.Path.cwd()
    if args.list_files:
        for f in input_files(root, args.crate, args.script):
            print(f)
        return
    print(compute_key(root, args.crate, args.profile_args, args.no_opt, args.script))


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"wasm-cache-key: {exc}", file=sys.stderr)
        sys.exit(1)
