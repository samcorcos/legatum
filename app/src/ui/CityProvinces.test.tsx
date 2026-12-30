// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CityPanel } from './CityPanel';
import { CitiesOverview } from './CitiesOverview';
import { endTurnPrimaryLabel } from './EndTurnConfirmation';
import { advisorSuggestion } from './advisorModel';
import { targetElement } from './Advisor';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { cityPlansFor } from '../map/orderMarks';
import { bannerMeters } from '../map/render';
import { cityAutomationFocus, storedCityAutomationFocus } from '../automation';
import { cityRows } from '../citiesOverview';
import { setProductionQueue } from '../orders';
import { programmeSummary, provinceWillScheduleBuild } from '../provinces';
import { handleGameKey } from '../screens/gameKeyHandler';
import { pendingDecisions } from '../turnFlow';
import { cityProductionWarning, idleCitiesNeedingProduction } from './forecastWarnings';
import { decisionRows } from '../mobile/sheets/turnRows';
import { cityList, needYou } from '../mobile/pages/empireLists';
import { CityPage } from '../mobile/pages/CityPage';
import { CityTray } from '../mobile/trays/CityTray';
import { cityNow } from '../mobile/trays/cityCards';
import type { CityView, Order, PlayerView } from '../types';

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

async function setupView(): Promise<{ view: PlayerView; city: CityView }> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Germany', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  view.rule_experiments = { ...(view.rule_experiments ?? {}), provinces: true };
  const city = view.cities.find((c) => c.owner === 0)!;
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
  return { view, city };
}

