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
commits can reuse cached CI WASM builds; production deploys (`deploy-web.yml`) never set `LEGATUM_WASM_CACHE_DIR`.
"""
import argparse
import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

INCLUDE_SIMPLE = re.compile(r'\binclude_(?:str|bytes)!\s*\(\s*"([^"]+)"\s*,?\s*\)')
INCLUDE_MANIFEST = re.compile(
    r'\binclude_(?:str|bytes)!\s*\(\s*concat!\s*\(\s*env!\s*\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*"([^"]+)"\s*,?\s*\)\s*,?\s*\)'
)
ENV_KEEP = re.compile(r'^(CARGO|RUST|LEGATUM_WASM|CC=|CXX=|AR=|CFLAGS=|CXXFLAGS=|LDFLAGS=|PKG_CONFIG)')
ENV_SKIP = re.compile(r'^LEGATUM_WASM_CACHE_(?:DIR|PRUNE)=')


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
    script_set = set(script_paths) | {"scripts/wasm-cache-key.py"}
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
        entry = f"{k}={os.environ[k]}"
        if ENV_KEEP.match(entry) and not ENV_SKIP.match(entry):
            digest.update(entry.encode())
            digest.update(b"\n")
    return digest.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--crate", required=True)
    ap.add_argument("--profile-args", required=True)
    ap.add_argument("--no-opt", default="0")
    ap.add_argument("--script", action="append", default=[])
    ap.add_argument("--list-files", action="store_true")
    args = ap.parse_args()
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
