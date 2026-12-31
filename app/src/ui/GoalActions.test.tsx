// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RULES } from '../data';
import { FixtureClient } from '../test/fixtureEngine';
import { broadcastState, freeTechsState, retireState, tombState, wildCalledState, wildState } from '../test/goalActionsFixture';
import { UnitPanel } from './UnitPanel';
import { useGame } from '../store';
import type { MState } from '../test/fixtureState';
import { FreeTechPicker, FreeTechsPrompt } from './FreeTechs';
import { GoalActionDialog, GoalActionRow, useGoalActionKey } from './GoalActions';
import { coloniaFounder } from '../goalCities';
import { coloniaSiteKnown } from '../settlement';
import type { PlayerView } from '../types';

let host: HTMLDivElement, root: ReturnType<typeof createRoot>;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // happy-dom has no modal dialog: open the element the way showModal would.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

function seat(state: MState) {
  const client = new FixtureClient();
  client.load(JSON.stringify(state));
  useGame.setState({ client, views: [client.view(0)], humans: [0], orders: [[]], errors: [[]], seat: 0, ready: [false] });
  return client;
}
const RETIRE_LEVEL = RULES.spartaRetireLevel;
const render = (ui: React.ReactNode) => act(() => root.render(ui));
const press = (el: Element | null) => act(() => { (el as HTMLElement).click(); });
function GoalKey() { useGoalActionKey(); return null; }

it('Rome: the Colonia veteran the map leads to is a healthy one before a wounded one', () => {
  seat(tombState());
  const base = useGame.getState().views![0], unit = base.units.find((u) => u.owner === base.me)!;
  const rome = (hp: number[]): PlayerView => ({
    ...base, units: hp.map((h, i) => ({ ...unit, id: 900 + i, hp: h })),
    actions: { ...base.actions, tomb: undefined, colonia: { level: 3, best: 3, founders: hp.map((_, i) => 900 + i) } } as PlayerView['actions'],
  });
  expect(coloniaFounder(rome([60, 100]), [])).toBe(901);
  expect(coloniaFounder(rome([60]), [])).toBe(900);
  // No healthy founder: the map is not blamed, so nothing says that no site is known.
  expect(coloniaSiteKnown(rome([60]))).toBeNull();
});

it('G opens a ready great deed, including Sparta’s veteran confirm; with none, nothing opens', () => {
  const key = () => act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', bubbles: true })));
  seat(broadcastState());
  render(<GoalKey />);
  key();
  expect(useGame.getState().goalDialog).toBe('Broadcast');
  act(() => root.render(<div />));
  seat(freeTechsState());
  act(() => useGame.getState().set({ goalDialog: null }));
  render(<GoalKey />);
  key();
  expect(useGame.getState().goalDialog).toBeNull();
  act(() => root.render(<div />));
  seat(retireState());
  render(<GoalKey />);
  key();
  expect(useGame.getState().goalDialog).toBe('RetireVeteran');
  expect(useGame.getState().goalDialogUnit).not.toBeNull();
});

it('a queued Spartan retirement says so on its row', () => {
  seat(retireState());
  const s = useGame.getState();
  const ready = s.views![0].actions!.retire!.veterans.filter((v) => !v.blocker);
  const orders = ready.map((v) => ({ type: 'Action' as const, action: { action: 'RetireVeteran' as const, unit: v.unit } }));
  act(() => s.set({ orders: [orders] }));
  render(<GoalActionRow />);
  expect((host.querySelector('[data-goal-action="Retire"] .goal-action-btn') as HTMLButtonElement).disabled).toBe(true);
  expect(host.querySelector('.goal-action-why')?.textContent).toContain('already retiring with honour this turn');
});

it('Athens see Share the Learning; nobody else sees an action row', () => {
  seat(broadcastState());
  render(<GoalActionRow />);
  expect(host.querySelector('[data-goal-action="Broadcast"] button')!.textContent).toContain('Share the Learning');
  act(() => root.render(<div />));
  seat(freeTechsState());
  render(<GoalActionRow />);
  // The Celts's own action is Raise the Warbands (below); nobody else's goal has a row without an action.
  expect(host.querySelector('[data-goal-action="Broadcast"]')).toBeNull();
});

