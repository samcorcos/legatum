// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CampaignCard } from './Campaigns';
import { CampaignSection as MobileCampaignSection } from '../mobile/campaigns/Campaigns';
import { addCampaignOrders, effectiveCampaignMaintain, pruneOrphanedCampaignMaintain, setCampaign } from '../campaigns';
import { setUnitOrder } from '../orders';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import type { CityView, Order, PlayerView, UnitView } from '../types';

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

async function setupCampaign(opts: {
  mobilization: boolean;
  maintain?: boolean;
  canMaintain?: boolean;
  blocker?: string | null;
  suppliersPaused?: boolean;
}) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Germany', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  view.rule_experiments = opts.mobilization ? { mobilization: true } : {};
  const target: CityView = view.cities.find((c) => c.owner !== 0)!;
  const ownCity: CityView = view.cities.find((c) => c.owner === 0)!;
  const unit: UnitView = view.units.find((u) => u.owner === 0 && u.military)!;
  unit.campaign = target.id;
  view.campaigns = [{
    city: target.id,
    started: 1,
    lost: 1,
    gathered: true,
    prepared_left: 1,
    maintain: opts.maintain ?? false,
    can_maintain: opts.canMaintain ?? true,
    maintain_blocker: opts.blocker ?? null,
    target_composition: opts.maintain ? [['Infantry', 2], ['Tank', 1]] : [],
    missing_units: opts.maintain ? [['Tank', 1]] : [],
    reinforcing_cities: [],
    explicit_suppliers: Boolean(opts.suppliersPaused),
    suppliers_paused: Boolean(opts.suppliersPaused),
  }];
  const editOrders = vi.fn((fn: (orders: Order[], v: PlayerView) => Order[]) => {
    const s = useGame.getState();
    const cur = s.orders[s.seat] ?? [];
    useGame.setState({ orders: [fn(cur, view)] });
  });
  useGame.setState({
    client,
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    seat: 0,
    editOrders: editOrders as never,
  });
  return { view, unit, target, ownCity };
}

