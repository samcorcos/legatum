"""Verify retained bounded traces/outcomes against the published sample (stdlib only)."""
import gzip
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
WINDOWS = {7102: (290, 294), 7105: (122, 132), 7110: (283, 286), 7149: (261, 264)}


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def indexed(path):
    return {(r['seed'], r['arm']): r for r in rows(path)}


on = indexed(ROOT / 'on-outcomes.jsonl')
assert on == indexed(ROOT / 'off-outcomes.jsonl'), 'trace changed outcomes'
published = indexed(ROOT.parent / 'full-games-7101-7400.jsonl')
manifest = {
    (r['seed'], r['arm']): r for r in json.loads((ROOT / 'validation.json').read_text())
}
assert len(on) == 8
for (seed, arm), result in on.items():
    assert {k: result[k] for k in published[seed, arm]} == published[seed, arm]
    index = ('baseline', 'candidate').index(arm)
    raw = gzip.decompress((ROOT / f'arm-{index}-seed-{seed}.jsonl.gz').read_bytes())
    assert hashlib.sha256(raw).hexdigest() == manifest[seed, arm]['trace_sha256']
    trace = [json.loads(line) for line in raw.splitlines()]
    first, last = WINDOWS[seed]
    assert [r['turn'] for r in trace] == list(range(first, min(last + 1, result['end_turn'])))
    assert len(trace) == manifest[seed, arm]['trace_rows']
    for row in trace:
        assert (row['seed'], row['arm'], row['seat']) == (seed, arm, result['seat'])
        assert row['planning_view']['turn'] == row['turn']
        assert row['planning_view']['me'] == row['seat']
        assert row['brain_orders'] == row['submitted_orders']
print('PASS: eight paired outcomes, published projection, hashes, windows, views and orders')