it('Share the Learning hides unmet empires before contact and keeps met ones named (#1692)', () => {
  seat(broadcastState());
  const baseView = useGame.getState().views![0];
  // Before contact: met contains only Athens' own team (0).
  useGame.setState({ views: [{ ...baseView, diplomacy: { ...baseView.diplomacy, met: [0] } }], goalDialog: 'Broadcast' });
  render(<GoalActionDialog />);
  const items = [...host.querySelectorAll('.goal-receivers li')];
  expect(items.length).toBeGreaterThan(0);
  for (const li of items) {
    expect(li.textContent).toContain('Unknown empire');
    expect(li.querySelector('img')).toBeNull();
    expect(li.querySelector('.goal-receiver-unknown')?.textContent).toBe('?');
  }
  const hiddenReceiver = baseView.actions!.broadcast!.receivers[0];
  const hiddenTeam = baseView.players.find((p) => p.id === hiddenReceiver)!.team;
  // With partial contact: met receiver shows its name and portrait; others stay anonymous.
  act(() => root.render(<div />));
  useGame.setState({ views: [{ ...baseView, diplomacy: { ...baseView.diplomacy, met: [0, hiddenTeam] } }], goalDialog: 'Broadcast' });
  render(<GoalActionDialog />);
  const partial = [...host.querySelectorAll('.goal-receivers li')];
  expect(partial[0].textContent).not.toContain('Unknown empire');
  expect(partial[0].querySelector('.goal-receiver-unknown')).toBeNull();
  for (const li of partial.slice(1)) {
    expect(li.textContent).toContain('Unknown empire');
    expect(li.querySelector('img')).toBeNull();
  }
});

it('a received broadcast: the prompt comes back each turn, the picker lights eligible techs and orders the choice', () => {
  seat(freeTechsState());
  render(<><FreeTechsPrompt /><FreeTechPicker /></>);
  const prompt = host.querySelector('[data-testid="free-techs-prompt"]')!;
  expect(prompt.textContent).toContain('Choose 3 technologies');
  // Dismissed for the turn: it stays out of the way until the next turn, and the decision remains.
  act(() => useGame.getState().set({ freeTechsPrompted: { 0: useGame.getState().views![0].turn } }));
  expect(host.querySelector('[data-testid="free-techs-prompt"]')).toBeNull();
  act(() => useGame.getState().set({ freeTechsOpen: true }));
  const picker = host.querySelector('[data-testid="free-tech-picker"]')!;
  expect(picker.hasAttribute('open')).toBe(true);
  const take = [...picker.querySelectorAll('footer button')].find((b) => b.textContent?.startsWith('Take 3')) as HTMLButtonElement;
  expect(take.disabled).toBe(true);
  expect(picker.querySelector('.ftp-why')!.textContent).toBe('Choose 3 more');
  const open = () => [...picker.querySelectorAll<HTMLButtonElement>('.ftp-tech.open')];
  // Free picks include any technology whose prerequisites are met, spanning Ancient and unlocked Classical branches.
  expect(picker.querySelectorAll('.ftp-era').length).toBeGreaterThanOrEqual(2);
  expect(open().length).toBeGreaterThanOrEqual(3);
  press(open()[0]);
  press(open()[0]);
  press(open()[0]);
  expect(picker.querySelectorAll('.ftp-tech.chosen')).toHaveLength(3);
  expect(take.disabled).toBe(false);
  press(take);
  const orders = useGame.getState().orders[0];
  expect(orders).toHaveLength(1);
  expect(orders[0]).toMatchObject({ type: 'Action', action: { action: 'ChooseFreeTechs' } });
  expect(orders[0].type === 'Action' && orders[0].action.action === 'ChooseFreeTechs' && orders[0].action.techs).toHaveLength(3);
  expect(useGame.getState().freeTechsOpen).toBe(false);
});

