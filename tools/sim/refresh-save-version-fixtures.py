#!/usr/bin/env python3
"""Refresh checked-in current-rule test positions after RULES_VERSION changes.

Usage: python3 tools/sim/refresh-save-version-fixtures.py OLD NEW [OLD_EDITION NEW_EDITION]

The second pair is for a new `missions::EDITION`. A position with a mission in it is refused then:
its progress belongs to the old trees.

Only .current copies, the three playtest3 combat positions, and shipped scenario
positions are touched. Original user saves and explicit old-save refusal fixtures
stay intact. This is an offline fixture update, not a save migration in the game.
Run rehash_scenarios afterward to refresh and verify scenario state hashes.
"""

import base64
import gzip
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]


def replace_version(raw: bytes, old: int, new: int) -> tuple[bytes, int]:
    pattern = re.compile(rb'(?P<prefix>\\?"save_version\\?"\s*:\s*)' + str(old).encode() + rb'(?=[,}])')
    return pattern.subn(lambda match: match['prefix'] + str(new).encode(), raw)


def replace_edition(raw: bytes, old: int, new: int) -> bytes:
    if old == new:
        return raw
    if b'base_population' in raw:
        raise ValueError('a mission of the old trees is recorded here')
    pattern = re.compile(rb'(?P<prefix>\\?"mission_edition\\?"\s*:\s*)' + str(old).encode() + rb'(?=[,}])')
    return pattern.sub(lambda match: match['prefix'] + str(new).encode(), raw)


def main() -> None:
    if len(sys.argv) not in (3, 5):
        raise SystemExit("usage: refresh-save-version-fixtures.py OLD NEW [OLD_EDITION NEW_EDITION]")
    old, new, *editions = map(int, sys.argv[1:])
    edition = tuple(editions or (0, 0))
    if old == new:
        raise SystemExit("versions must differ")
    roots = [ROOT / 'crates/wasm/tests/fixtures', ROOT / 'app/e2e/saves', ROOT / 'app/src/test/fixtures']
    files = sorted(p for root in roots for p in root.rglob('*')
                   if p.is_file() and ('.current.' in p.name or p.name.startswith('playtest3-g')))
    changed = 0
    for path in files:
        compressed = path.suffix == '.gz'
        raw = gzip.decompress(path.read_bytes()) if compressed else path.read_bytes()
        updated, count = replace_version(raw, old, new)
        if count == 0:
            continue
        updated = replace_edition(updated, *edition)
        # Parse the wrapper or state before writing it back.
        json.loads(updated)
        path.write_bytes(gzip.compress(updated, mtime=0) if compressed else updated)
        print(f'{path.relative_to(ROOT)}: {count} state version(s)')
        changed += 1

    scenarios = sorted((ROOT / 'scenarios').rglob('*.json'))
    for path in scenarios:
        raw = path.read_text()
        document = json.loads(raw)
        encoded = document.get('state')
        if not isinstance(encoded, dict):
            continue
        data = encoded['data']
        state = (gzip.decompress(base64.b64decode(data)) if encoded['encoding'] == 'gzip-base64'
                 else data.encode())
        updated, count = replace_version(state, old, new)
        if count == 0 and replace_version(state, new, new)[1] == 1:
            continue  # merged from a branch that already bumped to NEW
        if count != 1:
            raise ValueError(f'{path}: expected one embedded state version {old}, got {count}')
        updated = replace_edition(updated, *edition)
        json.loads(updated)
        new_data = (base64.b64encode(gzip.compress(updated, mtime=0)).decode()
                    if encoded['encoding'] == 'gzip-base64' else updated.decode())
        path.write_text(raw.replace(data, new_data, 1))
        print(f'{path.relative_to(ROOT)}: embedded state version')
        changed += 1
    print(f'refreshed {changed} current-rule fixtures; historical saves untouched')


if __name__ == '__main__':
    main()
