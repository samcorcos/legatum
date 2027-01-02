// One person's planning at this browser: a solo player, or any human seat (host or guest) in an online game.
// Save totals, never UI events, key values or pointer locations.
import type { State } from './store';
import type { Order, PlayerView } from './types';
import { atWar, peacefulAt } from './diplomacy';

type Input = 'clicks' | 'taps' | 'key_presses';

const NO_DECISIONS = { builds: 0, purchases: 0, units: 0, attacks: 0, research: 0, diplomacy: 0, missions: 0, strategy: 0 };
type DecisionKind = keyof typeof NO_DECISIONS;

/** Every order has a kind, so a new order does not compile until it has one. */
const DECISION_KIND: Record<Order['type'], DecisionKind> = {
  SetProduction: 'builds', SetProductionQueue: 'builds', Raze: 'builds',
  BuyItem: 'purchases', BuyTile: 'purchases', BuyCity: 'purchases', HireUnit: 'purchases',
  MoveUnit: 'units', MoveUnitPath: 'units', SetAutomation: 'units', SetAutoFire: 'units', SleepUnit: 'units',
  SkipUnit: 'units', FoundCity: 'units', DisbandUnit: 'units', UpgradeUnit: 'units', UpgradeSiege: 'units',
  RemoveSiege: 'units', PromoteUnit: 'units', RenameUnit: 'units', AirHeal: 'units', AirRecon: 'units',
  Rebase: 'units', UpgradeAircraft: 'units',
  RangedAttack: 'attacks', AirStrike: 'attacks', Pillage: 'attacks',
  SetResearch: 'research', SetResearchQueue: 'research', SetResearchGoal: 'research', SetScienceConversion: 'research',
  DeclareWar: 'diplomacy', BreakTreaty: 'diplomacy', ProposeTreaty: 'diplomacy', ProposeSettlement: 'diplomacy',
  RespondToProposal: 'diplomacy', WithdrawProposal: 'diplomacy', Coalition: 'diplomacy', GiveGold: 'diplomacy',
  MarketBuy: 'diplomacy', MarketSell: 'diplomacy', SetSellAbove: 'diplomacy', SetStandingBuy: 'diplomacy',
  PursueMission: 'missions', Action: 'missions',
  SetProvinceFocus: 'strategy', JoinProvince: 'strategy', RunByHand: 'strategy', DeclineForge: 'strategy',
};

function decisionKind(order: Order, view: PlayerView): DecisionKind {
  if (order.type === 'Action' && order.action.action === 'ChooseFreeTechs') return 'research';
  // A move onto the unit or city of barbarians or another team is an attack.
  if ((order.type === 'MoveUnit' || order.type === 'MoveUnitPath') && view.units.some((u) => u.id === order.unit && u.military)) {
    const { q, r } = order.to;
    const hostile = [...view.units, ...view.cities].some((x) => x.pos.q === q && x.pos.r === r && atWar(view, x.owner));
    if (hostile || peacefulAt(view, order.to)) return 'attacks';
  }
  return DECISION_KIND[order.type];
}

export class TurnWorkload {
  private partial = false;
  markPartial() { this.partial = true; }

  private readonly counts = {
    clicks: 0, taps: 0, key_presses: 0,
    city_inputs: 0, unit_inputs: 0, map_inputs: 0, report_inputs: 0,
    city_opens: 0, order_edits: 0, production_edits: 0, purchase_edits: 0, unit_edits: 0,
    skips: 0, cancellations: 0, invalid_edits: 0, end_turn_prompts: 0,
  };
  private readonly decisions = { ...NO_DECISIONS };
  private readonly generated = new WeakSet<Order>();

  input(kind: Input, target: EventTarget | null) {
    const c = this.counts;
    c[kind]++;
    if (!(target instanceof Element)) return;
    if (target.closest('.city-panel')) c.city_inputs++;
    else if (target.closest('.unit-panel')) c.unit_inputs++;
    else if (target.closest('[data-game-map]')) c.map_inputs++;
    else if (target.closest('[data-report-turn], .last-turn')) c.report_inputs++;
  }

  cityOpened() { this.counts.city_opens++; }
  /** An online edit the engine refused, heard after `edit`. */
  refused() { this.counts.invalid_edits++; }
  prompted() { this.counts.end_turn_prompts++; }