describe('Provinces & Conquest Disposition UI', () => {
  it('renders Option B2 abstracted member city view and reveals build picker on explicit manual override', async () => {
    const { view, city } = await setupView();
    const seat: CityView = {
      ...city,
      id: 99,
      name: 'Berlin',
      is_capital: true,
      detail: { ...city.detail!, province_seat: true, province_of: null },
    };
    const member: CityView = {
      ...city,
      id: 100,
      name: 'Hamburg',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        province_seat: false,
        province_of: seat.id,
        province_manual_override: false,
        annex_remaining_production: 120,
        province_scheduled_programmes: ['Develop', 'Industrialize'],
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Berlin',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Granary', 'Workshop'],
      remaining_pattern_production: 120,
      estimated_turns: 4,
      manual_overrides: [],
    }];

    const render = () => act(() => root.render(<CityPanel city={member} view={view} />));
    render();

    expect(container.querySelector('[data-testid="city-province-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="province-member-programme"]')?.textContent).toBe('Develop');
    expect(container.querySelector('[data-testid="province-member-build"]')?.textContent).toContain('Picks at turn end');
    // Option B2 abstracted default: individual build picker is hidden!
    expect(container.querySelector('.production-choose-block')).toBeNull();
    // Idle province-managed member should not trigger Choose production nag (only the idle Seat would).
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).not.toContain(member.id);

    // Opt-in manual override reveals the full city build picker.
    const toggle = container.querySelector<HTMLButtonElement>('[data-testid="province-override-toggle"]')!;
    expect(toggle.textContent).toBe('Manage city manually');
    act(() => { toggle.click(); });
    render();

    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityProvinceOverride', city: member.id, manual: true }]);
    expect(container.querySelector('.production-choose-block')).not.toBeNull();
    expect(container.querySelector('[data-testid="province-override-toggle"]')?.textContent).toBe('Return to province');

    // Returning to province hides the picker again and clears the pending override order.
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-override-toggle"]')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(container.querySelector('.production-choose-block')).toBeNull();
  });

  it('lets a Provincial Seat switch standing programmes and shows Pattern, ETA, and members', async () => {
    const { view, city } = await setupView();
    const member: CityView = {
      ...city,
      id: 101,
      name: 'Munich',
      is_capital: false,
      detail: { ...city.detail!, province_of: city.id, province_manual_override: true },
    };
    city.detail!.province_seat = true;
    view.cities = [city, member];
    view.provinces = [{
      seat: city.id,
      name: city.name,
      programme: 'Develop',
      members: [member.id],
      pattern: ['Granary', 'Library'],
      remaining_pattern_production: 180,
      estimated_turns: 6,
      manual_overrides: [member.id],
    }];

    const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
    render();

    expect(container.querySelector('[data-testid="province-seat-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="province-pattern"]')?.textContent).toContain('Granary');
    expect(container.querySelector('[data-testid="province-eta"]')?.textContent).toContain('~6 turns');
    expect(container.querySelector(`[data-testid="province-member-${member.id}"]`)?.textContent).toContain('Munich · Manual');

    act(() => {
      container.querySelector<HTMLButtonElement>('[data-testid="province-programme-fortify"]')!.click();
    });
    render();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceProgramme', seat: city.id, programme: 'Fortify' }]);
    expect(container.querySelector('[data-testid="province-programme-summary"]')?.textContent).toBe('Builds available defences, then matches the Seat’s Pattern.');
  });

  it('offers Establish Provincial Seat on eligible Feudalism + Roadworks city', async () => {
    const { view, city } = await setupView();
    view.research.known = [...view.research.known, 'Feudalism'];
    city.detail!.buildings = [...city.detail!.buildings, 'Roadworks'];
    city.detail!.province_seat = false;
    city.detail!.province_of = null;

    const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
    render();

    const btn = container.querySelector<HTMLButtonElement>('[data-testid="province-establish-seat"]')!;
    expect(btn).not.toBeNull();
    act(() => { btn.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceSeat', city: city.id, active: true }]);
    expect(container.querySelector('[data-testid="province-seat-card"]')).not.toBeNull();
  });

  it('shows Conquest Disposition card for Pending cities, wires turn decisions, and hides build picker', async () => {
    const { view, city } = await setupView();
    city.is_capital = false;
    city.original_capital = false;
    city.founder = 1;
    city.detail!.captured = true;
    city.detail!.disposition = 'Pending';
    city.detail!.annex_remaining_production = 90;
    city.detail!.producing = null;

    const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
    render();

    expect(container.querySelector('[data-testid="conquest-disposition-card"]')).not.toBeNull();
    expect(container.querySelector('.production-choose-block')).toBeNull();
    // Unanswered Pending city appears in pendingDecisions.
    expect(pendingDecisions(view, []).some((d) => d.kind === 'city' && d.id === city.id && d.disposition)).toBe(true);

    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="disposition-occupy"]')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityDisposition', city: city.id, disposition: 'Occupy' }]);
    expect(container.querySelector('[data-testid="disposition-queued"]')?.textContent).toContain('Occupy');
    // Answered Pending city leaves pendingDecisions.
    expect(pendingDecisions(view, useGame.getState().orders[0]).some((d) => d.kind === 'city' && d.disposition)).toBe(false);
  });

  it('shows Occupied Outpost card with garrison status, Annex/Raze actions, and never draws a red Build banner', async () => {
    const { view, city } = await setupView();
    city.is_capital = false;
    city.original_capital = false;
    city.founder = 1;
    city.detail!.captured = true;
    city.detail!.disposition = 'Occupied';
    city.detail!.producing = null;
    // Remove own units from city tile first -> Ungarrisoned.
    view.units = view.units.filter((u) => !(u.pos.q === city.pos.q && u.pos.r === city.pos.r));

    const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
    render();

    expect(container.querySelector('[data-testid="occupied-outpost-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="outpost-badge"]')?.textContent).toBe('Occupied Outpost');
    expect(container.querySelector('[data-testid="outpost-garrison-status"]')?.textContent).toContain('Ungarrisoned');
    expect(container.querySelector('.production-choose-block')).toBeNull();

    // Critical Astra R3 map banner regression check: Occupied & Pending NEVER draw a red Build banner.
    const occMeters = bannerMeters(city, 'Germany');
    expect(occMeters).toEqual([expect.objectContaining({ text: 'Outpost', paused: true })]);
    expect(occMeters.some((m) => m.text === 'Build' && m.bad)).toBe(false);

    const pendCity: CityView = { ...city, detail: { ...city.detail!, disposition: 'Pending' } };
    const pendMeters = bannerMeters(pendCity, 'Germany');
    expect(pendMeters).toEqual([expect.objectContaining({ text: 'Decide', bad: true })]);
    expect(pendMeters.some((m) => m.text === 'Build')).toBe(false);

    // Click Annex on Occupied outpost.
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="outpost-annex"]')!.click(); });
    render();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityDisposition', city: city.id, disposition: 'Annex' }]);
  });

  it('says what razing an occupied city costs before the click, and lets it be stopped', async () => {
    const { view, city } = await setupView();
    view.rule_experiments = { ...view.rule_experiments, limited_wars: true };
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, conquests: [], wars: [] } as never;
    Object.assign(city, { is_capital: false, original_capital: false, founder: 1, population: 3, occupied_from: 1, occupation_lock: 1 });
    Object.assign(city.detail!, { captured: true, disposition: 'Occupied', producing: null, raze_blocker: undefined });
    const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
    render();
    const button = (name: string) => [...container.querySelectorAll('button')].find((b) => b.textContent === name)!;
    expect(container.querySelector('[data-testid="occupied-city-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('counts as 1 conquest');
    expect(container.textContent).not.toContain('Food, Gold and Science continue');
    act(() => { button('Raze city').click(); });
    const confirm = container.querySelector('[data-testid="raze-confirm"]')!.textContent!;
    for (const said of ['destroyed in 3 turns', 'Your army must hold it', 'sign Peace first', 'no land and no VP', 'Neighbours count it as a conquest', 'Your conquests: 0 → 1']) {
      expect(confirm).toContain(said);
    }
    expect(confirm).not.toContain('Growth stops');
    // Peace due this turn: only one population burns, for its Gold, and nothing is conquered.
    const wars = [{ enemy: view.players[1]!.team, mine: { total: 100 }, theirs: { total: 0 }, ends_turn: view.turn }];
    const peace = structuredClone(view);
    peace.diplomacy.limited!.wars = wars as never;
    act(() => root.render(<CityPanel city={peace.cities.find((c) => c.id === city.id)!} view={peace} />));
    const cut = container.querySelector('[data-testid="raze-confirm"]')!.textContent!;
    expect(cut).toContain(`Peace comes at the end of turn ${view.turn}, before the city is gone. It loses 1 population.`);
    expect(cut).toContain('+10 Gold in all');
    expect(cut).not.toContain('conquest');
    render();
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="raze-confirm-go"]')!.click(); });
    expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: true }]);
    city.razing = true;
    useGame.setState({ orders: [[]] });
    render();
    expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('your army must stay');
    act(() => { button('Stop razing').click(); });
    expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: false }]);
  });

  it('requires inline Raze loss confirmation with Keep it focus, Escape cancel, and Undo on both Pending and Occupied cards', async () => {
    const { view, city } = await setupView();
    city.is_capital = false;
    city.original_capital = false;
    city.founder = 1;
    city.population = 1;
    city.detail!.captured = true;
    city.detail!.producing = null;
    city.detail!.buildings = ['Library'];

    for (const disp of ['Pending', 'Occupied'] as const) {
      city.detail!.disposition = disp;
      useGame.setState({ orders: [[]] });
      const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
      render();

      const razeBtn = container.querySelector<HTMLButtonElement>(
        disp === 'Pending' ? '[data-testid="disposition-raze"]' : '[data-testid="outpost-raze"]',
      )!;
      act(() => { razeBtn.click(); });
      render();
      // Clicking Raze must NOT commit immediately; it opens the shared loss confirmation with Keep it focused.
      expect(useGame.getState().orders[0]).toEqual([]);
      const confirmBox = container.querySelector('[data-testid="raze-confirm"]');
      expect(confirmBox).not.toBeNull();
      expect(confirmBox?.textContent).toContain('destroyed at the end of this turn');
      expect(document.activeElement).toBe(container.querySelector('[data-testid="raze-keep"]'));

      // Keep it cancels cleanly.
      act(() => { container.querySelector<HTMLButtonElement>('[data-testid="raze-keep"]')!.click(); });
      render();
      expect(container.querySelector('[data-testid="raze-confirm"]')).toBeNull();
      expect(useGame.getState().orders[0]).toEqual([]);

      // Re-open and dismiss with Escape.
      act(() => {
        container.querySelector<HTMLButtonElement>(
          disp === 'Pending' ? '[data-testid="disposition-raze"]' : '[data-testid="outpost-raze"]',
        )!.click();
      });
      render();
      expect(container.querySelector('[data-testid="raze-confirm"]')).not.toBeNull();
      act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
      render();
      expect(container.querySelector('[data-testid="raze-confirm"]')).toBeNull();
      expect(useGame.getState().orders[0]).toEqual([]);

      // Re-open and confirm Raze, then Undo.
      act(() => {
        container.querySelector<HTMLButtonElement>(
          disp === 'Pending' ? '[data-testid="disposition-raze"]' : '[data-testid="outpost-raze"]',
        )!.click();
      });
      render();
      act(() => { container.querySelector<HTMLButtonElement>('[data-testid="raze-confirm-go"]')!.click(); });
      render();
      expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityDisposition', city: city.id, disposition: 'Raze' }]);
      expect(container.querySelector('[data-testid="disposition-queued"]')?.textContent).toContain('Raze');

      act(() => { container.querySelector<HTMLButtonElement>('[data-testid="disposition-queued"] button')!.click(); });
      render();
      expect(useGame.getState().orders[0]).toEqual([]);
    }
  });

  it('keeps queued Annex on an Occupied outpost from drawing a red Build banner', async () => {
    const { view, city } = await setupView();
    city.is_capital = false;
    city.original_capital = false;
    city.founder = 1;
    city.detail!.captured = true;
    city.detail!.disposition = 'Occupied';
    city.detail!.producing = null;

    const orders: Order[] = [{ type: 'SetCityDisposition', city: city.id, disposition: 'Annex' }];
    const plan = cityPlansFor(view, orders).get(city.id);
    expect(plan?.pendingDisposition).toBe('Annex');
    const meters = bannerMeters(plan!.city, 'Germany', null, null, null, plan!.growth, false, plan!.pendingDisposition);
    expect(meters).toEqual([expect.objectContaining({ text: 'Annex', paused: true })]);
    expect(meters.some((m) => m.text === 'Build')).toBe(false);
  });

  it('handles returning a saved manual member to its province, clears Seat Manual chip, omits aggregate ETA on member, and allows Make Seat', async () => {
    const { view, city } = await setupView();
    view.research.known = [...view.research.known, 'Feudalism'];
    const seat: CityView = {
      ...city,
      id: 99,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, province_seat: true, province_of: null, buildings: ['Roadworks'] },
    };
    const member: CityView = {
      ...city,
      id: 100,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        buildings: ['Roadworks'],
        province_seat: false,
        province_of: seat.id,
        province_manual_override: true,
        annex_remaining_production: 120,
        province_scheduled_programmes: ['Develop'],
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Workshop'],
      remaining_pattern_production: 240,
      estimated_turns: 8,
      manual_overrides: [member.id],
    }];

    // While standing manual, member needs production and Seat shows "Agra · Manual".
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).toContain(member.id);
    const renderMember = () => act(() => root.render(<CityPanel city={member} view={view} />));
    renderMember();
    // Member card shows only its own remaining Production (not Seat's ~8t aggregate ETA), and offers Make Seat!
    expect(container.querySelector('[data-testid="province-member-pattern"]')?.textContent).not.toContain('~8t');
    expect(container.querySelector('[data-testid="province-establish-seat"]')).not.toBeNull();

    // Click "Return to province": member immediately leaves idleCitiesNeedingProduction and Seat chip clears "· Manual"!
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-override-toggle"]')!.click(); });
    const orders = useGame.getState().orders[0];
    expect(orders).toEqual([{ type: 'SetCityProvinceOverride', city: member.id, manual: false }]);
    expect(idleCitiesNeedingProduction(view, orders).map((c) => c.id)).not.toContain(member.id);

    act(() => root.render(<CityPanel city={seat} view={view} />));
    expect(container.querySelector(`[data-testid="province-member-${member.id}"]`)?.textContent).toBe('Agra');
  });

  it('excludes Pending/Occupied outposts from CitiesOverview bulk Automate, reports 0 Food, and does not flag province-managed members idle', async () => {
    const { view, city } = await setupView();
    const seat: CityView = {
      ...city,
      id: 1,
      name: 'Delhi',
      detail: { ...city.detail!, producing: { kind: 'Unit', unit: 'Spearman' }, turns_to_complete: 3, production_cost: 60, province_seat: true },
    };
    const member: CityView = {
      ...city,
      id: 2,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        province_of: seat.id,
        province_scheduled_programmes: ['Develop'],
      },
    };
    const outpost: CityView = {
      ...city,
      id: 3,
      name: 'Nicaea',
      is_capital: false,
      population: 3,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        disposition: 'Occupied',
        yields: { ...city.detail!.yields, total: { food: 0, production: 0, gold: 0, science: 0 } },
      },
    };
    const pending: CityView = {
      ...city,
      id: 4,
      name: 'Smyrna',
      is_capital: false,
      population: 2,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        disposition: 'Pending',
        yields: { ...city.detail!.yields, total: { food: 0, production: 0, gold: 0, science: 0 } },
      },
    };
    view.cities = [seat, member, outpost, pending];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: [],
      remaining_pattern_production: 0,
      estimated_turns: null,
      manual_overrides: [],
    }];

    const rows = cityRows(view, []);
    const byName = Object.fromEntries(rows.map((r) => [r.name, r]));
    expect(byName.Agra!.idle).toBe(false);
    expect(byName.Agra!.provinceManaged).toBe(true);
    expect(byName.Nicaea!.idle).toBe(false);
    expect(byName.Nicaea!.automatable).toBe(false);
    expect(byName.Nicaea!.foodNet).toBe(0);
    expect(byName.Smyrna!.idle).toBe(false);
    expect(byName.Smyrna!.automatable).toBe(false);
    expect(byName.Smyrna!.foodNet).toBe(0);

    // CitiesOverview disables checkboxes on outposts and province-managed members; Select All + Automate never sends SetCityAutomation for them.
    useGame.setState({ citiesOpen: true });
    act(() => root.render(<CitiesOverview />));
    const agraCheck = container.querySelector<HTMLInputElement>('input[aria-label="Select Agra"]')!;
    const nicaeaCheck = container.querySelector<HTMLInputElement>('input[aria-label="Select Nicaea"]')!;
    const smyrnaCheck = container.querySelector<HTMLInputElement>('input[aria-label="Select Smyrna"]')!;
    expect(agraCheck.disabled).toBe(true);
    expect(nicaeaCheck.disabled).toBe(true);
    expect(smyrnaCheck.disabled).toBe(true);
    act(() => { container.querySelector<HTMLInputElement>('input[aria-label="Select all cities"]')!.click(); });
    act(() => {
      [...container.querySelectorAll<HTMLButtonElement>('.co-automation button')].find((b) => b.textContent === 'Automate')!.click();
    });
    const automatedIds = useGame.getState().orders[0]
      .filter((o): o is Extract<Order, { type: 'SetCityAutomation' }> => o.type === 'SetCityAutomation')
      .map((o) => o.city);
    expect(automatedIds).not.toContain(member.id);
    expect(automatedIds).not.toContain(outpost.id);
    expect(automatedIds).not.toContain(pending.id);
  });

  it('routes Pending conquered cities to disposition copy in EndTurnConfirmation, Advisor, and Mobile turnRows + CityPage', async () => {
    const { view, city } = await setupView();
    city.is_capital = false;
    city.original_capital = false;
    city.founder = 1;
    city.name = 'Smyrna';
    city.detail!.captured = true;
    city.detail!.disposition = 'Pending';
    city.detail!.producing = null;
    view.cities = [city];

    const decisions = pendingDecisions(view, []);
    const dispDecision = decisions.find((d) => d.kind === 'city' && d.id === city.id);
    expect(dispDecision?.kind === 'city' && dispDecision.disposition).toBe(true);
    expect(endTurnPrimaryLabel(dispDecision, [])).toBe('Decide conquered city');

    const tip = advisorSuggestion(
      { view, orders: [], humans: 1, selection: { kind: 'city', id: city.id }, techOpen: false, placingBuild: null, touch: false },
      ['welcome', 'report', 'cities', 'tableView'],
      [],
    );
    expect(tip?.title).toBe('Decide what to do with Smyrna');
    expect(tip?.why).toContain('Annex, Occupy');

    const mRows = decisionRows(view, decisions, []);
    const cityRow = mRows.find((r) => r.subject === 'Smyrna');
    expect(cityRow?.rest).toBe('conquered');
    expect(cityRow?.sub).toBe('Choose Annex, Occupy, or Raze');

    // Phone CityPage offers Annex, Occupy, and Raze (with loss confirmation) and hides build/automate controls.
    const actStub = { producing: null, queue: [], stop: vi.fn(), moveUp: vi.fn(), remove: vi.fn(), resume: vi.fn(), build: vi.fn(), automate: vi.fn(), cancelBuy: vi.fn(), buyTile: vi.fn() } as never;
    const renderPhone = () => act(() => root.render(<CityPage city={city} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    renderPhone();
    expect(container.querySelector('[data-testid="conquest-disposition-card"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="city-page-production"]')).toBeNull();
    expect(container.querySelector('[data-testid="disposition-annex"]')).not.toBeNull();
    expect(container.querySelector('[data-testid="disposition-occupy"]')).not.toBeNull();
    // Clicking Raze opens phone confirmation instead of committing directly.
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="disposition-raze"] button')!.click(); });
    renderPhone();
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(container.querySelector('[data-testid="raze-confirm"]')).not.toBeNull();
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="raze-confirm-go"]')!.click(); });
    renderPhone();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityDisposition', city: city.id, disposition: 'Raze' }]);
  });

  it('drops redundant empty queue when cancelling a pending build on an idle province member, respects genuine edits, and suppresses contradictory waste warning', async () => {
    const { view, city } = await setupView();
    const spear = { kind: 'Unit' as const, unit: 'Spearman' as const };
    const seat: CityView = {
      ...city,
      id: 99,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, province_seat: true, province_of: null },
    };
    const member: CityView = {
      ...city,
      id: 100,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        idle_production_waste: 12,
        province_seat: false,
        province_of: seat.id,
        province_manual_override: false,
        province_scheduled_programmes: ['Develop'],
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Workshop'],
      remaining_pattern_production: 60,
      estimated_turns: 5,
      manual_overrides: [],
    }];

    // 1. Reverting an initially empty queue drops the redundant SetProductionQueue, so province still schedules!
    const picked = setProductionQueue([], member.id, [spear], []);
    expect(picked).toEqual([{ type: 'SetProductionQueue', city: member.id, queue: [spear] }]);
    const reverted = setProductionQueue(picked, member.id, [], []);
    expect(reverted).toEqual([]);
    expect(provinceWillScheduleBuild(view, member, reverted)).toBe(true);

    // 2. A genuine edit clearing a standing build keeps SetProductionQueue { queue: [] }, and preview respects core's skip!
    const genuineClear = setProductionQueue([], member.id, [], [spear]);
    expect(genuineClear).toEqual([{ type: 'SetProductionQueue', city: member.id, queue: [] }]);
    expect(provinceWillScheduleBuild(view, member, genuineClear)).toBe(false);

    // 2. Returning a saved manual member with idle_production_waste > 0 suppresses the contradictory waste warning.
    member.detail!.province_manual_override = true;
    const returnOrders: Order[] = [{ type: 'SetCityProvinceOverride', city: member.id, manual: false }];
    expect(provinceWillScheduleBuild(view, member, returnOrders)).toBe(true);
    expect(cityProductionWarning(member, returnOrders, 'Germany', view)).toBeNull();
  });

  it('shows accurate phone Cities status and count before and after Occupy, and blocks the I shortcut on outposts', async () => {
    const { view, city } = await setupView();
    const seat: CityView = {
      ...city,
      id: 1,
      name: 'Delhi',
      detail: { ...city.detail!, producing: { kind: 'Unit', unit: 'Spearman' }, turns_to_complete: 3, production_cost: 60, province_seat: true },
    };
    const member: CityView = {
      ...city,
      id: 2,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        province_of: seat.id,
        province_scheduled_programmes: ['Develop'],
      },
    };
    const occupied: CityView = {
      ...city,
      id: 3,
      name: 'Nicaea',
      is_capital: false,
      detail: { ...city.detail!, producing: null, production_queue: [], disposition: 'Occupied' },
    };
    const pending: CityView = {
      ...city,
      id: 4,
      name: 'Smyrna',
      is_capital: false,
      detail: { ...city.detail!, producing: null, production_queue: [], disposition: 'Pending' },
    };
    view.cities = [seat, member, occupied, pending];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: [],
      remaining_pattern_production: 0,
      estimated_turns: null,
      manual_overrides: [],
    }];

    // Phone Cities before choosing Smyrna's disposition: only Smyrna needs attention.
    const before = cityList(view, [], 'build');
    expect(needYou(before)).toBe(1);
    expect(before.find((r) => r.row.name === 'Smyrna')?.doing).toMatchObject({ text: 'Choose disposition', bad: true });
    expect(before.find((r) => r.row.name === 'Agra')?.doing).toMatchObject({ text: 'Province', bad: false });
    expect(before.find((r) => r.row.name === 'Nicaea')?.doing).toMatchObject({ text: 'Outpost', bad: false });

    // After queuing Occupy on Smyrna: 0 cities need attention.
    const afterOrders: Order[] = [{ type: 'SetCityDisposition', city: pending.id, disposition: 'Occupy' }];
    const after = cityList(view, afterOrders, 'build');
    expect(needYou(after)).toBe(0);
    expect(after.find((r) => r.row.name === 'Smyrna')?.doing).toMatchObject({ text: 'Occupy', bad: false });
    expect(after.find((r) => r.row.name === 'Agra')?.doing).toMatchObject({ text: 'Province', bad: false });
    expect(after.find((r) => r.row.name === 'Nicaea')?.doing).toMatchObject({ text: 'Outpost', bad: false });

    // Pressing I on Occupied Nicaea or Pending Smyrna queues nothing; pressing I on annexed Delhi queues Economy.
    useGame.setState({ screen: 'game', orders: [[]], selection: { kind: 'city', id: occupied.id } });
    const press = (key: string) => {
      const ev = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
      Object.defineProperty(ev, 'target', { value: document.body });
      handleGameKey(ev);
    };
    press('i');
    expect(useGame.getState().orders[0]).toEqual([]);

    useGame.setState({ selection: { kind: 'city', id: pending.id } });
    press('I');
    expect(useGame.getState().orders[0]).toEqual([]);

    // Pressing I on a province-managed member also queues nothing.
    useGame.setState({ selection: { kind: 'city', id: member.id } });
    press('i');
    expect(useGame.getState().orders[0]).toEqual([]);

    useGame.setState({ selection: { kind: 'city', id: seat.id } });
    press('i');
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetCityAutomation', city: seat.id, focus: 'Economy' }]);
  });

  it('clears Economy automation on Return to province, and keeps phone tray/page from asking managed cities for a build', async () => {
    const { view, city } = await setupView();
    // 1. Returning a manually overridden member that had Economy automation clears SetCityAutomation.
    const seat: CityView = {
      ...city,
      id: 90,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, province_seat: true, province_of: null },
    };
    const member: CityView = {
      ...city,
      id: 91,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        build_automation: 'Economy',
        province_seat: false,
        province_of: seat.id,
        province_manual_override: true,
        province_scheduled_programmes: ['Develop'],
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Workshop'],
      remaining_pattern_production: 60,
      estimated_turns: 4,
      manual_overrides: [member.id],
    }];
    useGame.setState({ orders: [[]] });
    act(() => root.render(<CityPanel city={member} view={view} />));
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-override-toggle"]')!.click(); });
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetCityProvinceOverride', city: member.id, manual: false });
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetCityAutomation', city: member.id, focus: null });

    // 2. Phone CityTray and CityPage on province-managed Agra say "Delhi picks at turn end", never "Choose what Agra builds".
    member.detail!.province_manual_override = false;
    member.detail!.build_automation = null;
    useGame.setState({ orders: [[]] });
    const actStub = { producing: null, queue: [], stop: vi.fn(), moveUp: vi.fn(), remove: vi.fn(), resume: vi.fn(), build: vi.fn(), automate: vi.fn(), cancelBuy: vi.fn(), buyTile: vi.fn() } as never;
    act(() => root.render(<CityTray city={member} view={view} act={actStub} onDetail={vi.fn()} onPage={vi.fn()} />));
    expect(container.querySelector('[data-testid="city-tray-title"]')?.textContent).toBe('Agra · province');
    expect(container.querySelector('[data-testid="city-province-status"]')?.textContent).toBe('Delhi picks at turn end');

    act(() => root.render(<CityPage city={member} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    expect(container.querySelector('[data-testid="city-page-production"]')?.textContent).toContain('Delhi picks at turn end');
    expect(container.querySelector('[data-testid="city-page-production"]')?.textContent).not.toContain('Choose what Agra builds');
    expect(container.querySelector('[data-testid="city-automate"]')).toBeNull();
  });

  it('ignores saved Economy automation on province-managed members for map, decisions, and phone surfaces both with and without a legal provincial pick', async () => {
    const { view, city } = await setupView();
    const seat: CityView = {
      ...city,
      id: 70,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, producing: { kind: 'Unit', unit: 'Spearman' }, turns_to_complete: 3, production_cost: 60, province_seat: true, province_of: null },
    };
    const member: CityView = {
      ...city,
      id: 71,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        build_automation: 'Economy',
        idle_production_waste: 15,
        province_seat: false,
        province_of: seat.id,
        province_manual_override: false,
        province_scheduled_programmes: ['Industrialize'], // Develop has nothing left to schedule!
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Granary', 'Workshop', 'Library'],
      remaining_pattern_production: 0,
      estimated_turns: null,
      manual_overrides: [],
    }];

    // Case A: Saved Economy focus on managed member WITHOUT a legal provincial pick -> idle decision surfaces cleanly!
    expect(storedCityAutomationFocus(member.id, view, [])).toBe('Economy');
    expect(cityAutomationFocus(member.id, view, [])).toBeNull();
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).toContain(member.id);
    expect(cityProductionWarning(member, [], 'Germany', view)).toContain('15 Production');
    expect(bannerMeters(member, 'Germany', cityAutomationFocus(member.id, view, []), null, null, undefined, false))
      .toEqual(expect.arrayContaining([expect.objectContaining({ text: 'Build', bad: true })]));
    expect(cityNow({ view, city: member, orders: [] }, !!cityAutomationFocus(member.id, view, []))).toMatchObject({
      choose: true,
      provinceSeatName: null,
    });
    expect(cityList(view, [], 'build').find((r) => r.row.id === member.id)?.doing).toMatchObject({
      text: 'Idle',
      bad: true,
    });

    // Case B: Saved Economy focus on managed member WITH a legal provincial pick -> Province wins, never Auto!
    member.detail!.province_scheduled_programmes = ['Develop', 'Industrialize'];
    expect(cityAutomationFocus(member.id, view, [])).toBeNull();
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).not.toContain(member.id);
    expect(cityProductionWarning(member, [], 'Germany', view)).toBeNull();
    expect(bannerMeters(member, 'Germany', cityAutomationFocus(member.id, view, []), null, null, undefined, true))
      .toEqual(expect.arrayContaining([expect.objectContaining({ text: 'Province', paused: true })]));
    expect(cityNow({ view, city: member, orders: [] }, !!cityAutomationFocus(member.id, view, []))).toMatchObject({
      choose: false,
      provinceSeatName: 'Delhi',
    });
    expect(cityList(view, [], 'build').find((r) => r.row.id === member.id)?.doing).toMatchObject({
      text: 'Province',
      bad: false,
    });
  });

  it('resolves the active desktop advisor target to a live DOM button before and after Manage city manually on an idle managed member', async () => {
    const { view, city } = await setupView();
    const seat: CityView = {
      ...city,
      id: 80,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, producing: { kind: 'Unit', unit: 'Spearman' }, turns_to_complete: 3, production_cost: 60, province_seat: true, province_of: null },
    };
    const buildOpt = city.detail!.options.find((o) => o.item.kind === 'Building' && !o.resource_blocker && o.turns >= 0)
      ?? city.detail!.options.find((o) => !o.resource_blocker && o.turns >= 0)!;
    const member: CityView = {
      ...city,
      id: 81,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        disposition: 'Annexed',
        province_seat: false,
        province_of: seat.id,
        province_manual_override: false,
        province_scheduled_programmes: [],
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: [],
      remaining_pattern_production: 0,
      estimated_turns: null,
      manual_overrides: [],
    }];
    useGame.setState({ views: [view], seat: 0, orders: [[]], errors: [[]], selection: { kind: 'city', id: member.id } });
    const plan: Order[] = [{ type: 'SetProduction', city: member.id, item: buildOpt.item }];
    const seen = ['welcome', 'report', 'howToWin', 'tileImprovements', 'projects', 'productionQueue', 'mapYields', 'cities', 'cityAutomation'];

    // Before clicking Manage city manually: picker is hidden, active advisor target resolves to the live override button.
    act(() => root.render(<CityPanel city={member} view={view} />));
    expect(container.querySelectorAll('.city-panel .production-choice').length).toBe(0);
    const before = advisorSuggestion(
      { view, orders: useGame.getState().orders[0], errors: [], selection: { kind: 'city', id: member.id }, humans: 1, touch: false, plan },
      seen,
      [],
    );
    expect(before?.current).toBe(1);
    const beforeStep = before!.steps[before!.current];
    expect(beforeStep.target).toEqual({ kind: 'control', name: 'provinceOverride', value: undefined });
    const overrideBtn = beforeStep.target?.kind === 'control' ? targetElement(beforeStep.target) : null;
    expect(overrideBtn).toBeInstanceOf(HTMLButtonElement);
    expect(overrideBtn?.getAttribute('data-testid')).toBe('province-override-toggle');
    expect(overrideBtn?.textContent).toBe('Manage city manually');

    // Click Manage city manually -> picker appears and active advisor target now resolves to the live Build button.
    act(() => { overrideBtn!.click(); });
    act(() => root.render(<CityPanel city={member} view={view} />));
    expect(container.querySelectorAll('.city-panel .production-choice').length).toBeGreaterThan(0);
    const after = advisorSuggestion(
      { view, orders: useGame.getState().orders[0], errors: [], selection: { kind: 'city', id: member.id }, humans: 1, touch: false, plan },
      seen,
      [],
    );
    expect(after?.current).toBe(1);
    const afterStep = after!.steps[after!.current];
    expect(afterStep.target).toMatchObject({ kind: 'control', name: 'build' });
    const buildBtn = afterStep.target?.kind === 'control' ? targetElement(afterStep.target) : null;
    expect(buildBtn).toBeInstanceOf(HTMLButtonElement);
    expect(buildBtn?.className).toContain('prod');
  });

  it('uses honest Annex, Occupy, and Mongol Fortify wording with zero provinces, and exposes phone Seat + manual override controls', async () => {
    const { view, city } = await setupView();
    // Fortify never promises Walls to the Mongols.
    expect(programmeSummary('Fortify', 'Mongols')).toBe('Builds available defences, then matches the Seat’s Pattern.');
    expect(programmeSummary('Fortify', 'Mongols')).not.toContain('Walls');

    // Pending conquest with zero provinces: Annex does not promise a nearby Province, Occupy uses concise wording.
    const pending: CityView = {
      ...city,
      id: 90,
      name: 'Smyrna',
      is_capital: false,
      original_capital: false,
      founder: 1,
      detail: {
        ...city.detail!,
        producing: null,
        production_queue: [],
        captured: true,
        disposition: 'Pending',
        annex_remaining_production: null,
      },
    };
    view.cities = [pending];
    view.provinces = [];
    useGame.setState({ views: [view], seat: 0, orders: [[]], errors: [[]], selection: { kind: 'city', id: pending.id } });
    act(() => root.render(<CityPanel city={pending} view={view} />));
    expect(container.querySelector('[data-testid="disposition-annex"]')?.textContent).toContain('Becomes a full city after resistance ends.');
    expect(container.querySelector('[data-testid="disposition-annex"]')?.textContent).not.toContain('nearby Province');
    expect(container.querySelector('[data-testid="disposition-occupy"]')?.textContent).toContain('No upkeep. Your military unit keeps roads and deposits active here.');

    // Desktop conquestDisposition advisor target resolves to the live choice group.
    const dispAdvice = advisorSuggestion(
      { view, orders: [], errors: [], selection: { kind: 'city', id: pending.id }, humans: 1, touch: false },
      ['welcome', 'report', 'howToWin'],
      [],
    );
    expect(dispAdvice?.current).toBe(1);
    const dispTarget = dispAdvice!.steps[1]!.target;
    expect(dispTarget).toEqual({ kind: 'control', name: 'conquestDisposition', value: undefined });
    expect(dispTarget?.kind === 'control' ? targetElement(dispTarget) : null).not.toBeNull();

    // Phone CityTray before page opens -> conquestDisposition resolves to tray link; once CityPage opens -> choice list.
    const actStub = {
      producing: null, queue: [], flash: null, full: false,
      build: vi.fn(), append: vi.fn(), buy: vi.fn(), cancelBuy: vi.fn(),
      place: vi.fn(), placeImprovement: vi.fn(),
      stop: vi.fn(), remove: vi.fn(), moveUp: vi.fn(), resume: vi.fn(),
      automate: vi.fn(), buyTile: vi.fn(),
    };
    act(() => root.render(<CityTray city={pending} view={view} act={actStub} onDetail={vi.fn()} onPage={vi.fn()} />));
    const trayTarget = dispTarget?.kind === 'control' ? targetElement(dispTarget) : null;
    expect(trayTarget).toBeInstanceOf(HTMLButtonElement);
    expect(trayTarget?.closest('[data-testid="city-disposition-prompt"]')).not.toBeNull();

    act(() => root.render(<CityPage city={pending} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    expect(container.querySelector('[data-testid="disposition-annex"]')?.textContent).toContain('Becomes a full city after resistance ends.');
    expect(container.querySelector('[data-testid="disposition-annex"]')?.textContent).not.toContain('nearby Province');
    expect(container.querySelector('[data-testid="disposition-occupy"]')?.textContent).toContain('No upkeep. Your military unit keeps roads and deposits active here.');
    const pageTarget = dispTarget?.kind === 'control' ? targetElement(dispTarget) : null;
    expect(pageTarget?.getAttribute('data-testid')).toBe('conquest-disposition-card');

    // Choosing Occupy clears the conquest disposition prompt immediately.
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="disposition-occupy"] button')!.click(); });
    const afterOccupy = advisorSuggestion(
      { view, orders: useGame.getState().orders[0], errors: [], selection: { kind: 'city', id: pending.id }, humans: 1, touch: false },
      ['welcome', 'report', 'howToWin'],
      [],
    );
    expect(afterOccupy?.id).not.toBe(`city:${pending.id}`);

    // Phone CityPage Seat programme & member persistent manual override controls + mounted provinceProgramme target!
    const seat: CityView = {
      ...city,
      id: 91,
      name: 'Delhi',
      is_capital: true,
      detail: { ...city.detail!, producing: { kind: 'Unit', unit: 'Spearman' }, turns_to_complete: 3, production_cost: 60, province_seat: true, province_of: null, disposition: 'Annexed' },
    };
    const member: CityView = {
      ...city,
      id: 92,
      name: 'Agra',
      is_capital: false,
      detail: { ...city.detail!, producing: null, production_queue: [], province_seat: false, province_of: seat.id, province_manual_override: false, province_scheduled_programmes: ['Develop'], disposition: 'Annexed' },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Granary'],
      remaining_pattern_production: 60,
      estimated_turns: 4,
      manual_overrides: [],
    }];
    useGame.setState({ views: [view], seat: 0, orders: [[]], errors: [[]], selection: { kind: 'city', id: seat.id } });

    // Desktop Seat: mounted provinceProgramme target resolves to programme picker.
    act(() => root.render(<CityPanel city={seat} view={view} />));
    expect(targetElement({ kind: 'control', name: 'provinceProgramme' })?.getAttribute('data-testid')).toBe('province-programme-picker');

    // Phone CityPage Seat: mounted provinceProgramme target resolves to picker & switching queues SetProvinceProgramme.
    act(() => root.render(<CityPage city={seat} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    expect(targetElement({ kind: 'control', name: 'provinceProgramme' })?.getAttribute('data-testid')).toBe('province-programme-picker');
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-programme-industrialize"]')!.click(); });
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetProvinceProgramme', seat: seat.id, programme: 'Industrialize' });

    // Phone CityPage member: Manage city manually switch queues persistent SetCityProvinceOverride.
    useGame.setState({ orders: [[]], selection: { kind: 'city', id: member.id } });
    act(() => root.render(<CityPage city={member} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-override-toggle"]')!.click(); });
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'SetCityProvinceOverride', city: member.id, manual: true });
  });

  it('lets eligible province members become Seats on phone, supports Undo Seat, and reverses Seat retirement cleanly', async () => {
    const { view, city } = await setupView();
    view.research.known = [...view.research.known, 'Feudalism'];
    const seat: CityView = {
      ...city,
      id: 95,
      name: 'Delhi',
      is_capital: true,
      detail: {
        ...city.detail!,
        buildings: [...city.detail!.buildings, 'Roadworks'],
        producing: { kind: 'Unit', unit: 'Spearman' },
        province_seat: true,
        province_of: null,
        disposition: 'Annexed',
      },
    };
    const member: CityView = {
      ...city,
      id: 96,
      name: 'Agra',
      is_capital: false,
      detail: {
        ...city.detail!,
        buildings: [...city.detail!.buildings, 'Roadworks'],
        producing: null,
        production_queue: [],
        province_seat: false,
        province_of: seat.id,
        province_manual_override: false,
        province_scheduled_programmes: ['Develop'],
        disposition: 'Annexed',
      },
    };
    view.cities = [seat, member];
    view.provinces = [{
      seat: seat.id,
      name: 'Delhi',
      programme: 'Develop',
      members: [member.id],
      pattern: ['Granary'],
      remaining_pattern_production: 60,
      estimated_turns: 4,
      manual_overrides: [],
    }];
    const actStub = {
      producing: null, queue: [], flash: null, full: false,
      build: vi.fn(), append: vi.fn(), buy: vi.fn(), cancelBuy: vi.fn(),
      place: vi.fn(), placeImprovement: vi.fn(),
      stop: vi.fn(), remove: vi.fn(), moveUp: vi.fn(), resume: vi.fn(),
      automate: vi.fn(), buyTile: vi.fn(),
    };

    // 1. Eligible member inside Delhi's province can be promoted to a Seat on phone, then Undo Seat clears the order.
    useGame.setState({ views: [view], seat: 0, orders: [[]], errors: [[]], selection: { kind: 'city', id: member.id } });
    const renderMember = () => act(() => root.render(<CityPage city={member} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    renderMember();
    expect(container.querySelector('[data-testid="province-make-seat"]')).not.toBeNull();
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-make-seat"] button')!.click(); });
    renderMember();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceSeat', city: member.id, active: true }]);
    expect(container.querySelector('[data-testid="province-retire-seat"]')?.textContent).toContain('Undo Seat');
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-retire-seat"] button')!.click(); });
    renderMember();
    expect(useGame.getState().orders[0]).toEqual([]);

    // 2. Existing Seat shows honest overlap copy on Retire Seat, and restoring it leaves zero leftover orders.
    useGame.setState({ orders: [[]], selection: { kind: 'city', id: seat.id } });
    const renderSeat = () => act(() => root.render(<CityPage city={seat} view={view} act={actStub} onClose={vi.fn()} onDetail={vi.fn()} />));
    renderSeat();
    const retireRow = container.querySelector('[data-testid="province-retire-seat"]')!;
    expect(retireRow.textContent).toContain('At turn end, another nearby Seat can take over.');
    expect(retireRow.textContent).not.toContain('return to manual builds');
    act(() => { retireRow.querySelector<HTMLButtonElement>('button')!.click(); });
    renderSeat();
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceSeat', city: seat.id, active: false }]);
    expect(container.querySelector('[data-testid="province-make-seat"]')?.textContent).toContain('Restore Provincial Seat');
    act(() => { container.querySelector<HTMLButtonElement>('[data-testid="province-make-seat"] button')!.click(); });
    renderSeat();
    expect(useGame.getState().orders[0]).toEqual([]);
  });
});
