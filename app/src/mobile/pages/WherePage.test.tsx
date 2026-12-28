// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';
import { FixtureClient } from '../../test/fixtureEngine';
import { useGame } from '../../store';
import type { BuildSite } from '../../whereToBuild';
import { siteLine, WherePage } from './WherePage';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function site(overrides: Partial<BuildSite> = {}): BuildSite {
  return {
    cityId: 1,
    name: 'Memphis',
    state: 'ready',
    turns: 12,
    stored: 0,
    banked: 0,
    cost: 360,
    reason: null,
    replaces: null,
    idle: false,
    position: null,
    pending: false,
    short: false,
    busy: false,
    waits: false,
    ...overrides,
  };
}

describe('WherePage siteLine (#2650)', () => {
  it('shows both saved progress and what the switch pauses when both apply', () => {
    expect(siteLine(site({ stored: 120, banked: 120, replaces: 'Royal Granary' }), 360))
      .toBe('12 turns · 120\u00a0of\u00a0360\u00a0kept · pauses Royal Granary');
    expect(siteLine(site({ stored: 17, banked: 0, replaces: 'Spearman' }), 360))
      .toBe('12 turns · 17\u00a0of\u00a0360\u00a0carried\u00a0over · pauses Spearman');
  });

  it('keeps single-state labels concise when nothing is paused or kept', () => {
    expect(siteLine(site({ stored: 120, banked: 120, idle: true }), 360))
      .toBe('12 turns · 120\u00a0of\u00a0360\u00a0kept · city is idle');
    expect(siteLine(site({ replaces: 'Walls' }), 360))
      .toBe('12 turns · pauses Walls');
    expect(siteLine(site({ state: 'queued', position: 2, replaces: 'Granary' }), 360))
      .toBe('12 turns · queued #2 · pauses Granary');
    expect(siteLine(site({ state: 'building' }), 360))
      .toBe('12 turns · building it now');
    expect(siteLine(site({ waits: true, stored: 120, banked: 120 }), 360))
      .toBe('Waits for the Royal Tomb · 120\u00a0of\u00a0360\u00a0kept');
  });
});

describe('WherePage rendered rows', () => {
  let root: Root | null = null;
  let host: HTMLElement | null = null;

  afterEach(() => {
    if (root) act(() => root!.unmount());
    root = null;
    host?.remove();
    host = null;
    useGame.setState({ orders: [[]], seat: 0 });
  });

  it('renders both saved progress and "pauses X" on a busy city row with banked progress', async () => {
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
    client.endTurn({});
    const view = client.view(0);
    const city = view.cities.find((c) => c.owner === view.me)!;
    const university = { kind: 'Building', building: 'University' } as const;
    const granary = { kind: 'Building', building: 'Granary' } as const;
    const baseOpt = city.detail!.options[0]!;
    view.research.known = [...view.research.known, 'Education'];
    city.detail!.producing = granary;
    city.detail!.unavailable = (city.detail!.unavailable ?? []).filter((u) => !(u.item.kind === 'Building' && u.item.building === 'University'));
    city.detail!.options = [
      ...city.detail!.options.filter((o) => !(o.item.kind === 'Building' && o.item.building === 'University')),
      { ...baseOpt, item: university, cost: 360, production_stored: 120, production_banked: 120, turns: 12 },
    ];
    useGame.setState({ views: [view], seat: 0, orders: [[]] });

    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => root!.render(<WherePage item={university} here={city.id} view={view} onClose={() => {}} />));

    const row = host.querySelector(`[data-testid="where-row"][data-city="${city.id}"]`)!;
    expect(row.textContent).toContain('120\u00a0of\u00a0360\u00a0kept');
    expect(row.textContent).toContain('pauses Royal Granary');
  });
});