describe('Campaign Maintain UI', () => {
  it('hides Maintain controls when mobilization experiment is off', async () => {
    const { view, unit } = await setupCampaign({ mobilization: false });
    act(() => root.render(<CampaignCard view={view} unit={unit} />));
    expect(container.querySelector('[data-testid="campaign-maintain"]')).toBeNull();
  });

  it('shows normalized blocker when Mass Mobilisation is not yet researched', async () => {
    const { view, unit } = await setupCampaign({
      mobilization: true,
      maintain: false,
      canMaintain: false,
      blocker: 'Requires Mass Mobilisation',
    });
    act(() => root.render(<CampaignCard view={view} unit={unit} />));
    const toggle = container.querySelector<HTMLInputElement>('[data-testid="campaign-maintain-toggle"]')!;
    expect(toggle.disabled).toBe(true);
    expect(container.querySelector('[data-testid="campaign-maintain-blocker"]')?.textContent).toBe('Needs Mass Mobilisation.');
  });

  it('toggles Maintain this force, displays target vs missing composition, and lets player select supplier cities', async () => {
    const { view, unit, target, ownCity } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
    });
    const render = () => act(() => root.render(<CampaignCard view={view} unit={unit} />));
    render();

    // Germany's Tank is named Panzer (faction-aware unit name).
    expect(container.querySelector('[data-testid="campaign-maintain-target"]')?.textContent).toContain('2 Infantry, 1 Panzer');
    expect(container.querySelector('[data-testid="campaign-maintain-missing"]')?.textContent).toContain('Still to queue');
    expect(container.querySelector('[data-testid="campaign-maintain-missing"]')?.textContent).toContain('1 Panzer');

    // Select a specific supplier city.
    const supCheckbox = container.querySelector<HTMLInputElement>(`[data-testid="campaign-supplier-${ownCity.id}"]`)!;
    act(() => { supCheckbox.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: true, suppliers: [ownCity.id] },
    ]);

    // Turn Maintain off.
    const toggle = container.querySelector<HTMLInputElement>('[data-testid="campaign-maintain-toggle"]')!;
    act(() => { toggle.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: false },
    ]);
  });

  it('shows paused warning when explicit suppliers were lost and recovers to automatic supply on click', async () => {
    const { view, unit, target } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
      suppliersPaused: true,
    });
    const render = () => act(() => root.render(<CampaignCard view={view} unit={unit} />));
    render();

    const paused = container.querySelector('[data-testid="campaign-suppliers-paused"]')!;
    expect(paused).not.toBeNull();
    expect(paused.textContent).toContain('Replacement supply paused');
    act(() => { paused.querySelector<HTMLButtonElement>('button')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: true },
    ]);
  });

  it('restores standing explicit suppliers and paused state when toggling Maintain off then back on', async () => {
    const { view, unit, target, ownCity } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
      suppliersPaused: true,
    });
    // Standing explicit supplier + paused state.
    view.campaigns![0]!.reinforcing_cities = [ownCity.id];
    view.campaigns![0]!.explicit_suppliers = true;

    const render = () => act(() => root.render(<CampaignCard view={view} unit={unit} />));
    render();

    const toggle = container.querySelector<HTMLInputElement>('[data-testid="campaign-maintain-toggle"]')!;
    act(() => { toggle.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: false },
    ]);

    // Toggling back ON must undo the pending disable, preserving standing suppliers and paused state!
    act(() => { container.querySelector<HTMLInputElement>('[data-testid="campaign-maintain-toggle"]')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([]);
    const state = effectiveCampaignMaintain(view, useGame.getState().orders[0], target.id);
    expect(state.maintain).toBe(true);
    expect(state.suppliers).toEqual([ownCity.id]);
    expect(state.explicitSuppliers).toBe(true);
    expect(state.suppliersPaused).toBe(true);
  });

  it('prunes orphaned SetCampaignMaintain when all members get manual orders or a pending join is cancelled', async () => {
    const { view, unit, target, ownCity } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
    });
    // 1. Standing campaign with pending supplier edit + manual SkipUnit on its sole member.
    const withMaintain: Order[] = [
      { type: 'SetCampaignMaintain', city: target.id, maintain: true, suppliers: [ownCity.id] },
    ];
    const manualOrder = setUnitOrder(withMaintain, { type: 'SkipUnit', unit: unit.id });
    expect(pruneOrphanedCampaignMaintain(view, manualOrder).some((o) => o.type === 'SetCampaignMaintain')).toBe(false);
    const planned = await addCampaignOrders(view, manualOrder);
    expect(planned.some((o) => o.type === 'SetCampaignMaintain')).toBe(false);
    expect(planned).toContainEqual({ type: 'SetCampaign', unit: unit.id, city: null });

    // 2. Pending join cancelled via removing the SetCampaign order also prunes Maintain.
    unit.campaign = null;
    view.campaigns = [];
    const joined = setCampaign([], view, [unit.id], target.id);
    const joinedMaintain: Order[] = [
      ...joined,
      { type: 'SetCampaignMaintain', city: target.id, maintain: true },
    ];
    const withoutJoin = joinedMaintain.filter((o) => o.type !== 'SetCampaign');
    expect(pruneOrphanedCampaignMaintain(view, withoutJoin)).toEqual([]);
  });

  it('labels empty replacement deficit as Still to queue: None rather than Full strength while replacements build', async () => {
    const { view, unit } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
    });
    // Target is 2 Infantry, 2 Panzer; 3 units alive + 1 Panzer under construction -> core reports missing_units: [].
    view.campaigns![0]!.target_composition = [['Infantry', 2], ['Tank', 2]];
    view.campaigns![0]!.missing_units = [];

    act(() => root.render(<CampaignCard view={view} unit={unit} />));
    const row = container.querySelector('[data-testid="campaign-maintain-missing"]')!;
    expect(row.textContent).toContain('Still to queue');
    expect(row.textContent).toContain('None');
    expect(row.textContent).not.toContain('Full strength');
  });

  it('exposes Maintain, suppliers, and turning Maintain off without leaving the campaign on the phone unit page', async () => {
    const { view, unit, target, ownCity } = await setupCampaign({
      mobilization: true,
      maintain: true,
      canMaintain: true,
    });
    view.campaigns![0]!.target_composition = [['Infantry', 2], ['Tank', 2]];
    view.campaigns![0]!.missing_units = [];
    const render = () => act(() => root.render(<MobileCampaignSection view={view} unit={unit} onClose={vi.fn()} />));
    render();

    expect(container.querySelector('[data-testid="campaign-maintain-missing"]')?.textContent).toContain('Still to queue');
    expect(container.querySelector('[data-testid="campaign-maintain-missing"]')?.textContent).toContain('None');
    expect(container.querySelector('[data-testid="campaign-maintain-missing"]')?.textContent).not.toContain('Full strength');

    // Expand Suppliers and choose an explicit supplier city.
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="campaign-suppliers-toggle"]')!.click(); });
    render();
    act(() => { container.querySelector<HTMLButtonElement>(`[data-testid="campaign-supplier-${ownCity.id}"]`)!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: true, suppliers: [ownCity.id] },
    ]);

    // Turning Maintain off keeps the unit in the campaign (no SetCampaign leave/call-off order).
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="campaign-maintain-toggle"]')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([
      { type: 'SetCampaignMaintain', city: target.id, maintain: false },
    ]);
    expect(useGame.getState().orders[0].some((o) => o.type === 'SetCampaign')).toBe(false);
  });
});
