#!/usr/bin/env python3
"""Renumber current-rule test positions without migrating user saves.

--bump NEW    Update core, the UI snapshot and fixtures from a clean checkout.
--verify BASE Check a clean HEAD against a commit before a pure bump.
OLD NEW       Refresh only the fixtures (also works outside a Git checkout).

Commit the rules history separately. A number alone never changes GameState::hash.
"""

import argparse
import base64
import gzip
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
CORE = Path("crates/core/src/lib.rs")
UI = Path("app/src/rules.generated.json")
RULES = re.compile(rb"pub const RULES_VERSION: u32 = (\d+);")
SAVE = re.compile(rb'\\?"save_version\\?"\s*:\s*(\d+)(?=\s*[,}])')
PLAYTEST = {"playtest3-g18-turn17.json", "playtest3-g20-turn102.json", "playtest3-g21-turn106.json"}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def fixture_paths(tracked=None):
    for root in ("crates/wasm/tests/fixtures", "app/e2e/saves", "app/src/test/fixtures"):
        for path in (ROOT / root).rglob("*"):
            if tracked is not None and path.relative_to(ROOT) not in tracked:
                continue
            if path.is_file() and (".current." in path.name or path.name in PLAYTEST):
                yield path.relative_to(ROOT)
    for path in (ROOT / "scenarios").rglob("*.json"):
        if tracked is not None and path.relative_to(ROOT) not in tracked:
            continue
        if isinstance(json.loads(path.read_bytes()).get("state"), dict):
            yield path.relative_to(ROOT)


def unpack(path, raw):
    """Return the unchanged outer bytes and the payload containing the version."""
    if path.parts[0] == "scenarios":
        state = json.loads(raw)["state"]
        data = state["data"]
        token = json.dumps(data).encode()
        if raw.count(token) != 1:
            raise ValueError(f"{path}: cannot locate unique state data")
        if state["encoding"] == "gzip-base64":
            payload = gzip.decompress(base64.b64decode(data, validate=True))
        elif state["encoding"] == "json":
            payload = data.encode()
        else:
            raise ValueError(f"{path}: unknown state encoding")
        prefix, _, suffix = raw.partition(token)
        return (prefix, suffix, state["encoding"]), payload
    return None, gzip.decompress(raw) if path.suffix == ".gz" else raw


def pack(path, wrapper, payload):
    if wrapper:
        prefix, suffix, encoding = wrapper
        data = (base64.b64encode(gzip.compress(payload, mtime=0)).decode()
                if encoding == "gzip-base64" else payload.decode())
        return prefix + json.dumps(data).encode() + suffix
    return gzip.compress(payload, mtime=0) if path.suffix == ".gz" else payload


def renumber(path, data, old, new, *, allow_new=False):
    """Replace exactly one number, preserving even whitespace in the payload."""
    pattern = {CORE: RULES, UI: re.compile(rb'"saveVersion"\s*:\s*(\d+)')}.get(path, SAVE)
    matches = list(pattern.finditer(data))
    if len(matches) != 1:
        raise ValueError(f"{path}: expected exactly one version")
    version = int(matches[0][1])
    if allow_new and version == new:
        return data
    if version != old:
        raise ValueError(f"{path}: expected version {old}, found {version}")
    start, end = matches[0].span(1)
    updated = data[:start] + str(new).encode() + data[end:]
    if path != CORE:
        json.loads(updated)
    return updated


def verify(base, paths, old, new):
    # Reject unrelated changes, including mode changes, additions and deletions.
    changed = git("diff", "--name-only", "-z", base).decode().split("\0")[:-1]
    if git("diff", "--summary", base) or set(changed) != set(map(str, paths)):
        raise ValueError("expected only core, UI and current fixture edits")
    for path in paths:
        before = git("show", f"{base}:{path}")
        # Compare decoded bytes so gzip headers and compression levels can vary by platform.
        wrapper, data = unpack(path, before)
        expected = wrapper, renumber(path, data, old, new)
        if expected != unpack(path, (ROOT / path).read_bytes()):
            raise ValueError(f"{path}: changes beyond the version")
    print(f"verified {len(paths)} tracked files: only rules {old} -> {new}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--bump", type=int)
    group.add_argument("--verify")
    parser.add_argument("versions", nargs="*", type=int)
    args = parser.parse_args()
    full = args.bump is not None or args.verify is not None
    if full:
        if args.versions:
            parser.error("OLD NEW is only for a fixture refresh")
        base = git("rev-parse", "--verify", "--end-of-options", (args.verify or "HEAD") + "^{commit}").decode().strip()
        old = int(RULES.search(git("show", f"{base}:{CORE}"))[1])
        new = args.bump if args.bump is not None else int(RULES.search((ROOT / CORE).read_bytes())[1])
        tracked = {Path(p) for p in git("ls-tree", "-r", "--name-only", "-z", base).decode().split("\0")}
        paths = [CORE, UI, *sorted(fixture_paths(tracked))]
        if new <= old or new > 2**32 - 1:
            parser.error("expected a higher u32 version")
        if git("status", "--porcelain", "--untracked-files=no"):
            parser.error("a pure bump or verification requires a clean checkout")
        if args.verify is not None:
            return verify(base, paths, old, new)
    else:
        if len(args.versions) != 2 or args.versions[0] == args.versions[1]:
            parser.error("supply distinct OLD NEW versions")
        old, new = args.versions
        paths = sorted(fixture_paths())

    changes = {}
    for path in paths:
        wrapper, data = unpack(path, (ROOT / path).read_bytes())
        updated = renumber(path, data, old, new, allow_new=not full)
        if updated != data:
            changes[path] = pack(path, wrapper, updated)
    for path, data in changes.items():
        (ROOT / path).write_bytes(data)
    if full:
        verify(base, paths, old, new)
    else:
        print(f"refreshed {len(changes)} current-rule fixtures; historical saves untouched")


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        raise SystemExit(str(error)) from error