it('the Celts see Raise the Warbands: the confirm names each camp, the order is undoable, and the row counts the camps', () => {
  seat(wildState());
  render(<><GoalActionRow /><GoalActionDialog /></>);
  const row = host.querySelector('[data-goal-action="CallTheWild"]')!;
  expect(row).not.toBeNull();
  expect(row.querySelector('[data-testid="wild-progress"]')!.textContent).toBe('0 of 3 cities have a wild camp in their territory.');
  const button = row.querySelector('button.goal-action-btn') as HTMLButtonElement;
  expect(button.textContent).toContain('Raise the Warbands');
  press(button);
  expect(useGame.getState().goalDialog).toBe('CallTheWild');
  const dialog = host.querySelector('dialog[data-goal-dialog="CallTheWild"]')!;
  expect(dialog.hasAttribute('open')).toBe(true);
  const rows = [...dialog.querySelectorAll('tbody tr')].map((r) => r.textContent);
  expect(rows).toHaveLength(3);
  expect(rows[0]).toMatch(/Greenhold\+1 camp\s?\d tiles? out/);
  expect(dialog.textContent).toContain('no Gold for clearing the camps you raised');
  press([...dialog.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Raise the Warbands') ?? null);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Action', action: { action: 'CallTheWild' } }]);
  expect(host.querySelector('[data-goal-action]')!.textContent).toContain('Ordered');
  press([...host.querySelectorAll('[data-goal-action] button')].find((b) => b.textContent === 'Cancel the order') ?? null);
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('after the call the row reports full coverage and offers no redundant camp order', () => {
  // Right after the call the wait stops another; once it is over, there is no city left to raise a camp in.
  for (const [later, why] of [[0, 'You can raise the warbands again in 9 turns'], [9, 'Every city already has a wild camp']] as const) {
    const state = wildCalledState();
    state.turn += later;
    seat(state);
    render(<GoalActionRow key={later} />);
    const row = host.querySelector('[data-goal-action="CallTheWild"]')!;
    expect(row.querySelector('[data-testid="wild-progress"]')!.textContent).toBe('3 of 3 cities have a wild camp in their territory.');
    expect((row.querySelector('button.goal-action-btn') as HTMLButtonElement).disabled).toBe(true);
    expect(row.textContent).toContain(why);
  }
});

/** Select an Sparta unit by id and render its panel. */
function panelOf(state: MState, pick: (units: ReturnType<FixtureClient['view']>['units']) => number) {
  const client = seat(state);
  const view = client.view(0);
  const id = pick(view.units.filter((u) => u.owner === view.me));
  render(<><UnitPanel unit={view.units.find((u) => u.id === id)!} view={view} /><GoalActionDialog /></>);
  return id;
}
const retireButton = () => [...host.querySelectorAll('.unit-panel .actions button')].find((b) => b.textContent?.includes('Retire this veteran')) as HTMLButtonElement | undefined;

it('a veteran in an Agoge city is offered retirement, the confirm states the progress, and the order is undoable', () => {
  const id = panelOf(retireState(1), (us) => us.find((u) => (u.level ?? 0) >= RETIRE_LEVEL && u.pos.q === us.find((x) => (x.level ?? 0) >= 6)!.pos.q)!.id);
  const button = retireButton()!;
  expect(button).toBeTruthy();
  expect(button.disabled).toBe(false);
  press(button);
  expect(useGame.getState().goalDialog).toBe('RetireVeteran');
  expect(useGame.getState().goalDialogUnit).toBe(id);
  const dialog = host.querySelector('dialog[data-goal-dialog="RetireVeteran"]')!;
  expect(dialog.hasAttribute('open')).toBe(true);
  expect(dialog.querySelector('[data-testid="retire-progress-line"]')!.textContent).toBe('2 of 3');
  expect(dialog.textContent).toContain('Honour the Veterans');
  press([...dialog.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Retire this veteran') ?? null);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Action', action: { action: 'RetireVeteran', unit: id } }]);
  expect(useGame.getState().goalDialog).toBeNull();
  expect(host.querySelector('.up-status')!.textContent).toContain('Retiring with honour');
  press(retireButton()!);
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('a veteran away from an Agoge says where he can retire, and a green soldier is offered nothing', () => {
  panelOf(retireState(), (us) => us.find((u) => (u.level ?? 0) >= RETIRE_LEVEL && u.pos.q !== us.find((x) => (x.level ?? 0) >= 6)!.pos.q)!.id);
  const away = retireButton()!;
  expect(away.disabled).toBe(true);
  expect([...host.querySelectorAll('.unit-panel .act-reason')].map((r) => r.textContent).join(' ')).toContain('Stonewatch has no Agoge');
  act(() => root.render(<div />));
  panelOf(retireState(), (us) => us.find((u) => (u.level ?? 0) < RETIRE_LEVEL)!.id);
  expect(retireButton()).toBeUndefined();
});

it('Sparta row shows progress and a direct route to a veteran', () => {
  seat(retireState(1));
  render(<GoalActionRow />);
  const row = host.querySelector('[data-goal-action="Retire"]')!;
  expect(row).not.toBeNull();
  expect((row.querySelector('button.goal-action-btn') as HTMLButtonElement).disabled).toBe(false);
  expect(row.querySelector('[data-testid="retire-progress"]')!.textContent).toBe(`1 Agoge city · 4 veterans at level ${RETIRE_LEVEL}+, 3 in place`);
  const pips = row.querySelector('[data-testid="retire-pips"]')!;
  expect(pips.textContent).toBe('Veterans retired1/31 of 3 veterans retired');
  expect(pips.querySelector('ol')!.getAttribute('aria-label')).toBe('1 of 3 veterans retired');
  expect([...pips.querySelectorAll('li')].map((li) => li.className)).toEqual(['done', '', '']);
  expect(row.querySelector('button.goal-action-btn')!.textContent).toContain('Retire this veteran');
  // An ordered retirement shows as an outlined pip after the retired one; the count stays the real one.
  const veteran = useGame.getState().views![0].actions!.retire!.veterans.find((v) => !v.blocker)!;
  act(() => useGame.setState({ orders: [[{ type: 'Action', action: { action: 'RetireVeteran', unit: veteran.unit } }]] }));
  expect([...pips.querySelectorAll('li')].map((li) => li.className)).toEqual(['done', 'next', '']);
  expect(pips.querySelector('ol')!.getAttribute('aria-label')).toBe('1 of 3 veterans retired, 1 more retiring with honour this turn');
  expect(pips.querySelector('.pbar-amount')!.textContent).toBe('1/3');
  // The short window hides the label and the pips; the sentence stays as the count's screen-reader line and hover.
  expect(pips.querySelector('.goal-pips-compact-name')!.textContent).toBe('1 of 3 veterans retired, 1 more retiring with honour this turn');
  expect(pips.querySelector('.pbar-amount')!.getAttribute('aria-hidden')).toBe('true');
  expect(pips.querySelector('.goal-pips-tip')).not.toBeNull();
  // The veteran already ordered no longer counts as in place, and the button now leads to the next one.
  expect(row.querySelector('[data-testid="retire-progress"]')!.textContent).toBe(`1 Agoge city · 4 veterans at level ${RETIRE_LEVEL}+, 2 in place`);
  expect(row.querySelector('button.goal-action-btn')!.textContent).toContain('Retire another veteran');
  act(() => root.render(<div />));
  seat(retireState(3));
  render(<GoalActionRow />);
  expect(host.querySelector('[data-goal-action]')).toBeNull();
});

it.each([
  ['not started', 0, false, 'Turns of work', '0/15', null, 'The Royal Tomb: 0 of 15 turns of work'],
  ['building', 6, true, 'Building', '6/15', '9 turns', 'The Royal Tomb: 6 of 15 turns of work'],
  ['paused', 6, false, 'Paused', '6/15', null, 'The Royal Tomb: paused at 6 of 15 turns of work'],
] as const)('Egypt sees the Royal Tomb\'s turns of work as a bar under its button (%s)', (_state, turns, working, label, amount, left, name) => {
  seat(tombState(turns, working));
  render(<GoalActionRow />);
  const meter = host.querySelector('[data-goal-action="Tomb"] [data-testid="tomb-progress"]')!;
  expect(meter.querySelector('.pbar-label')!.textContent).toBe(label);
  expect(meter.querySelector('.pbar-amount')!.textContent).toBe(amount);
  expect(meter.querySelector('.pbar-turns')?.textContent ?? null).toBe(left);
  const bar = meter.querySelector('[role="progressbar"]')!;
  expect(bar.getAttribute('aria-label')).toBe(name);
  expect(bar.getAttribute('aria-valuenow')).toBe(String(turns));
  expect(bar.getAttribute('aria-valuemax')).toBe('15');
  expect(meter.querySelector('.pbar')!.classList.contains('paused')).toBe(label === 'Paused');
});

it('the Royal Tomb confirm names the build a city was given this turn, and opens at its heading', () => {
  seat(tombState(0, false));
  const city = useGame.getState().views![0].cities.find((c) => c.owner === 0)!;
  const rowText = () => [...host.querySelectorAll('dialog[data-goal-dialog="Tomb"] .goal-rows tbody tr')].find((r) => r.querySelector('th')!.textContent === city.name)!.querySelector('td')!.textContent;
  act(() => useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Spearman' }] }]], goalDialog: 'Tomb' }));
  render(<GoalActionDialog />);
  expect(rowText()).toBe('Spearman waits · no growth');
  expect((host.querySelector('dialog[data-goal-dialog="Tomb"]') as HTMLDialogElement).scrollTop).toBe(0);
  // A build cleared this turn no longer waits.
  act(() => useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [] }]] }));
  expect(rowText()).toBe('No growth');
});

it('a city you only occupy is not one that stops for the Tomb or lacks a camp tile', () => {
  for (const [dialog, state] of [['Tomb', tombState()], ['CallTheWild', wildState()]] as const) {
    seat(state);
    const view = useGame.getState().views![0], own = view.cities.find((c) => c.owner === view.me)!;
    render(<GoalActionDialog />);
    const text = (cities: PlayerView['cities']) => {
      act(() => useGame.setState({ views: [{ ...view, cities }], goalDialog: dialog }));
      return host.textContent!;
    };
    const more = (occupied_from: number | null) => [...view.cities, { ...own, id: 990, name: 'Sardis', occupied_from }] as PlayerView['cities'];
    expect(text(more(null)), dialog).toContain('Sardis');
    expect(text(more(1)), dialog).toBe(text(view.cities));
    act(() => useGame.setState({ goalDialog: null }));
  }
});
