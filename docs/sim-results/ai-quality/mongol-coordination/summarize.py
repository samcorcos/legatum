#!/usr/bin/env python3
"""Summarize private decision-audit output without copying archive identifiers or orders."""
import argparse
import json
import math
import statistics
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('audit_directory', type=Path)
    args = parser.parse_args()
    fidelity = json.loads((args.audit_directory / 'fidelity.json').read_text())
    if fidelity['hash_mismatches'] or fidelity['ai_strategic_order_mismatches']:
        raise SystemExit('Refusing to summarize a divergent replay')
    rows = [json.loads(line) for line in (args.audit_directory / 'value.jsonl').read_text().splitlines()]
    print('| Turn | Paired salts | Cities difference | VP difference (approx. 95% interval) | Wins recorded / Hard |')
    print('| --- | ---: | ---: | ---: | ---: |')
    for turn in sorted({r['turn'] for r in rows}):
        arms = {arm: {r['salt']: r['h'][-1] for r in rows if r['turn'] == turn and r['arm'] == arm}
                for arm in ('rec', 'alt')}
        if arms['rec'].keys() != arms['alt'].keys() or len(arms['rec']) < 2:
            raise SystemExit('Unpaired or insufficient salts')
        if any(v['h'] != 162 for arm in arms.values() for v in arm.values()):
            raise SystemExit('Expected the explicit T162 horizon')
        salts = sorted(arms['rec'])
        vp = [arms['rec'][s]['vp'] - arms['alt'][s]['vp'] for s in salts]
        cities = [arms['rec'][s]['cities'] - arms['alt'][s]['cities'] for s in salts]
        mean = statistics.mean(vp)
        half = 1.96 * statistics.stdev(vp) / math.sqrt(len(salts))
        wins = [sum(v['won'] for v in arms[a].values()) for a in ('rec', 'alt')]
        print(f'| {turn} | {len(salts)} | {statistics.mean(cities):+.2f} | {mean:+.2f} [{mean-half:.2f}, {mean+half:.2f}] | {wins[0]} / {wins[1]} |')
    print(f"Runs: {len(rows)}; unfinished: {sum(not r['h'][-1]['finished'] for r in rows)}; "
          f"invalid continuation orders: {sum(r['continuation_invalid_orders'] for r in rows)}.")


if __name__ == '__main__':
    main()