  // Count an edit once even when a single action changes several orders. Keep
  // revisions, removals and rejected attempts that the final tape cannot show.
  edit(view: PlayerView, changed: Order[], invalid: boolean, removed: boolean) {
    const c = this.counts;
    for (const kind of new Set(changed.map((o) => decisionKind(o, view)))) this.decisions[kind]++;
    c.order_edits++;
    if (invalid) c.invalid_edits++;
    if (removed && !changed.length) c.cancellations++;
    if (changed.some((o) => o.type === 'SetProductionQueue' || o.type === 'SetProduction')) c.production_edits++;
    if (changed.some((o) => o.type === 'BuyItem' || o.type === 'BuyTile' || o.type === 'BuyCity' || o.type === 'HireUnit')) c.purchase_edits++;
    if (changed.some((o) => 'unit' in o || 'plane' in o)) c.unit_edits++;
    if (changed.some((o) => o.type === 'SkipUnit')) c.skips++;
  }

  // Ready planners retain manual order objects. A second Ready or a manual
  // override must not double-count orders from a previous planning attempt.
  planned(before: Order[], after: Order[]) {
    const retained = new Set(before);
    for (const order of after) if (!retained.has(order)) this.generated.add(order);
  }

  summary(view: PlayerView, submitted: Order[]) {
    return {
      ...this.counts,
      ...(this.partial && { partial: true }),
      cities: view.cities.filter((c) => c.owner === view.me).length,
      units: view.units.filter((u) => u.owner === view.me).length,
      automated_orders: submitted.filter((o) => this.generated.has(o)).length,
      decisions: { ...this.decisions },
    };
  }
}

export type TurnWorkloadSummary = ReturnType<TurnWorkload['summary']>;

export interface GuestReadyWorkload {
  active_seconds: number;
  workload: TurnWorkloadSummary;
}

// A local view lives for one planning turn. Failed resolutions keep it, while loading,
// rewinding and advancing all replace it, even at the same turn number. An online host sends
// new views within a turn: `continueWorkload` hands the counts on.
const byView = new WeakMap<PlayerView, TurnWorkload>();
export function workloadFor(s: State): TurnWorkload | undefined {
  const view = s.views?.[s.seat];
  if (s.screen !== 'game' || !s.client || s.observer.active || s.spectator.watching
    || !view || view.finished || view.continued_after_victory || s.humans.length !== 1 || s.humans[0] !== view.me
    || !view.players.some((p) => p.id === view.me && p.alive && p.is_human)) return;
  let workload = byView.get(view);
  if (!workload) { workload = new TurnWorkload(); byView.set(view, workload); }
  return workload;
}

/** The same turn goes on in a newer view of it. */
export function continueWorkload(from: PlayerView, to: PlayerView) {
  const workload = byView.get(from);
  if (workload) byView.set(to, workload);
}

export function listenForWorkload(getState: () => State) {
  const current = () => {
    const s = getState();
    return !s.busy && !document.hidden ? workloadFor(s) : undefined;
  };
  // One contact, including right-click, counted before its release handler can
  // end the turn. Discard pans, pinches and canceled gestures.
  let down: { id: number; x: number; y: number; turn: TurnWorkload } | undefined;
  const cancel = () => { down = undefined; };
  const moved = (e: PointerEvent) => down && Math.hypot(e.clientX - down.x, e.clientY - down.y) > 8;
  const start = (e: PointerEvent) => {
    const turn = current();
    down = turn && e.isTrusted && e.isPrimary ? { id: e.pointerId, x: e.clientX, y: e.clientY, turn } : undefined;
  };
  const move = (e: PointerEvent) => { if (down && e.pointerId === down.id && moved(e)) cancel(); };
  const end = (e: PointerEvent) => {
    if (down && e.isTrusted && e.pointerId === down.id && !moved(e) && current() === down.turn) {
      down.turn.input(e.pointerType === 'touch' ? 'taps' : 'clicks', e.target);
    }
    cancel();
  };
  const key = (e: KeyboardEvent) => {
    if (!e.isTrusted || e.repeat || e.ctrlKey || e.metaKey || e.altKey || e.isComposing || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
    if (e.target instanceof HTMLElement && (e.target.isContentEditable || e.target.closest('input, textarea'))) return;
    current()?.input('key_presses', e.target);
  };
  const abort = new AbortController();
  const opts = { capture: true, passive: true, signal: abort.signal };
  window.addEventListener('pointerdown', start, opts);
  window.addEventListener('pointermove', move, opts);
  window.addEventListener('pointerup', end, opts);
  window.addEventListener('pointercancel', cancel, opts);
  // Child controls blur during an ordinary click. Only cancel on window focus loss.
  window.addEventListener('blur', cancel, { signal: abort.signal });
  window.addEventListener('keydown', key, opts);
  return () => abort.abort();
}
