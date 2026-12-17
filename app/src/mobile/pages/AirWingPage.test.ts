import { describe, expect, it } from 'vitest';
import { pageOverflow } from './AirWingPage';
import type { Orb } from '../trays/unitOrbs';

const orb = (key: string, disabled = false): Orb => ({ key, label: key, icon: 'mark-move', onClick: () => {}, disabled });

describe('the air wing page lists the tray overflow once (PR 2145 review)', () => {
  it('drops the Rebase orb when the page lists Rebase rows by city', () => {
    const rest = [orb('recon'), orb('rebase')];
    expect(pageOverflow(rest, true).map((o) => o.key)).toEqual(['recon']);
  });

  it('keeps the Rebase orb when there are no Rebase rows, and drops disabled orders', () => {
    expect(pageOverflow([orb('recon', true), orb('rebase')], false).map((o) => o.key)).toEqual(['rebase']);
  });
});
