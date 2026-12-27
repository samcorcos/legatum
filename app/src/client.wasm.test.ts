// Parity of the shared Rust client logic (`crates/client`, through `Game.client_call`) with the TypeScript it will
// replace: reach, route previews, tap intents, units needing orders, the next unit, the decisions (offers to answer
// included), the race and who is not met yet, on real saves,
// for every unit of every living empire and every tile in its range.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { WasmClient } from './wasmClient';
import { reachTiles } from './map/reach';
import { comingTurnMoves, moveBonusSource, planTurns, previewRoute, suresToClear, type RoutePreview } from './path';
import { pointerIntent } from './map/intent';
import { nextUnitNeedingOrders, unitsNeedingOrders } from './orders';
import { pendingDecisions } from './turnFlow';
import { spotsIn } from './airWing';
import { campaignsOf, phaseLabel } from './campaigns';
import { incomingOffers } from './diplomacy';
import { unmetTeam } from './empires';
import { buildTracks } from './vp';
import { dealsOn, mutuallyRevealedResources, offerGoldForecast, offerGptForecast, offerResourcesForecast, freeGold, freeGpt, giftForecast } from './deals';
import { aiDealTargetForTerms, DEAL_KINDS, firstDealKind, proposeAction, unavailableReason } from './quickTrade';
import { dealVerdict } from './dealDraft';
import { relationWith, unqueuedTeams } from './diplomacy';
import { coalitionLine, coalitionTarget } from './rivalWin';
import { coalitionMove } from './warPrompt';
import { buildVpModel } from './vpModel';
import { ledgerEmpires, ledgerRows } from './mobile/pages/race/raceRows';
import { distance, hexAt, tileIndex } from './hex';
import { armyList, cityList, sortArmy } from './mobile/pages/empireLists';
import { recordLine } from './battleRecord';
import { ARTILLERY_HEADLINE, builtInSiege, firesIndirect, HARRYING_HEADLINE, ignoresWounds, isHorseMounted, isNoGoldPlayer } from './data';
import { atWar, canEnter } from './diplomacy';
import { classWords, rankLine, statTiles } from './mobile/pages/unitFacts';
import { strengthBonus } from './promotion';
import { upgradeGain, upgradeStepBreakdown } from './ui/UnitImprovements';
import { classRule, siegeNote } from './unitNotes';
import { ageCards, paymentWords, riskLine, type AgeCard } from './ageCards';
import { firstVeterans, payBlocker, payRows, vpAfter } from './ui/ageCard/payDialog';
import { recommendedCard, turnsToScore } from './pointsAvailable';
import type { DealSuggestion, Faction, Hex, Order, PlayerView, ResourceTerm, TreatyKind, UnitKind, UnitView } from './types';
import { cityExposedLine } from './bombard';
import { capitalLine, capitalMark, replacementKickerLine } from './capitalMark';
import { celticCapture, foreignCityChoice } from './foreignCity';
import { cityFireStatus } from './format';
import { goalCitiesAt, goalCityLine } from './goalCities';
import { chipSupplies, depositRows, missingNote, noDepositText, spareText, supplyChip } from './ui/SupplyChips';
import { pendingSupply } from './ui/productionPurchases';
import { heldEntries, idleEntries, levyUntil, resourceBenefitLines, supplyAtWork, supplyRuleText, usedEntries } from './resources';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
type GameStatics = { client_call(view: string, request: string): string };
let Game: GameStatics;
let client: WasmClient;

const savesDir = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);
const e2eSaves = new URL('../e2e/saves/', import.meta.url);
/** Every current-rules fixture save: plain envelopes and gzipped ones. */
function saves(): { name: string; text: string }[] {
  const plain = readdirSync(fileURLToPath(savesDir)).filter((f) => f.endsWith('.current.legatum'))
    .map((name) => ({ name, text: readFileSync(fileURLToPath(new URL(name, savesDir)), 'utf8') }));
  const zipped = ['p892-race-panel-t203.current.legatum.gz', 'sidebar-mid-t117.current.legatum.gz']
    .filter((name) => existsSync(fileURLToPath(new URL(name, e2eSaves))))
    .map((name) => ({ name, text: gunzipSync(readFileSync(fileURLToPath(new URL(name, e2eSaves)))).toString('utf8') }));
  return [...plain, ...zipped];
}

const viewJsonCache = new WeakMap<PlayerView, string>();
const viewJson = (view: PlayerView): string => {
  let cached = viewJsonCache.get(view);
  if (cached === undefined) {
    cached = JSON.stringify(view);
    viewJsonCache.set(view, cached);
  }
  return cached;
};
const call = <T>(view: PlayerView, request: object): T => JSON.parse(Game.client_call(viewJson(view), JSON.stringify(request))) as T;
const key = (h: Hex) => `${h.q},${h.r}`;
/** Egypt's Chariot Archer: the TS reach prices terrain without its rule (crates/client/src/reach.rs). */
const chariot = (view: PlayerView, u: UnitView) => u.kind === 'Archer' && view.players.find((p) => p.id === u.owner)?.faction === 'Egypt';

/** The views to compare: every living empire's. */
function views(text: string): PlayerView[] {
  const envelope = JSON.parse(text) as { game: string };
  client.load(envelope.game);
  const first = client.view(0);
  return first.players.filter((p) => p.alive && p.id < 64).map((p) => (p.id === 0 ? first : client.view(p.id)));
}

/** Tiles within `radius` of `at` that are on the map. */
function around(view: PlayerView, at: Hex, radius: number): Hex[] {
  const out: Hex[] = [];
  view.tiles.forEach((_, i) => {
    const h = hexAt(i, view.width);
    if (distance(h, at) <= radius && tileIndex(h, view.width, view.height) === i) out.push(h);
  });
  return out;
}

/** The view with deals on and some spare strategic supply made public, so the deal table has terms to price. */
function withDeals(view: PlayerView): PlayerView {
  const spare: Record<number, Record<string, number>> = {};
  for (const p of view.players) if (p.alive) spare[p.id] = p.id % 2 ? { Iron: 2, Oil: 1 } : { Iron: p.id % 3 };
  return { ...view, diplomacy: { ...view.diplomacy, deals: true, spare_supply: spare, commercial_partners: Object.keys(spare).map(Number) } } as PlayerView;
}

/** The view with `team` at `vp` of its target: a runaway the coalition's call names. */
function withVp(view: PlayerView, team: number, vp: number): PlayerView {
  return { ...view, standings: view.standings.map((s) => (s.team === team ? { ...s, vp } : s)) };
}

const DEAL_TERMS: [number, number, ResourceTerm[]][] = [
  [0, 0, []], [40, 0, []], [-30, 5, []], [5000, 0, []], [0, 999, []], [0, -5, [{ resource: 'Iron', amount: 1 }]],
  [0, 0, [{ resource: 'Oil', amount: -3 }, { resource: 'Iron', amount: 2 }]], [10, 0, [{ resource: 'Iron', amount: -1 }]],
] as [number, number, ResourceTerm[]][];

const QUOTES: (DealSuggestion | null)[] = [
  null,
  { acceptable: true, gold: 20, affordable: true } as DealSuggestion,
  { acceptable: true, gold: -15, affordable: true } as DealSuggestion,
  { acceptable: true, gold: 0, affordable: true } as DealSuggestion,
  { acceptable: false, gold: 0, reason: 'They distrust you.' } as DealSuggestion,
  { acceptable: false, gold: 0 } as DealSuggestion,
  { acceptable: false, gold: 0, no_answer: true } as DealSuggestion,
];

/** The deal table's figures, the coalition's call and the Score ledger against the TS (crates/client: deals,
 *  coalition, ledger). */
function compareDiplomacy(view: PlayerView, verdicts: boolean, seen: { coalitions: number; moves: number; revealed: number; lines: number }) {
  const deal = withDeals(view);
  expect(dealsOn(deal)).toBe(true);
  // A wasm call parses the whole view: three met rivals a view keep the test fast, every term set on the first.
  const rivals = deal.standings.filter((s) => s.team !== deal.team && !unmetTeam(deal, s.team)).slice(0, 3);
  rivals.forEach((s, n) => {
    const team = s.team;
    for (const [gold, gpt, resources] of n === 0 ? DEAL_TERMS : DEAL_TERMS.slice(4, 7)) {
      const label = `deal with team ${team} at ${gold}/${gpt}/${JSON.stringify(resources)} (player ${deal.me})`;
      const r = call<Record<string, unknown>>(deal, { m: 'deal_terms', team, gold, gpt, resources });
      expect(r.gold, label).toEqual(offerGoldForecast(deal, gold, []));
      expect(r.gpt, label).toEqual(offerGptForecast(deal, gpt, []));
      expect(r.resources, label).toEqual(offerResourcesForecast(deal, team, resources, []));
      expect(r.free_gold, label).toEqual(freeGold(deal, []));
      expect(r.free_gpt, label).toEqual(freeGpt(deal, []));
      expect(r.revealed, label).toEqual(mutuallyRevealedResources(deal, team, resources));
      seen.revealed += (r.revealed as unknown[]).length;
      expect(r.target, label).toEqual(aiDealTargetForTerms(deal, team, resources)?.id ?? null);
      expect(r.first, label).toEqual(firstDealKind(deal, team));
      expect(r.kinds, label).toEqual(DEAL_KINDS.map((kind) => {
        const a = proposeAction(deal, team, kind);
        return { kind, why: !a || a.blocked_reason ? unavailableReason(deal, team, kind, relationWith(deal, team), a, true) : null };
      }));
    }
    if (!verdicts || n > 0) return;
    for (const kind of DEAL_KINDS as TreatyKind[]) for (const quote of QUOTES) for (const [gold, gpt, resources] of [DEAL_TERMS[0], DEAL_TERMS[1], DEAL_TERMS[2], DEAL_TERMS[5]]) {
      const has = resources.length > 0;
      const ts = dealVerdict(deal, team, kind, gold, gpt, has, quote ? { status: 'done', quote } : { status: 'none', reason: 'human' });
      expect(call(deal, { m: 'deal_verdict', team, kind, gold, gpt, has_resources: has, quote }), `verdict ${kind} ${JSON.stringify(quote)} at ${gold}/${gpt}`)
        .toEqual(ts);
    }
  });
  // The coalition: as the save stands, then with each met rival 1 VP from its target and 4 VP ahead.
  const variants = [view, ...view.standings.filter((s) => s.team !== view.team).slice(0, 2).flatMap((s) => [withVp(view, s.team, Math.max(0, s.target - 1)), withVp(view, s.team, 4)])];
  // And with every rival playing one people, so each line has to say which empire it means.
  const people = view.players.find((p) => p.team !== view.team)?.faction;
  const twins = { ...view, players: view.players.map((p) => (p.team === view.team || !people ? p : { ...p, faction: people })) };
  const near = view.standings.find((s) => s.team !== view.team && !unmetTeam(view, s.team));
  if (near) variants.push(withVp(twins, near.team, Math.max(0, near.target - 1)));
  for (const v of variants) {
    const r = call<{ team: number; line: string; allies: number[]; move: { kind: string; label?: string; why?: string } | null } | null>(v, { m: 'coalition', orders: [] });
    const t = coalitionTarget(v);
    expect(r?.team ?? null, 'coalition target').toEqual(t?.team ?? null);
    if (!t || !r) continue;
    seen.coalitions++;
    expect(r.line).toEqual(coalitionLine(v, t));
    const canDeclare = !!t.declare && 'action' in t.declare;
    const allies = canDeclare ? unqueuedTeams(v, [], t.offers.map((o) => o.team)) : [];
    expect(r.allies).toEqual(allies);
    const m = coalitionMove(v, t, allies, []);
    expect(r.move?.kind ?? null, 'coalition move').toEqual(m?.kind ?? null);
    if (m) seen.moves++;
    if (m && m.kind !== 'queued') expect(r.move?.label ?? r.move?.why).toEqual('label' in m ? m.label : 'why' in m ? m.why : undefined);
  }
  // The Score ledger: every page and every line.
  const model = buildVpModel(view);
  const ledger = call<{ pages: { name: string; lines: unknown[] }[]; unmet: number }>(view, { m: 'ledger' });
  expect(ledger.pages.map((p) => ({ name: p.name, lines: p.lines })), 'ledger').toEqual(ledgerEmpires(model).map((p) => ({
    name: p.e.isMe ? 'You' : p.e.name,
    lines: ledgerRows(model, p.e).map((l) => ({ kind: l.kind, label: l.label, value: l.value, vp: l.vp, ...(l.progress ? { progress: l.progress } : {}) })),
  })));
  seen.lines += ledger.pages.reduce((n, p) => n + p.lines.length, 0);
  expect(ledger.unmet).toEqual(model.empires.filter((e) => e.unmet).length);
}

/** Coalition moves compared across the saves: some save must have one. */
let coalitionMoves = 0;

type RustRoute = { path: Hex[] | null; steps: { hex: Hex; turn: number; ends_turn: boolean }[]; attack: boolean; risk: { hex: Hex; unit: number; stays: boolean; detour?: boolean; reserved?: boolean; persistent?: boolean; destination?: boolean } | null; crossed: Hex[]; danger?: 'leaving' | 'way' };

type RustTile = { key: string; icon: string; value: string; word: string; tip: string; bad: boolean; parts: { label: string; amount: number }[] };
type RustFacts = { facts: { tiles: RustTile[]; class_words: string; class_rule: { name: string; rule: string } | null; rank: string | null; next: string | null; record: string | null; notes: string[] };
  gain: string | null; steps: { label: string; amount: number }[] };

/** The web unit page's words about `u` (UnitPage.tsx, unitCardModel.ts), as the native page's `unit_facts` returns them. */
function webFacts(view: PlayerView, u: UnitView) {
  const faction = view.players.find((p) => p.id === u.owner)?.faction as Faction;
  const kind = u.kind as UnitKind;
  const level = u.level ?? 0;
  const mine = u.owner === view.me;
  const tile = view.tiles[tileIndex(u.pos, view.width, view.height)];
  const notes: string[] = [];
  // The web page says this in the unit's blurb, which the native page doesn't show.
  if (isHorseMounted(kind)) notes.push(HARRYING_HEADLINE);
  if (u.siege || builtInSiege(kind)) notes.push(siegeNote(view, u));
  if (firesIndirect(kind)) notes.push(ARTILLERY_HEADLINE);
  if (mine && tile?.terrain === 'Coast') notes.push('Embarked on Coast: no terrain defence or fortification bonus.');
  if (mine && !canEnter(view, kind, tile?.owner ?? null)) notes.push('Closed foreign territory: no attacks, healing or fortification. Every move must bring it closer to an exit.');
  if (mine && u.military && u.fortify > 0) notes.push(`Resting defence +${u.fortify}.`);
  const price = u.upgrade_breakdown;
  return {
    tiles: statTiles(u, { moves: comingTurnMoves(view, u), moveBonus: moveBonusSource(view, u), fullStrength: u.strength + strengthBonus(u.strength, level), idleLoss: (u.unsupplied || u.unsupplied_steel) ? u.unsupplied_loss ?? 0 : 0, level, mine, onHills: tile?.terrain === 'Hills', woundsIgnored: ignoresWounds(faction, kind) })
      .map((t) => ({ key: t.key, icon: t.icon, value: t.value, word: t.word, tip: t.tip, bad: !!t.bad })),
    class_words: classWords(kind, u.military),
    class_rule: u.military ? classRule(kind) : null,
    ...rankLine(u, faction),
    record: recordLine(u.record),
    notes,
    gain: u.upgrade_to ? upgradeGain(u, faction, u.upgrade_to) : null,
    steps: u.upgrade_to && price && price.total > 0
      ? upgradeStepBreakdown(price, kind, u.upgrade_steps?.length ? u.upgrade_steps : [u.upgrade_to], faction).parts.map(([label, amount]) => ({ label, amount })) : [],
  };
}

describe.skipIf(!available)('the Rust client agrees with the TypeScript on real saves', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game as GameStatics;
    client = new WasmClient(mod.Game);
  });

  const list = available ? saves() : [];
  it('has fixture saves to compare', () => { expect(list.length).toBeGreaterThanOrEqual(6); });
  /** Planner options the saves exercised: a route left exposed to known enemies, and a friend sure to clear its tile. */
  const planner = { danger: 0, cleared: 0 };

  for (const save of list) {
    it(`${save.name}: reach, routes, intents and decisions match`, () => {
      let units = 0;
      let routes = 0;
      for (const view of views(save.text)) {
        const own = view.units.filter((u) => u.owner === view.me);
        // Reach.
        const reach = call<Record<string, number[]>>(view, { m: 'reach_all' });
        for (const u of own) {
          if (chariot(view, u)) continue;
          expect(reach[u.id], `reach of ${u.kind} #${u.id} (player ${view.me})`).toEqual([...reachTiles(view, u)].sort((a, b) => a - b));
        }
        // Routes to every tile in range: reach plus a ring beyond it.
        const moves: [number, Hex][] = own.flatMap((u) => around(view, u.pos, Math.min(u.max_moves + 2, 6)).map((h): [number, Hex] => [u.id, h]));
        const rust = call<RustRoute[]>(view, { m: 'routes', moves });
        moves.forEach(([id, to], i) => {
          const u = own.find((x) => x.id === id)!;
          const ts = previewRoute(view, u.pos, to, [], u.id);
          const label = `route of ${u.kind} #${u.id} (player ${view.me}) from ${key(u.pos)} to ${key(to)}`;
          const r = rust[i];
          expect(r.path, label).toEqual(ts.path);
          expect(r.risk, label).toEqual(ts.risk ? { hex: ts.risk.hex, unit: ts.risk.unit.id, stays: ts.risk.stays,
            ...(ts.risk.detour ? { detour: true } : {}), ...(ts.risk.reserved ? { reserved: true } : {}),
            ...(ts.risk.persistent ? { persistent: true } : {}), ...(ts.risk.destination ? { destination: true } : {}) } : null);
          expect(r.crossed, label).toEqual(ts.crossed ?? []);
          if (ts.path) {
            const crossed = new Set((ts.crossed ?? []).map(key));
            const steps = planTurns(view, ts.path, u.pos, u.max_moves, (h) => crossed.has(key(h)), u);
            expect(r.steps.map((s) => ({ hex: s.hex, turn: s.turn, endsTurn: s.ends_turn })), label).toEqual(steps);
          }
          routes++;
        });
        // Routes again with a plan: every other unit moving (by goto or a confirmed path), so friends that move out,
        // reserved first steps and confirmed routes are all in play.
        const orders: Order[] = own.flatMap((u, i): Order[] => {
          const far = Math.max(-1, ...(reach[u.id] ?? []));
          if (far < 0 || i % 3 === 2) return [];
          const to = hexAt(far, view.width);
          if (i % 3 === 0) return [{ type: 'MoveUnit', unit: u.id, to }];
          const path = previewRoute(view, u.pos, to, [], u.id).path;
          return path ? [{ type: 'MoveUnitPath', unit: u.id, to, path }] : [];
        });
        const planned: [number, Hex][] = own.flatMap((u) => (reach[u.id] ?? []).map((i): [number, Hex] => [u.id, hexAt(i, view.width)]));
        const withPlan = call<RustRoute[]>(view, { m: 'routes', orders, moves: planned });
        planned.forEach(([id, to], i) => {
          const u = own.find((x) => x.id === id)!;
          const ts = previewRoute(view, u.pos, to, orders, u.id);
          const label = `planned route of ${u.kind} #${u.id} (player ${view.me}) to ${key(to)}`;
          expect(withPlan[i].path, label).toEqual(ts.path);
          expect(withPlan[i].risk?.unit ?? null, label).toEqual(ts.risk?.unit.id ?? null);
          expect(withPlan[i].risk?.reserved ?? false, label).toEqual(ts.risk?.reserved ?? false);
          routes++;
        });
        expect(call<number[]>(view, { m: 'units_needing_orders', orders })).toEqual(unitsNeedingOrders(view, orders).map((u) => u.id));
        // The player's planner, with every option the web uses (commands.ts, MapCards.tsx): round known enemy reach and
        // through friends sure to clear their tile (from this client's forecasts), each planned route again as an exact
        // route, and a Shift stop's leg from the end of a route (`from`). The danger and crossed friends must agree too.
        const sure = suresToClear(view, (unit, at) => client.forecast(view.me, unit, at, 'Melee'));
        const clears = (friend: UnitView, target: Hex) => { const yes = sure(friend, target); if (yes) planner.cleared++; return yes; };
        const sameRoute = (r: RustRoute, ts: RoutePreview, label: string) => {
          expect(r.path, label).toEqual(ts.path);
          expect(r.risk?.unit ?? null, label).toEqual(ts.risk?.unit.id ?? null);
          expect(r.risk?.hex ?? null, label).toEqual(ts.risk?.hex ?? null);
          expect(r.danger ?? null, label).toEqual(ts.danger ?? null);
          if (r.danger) planner.danger++;
          expect(r.crossed, label).toEqual(ts.crossed ?? []);
        };
        const player = { avoid_enemy_reach: true, clears: true };
        for (const u of own) {
          // A move is planned with the unit's own order left out (commands.ts `otherOrders`).
          const others = orders.filter((o) => !('unit' in o && o.unit === u.id));
          const tos = (reach[u.id] ?? []).map((i) => hexAt(i, view.width));
          const guarded = call<RustRoute[]>(view, { m: 'routes', orders: others, moves: tos.map((to) => [u.id, to]), options: tos.map(() => player) });
          tos.forEach((to, i) => {
            const label = `player route of ${u.kind} #${u.id} (player ${view.me}) to ${key(to)}`;
            const ts = previewRoute(view, u.pos, to, others, u.id, { avoidEnemyReach: true, clears });
            sameRoute(guarded[i], ts, label);
            if (ts.path) {
              const crossed = new Set((ts.crossed ?? []).map(key));
              const steps = planTurns(view, ts.path, u.pos, u.max_moves, (h) => crossed.has(key(h)), u);
              expect(guarded[i].steps.map((s) => ({ hex: s.hex, turn: s.turn, endsTurn: s.ends_turn })), label).toEqual(steps);
            }
            routes++;
          });
        }
        const exactMoves = planned.filter((_, i) => withPlan[i].path?.length);
        // Friends attacking an adjacent enemy unit: a sure kill (by this client's forecast) clears the way, so the
        // other units plan routes past each attacker with its attack queued.
        for (const attacker of own.filter((u) => u.military)) {
          const target = view.units.find((v) => v.military && distance(v.pos, attacker.pos) === 1 && atWar(view, v.owner));
          if (!target) continue;
          const attack: Order[] = [{ type: 'MoveUnit', unit: attacker.id, to: target.pos }];
          for (const u of own.filter((x) => x.id !== attacker.id && x.military && distance(x.pos, attacker.pos) <= 3)) {
            const tos = around(view, attacker.pos, 2);
            const rust = call<RustRoute[]>(view, { m: 'routes', orders: attack, moves: tos.map((to) => [u.id, to]), options: tos.map(() => player) });
            tos.forEach((to, i) => {
              const label = `route of ${u.kind} #${u.id} (player ${view.me}) past an attacking #${attacker.id} to ${key(to)}`;
              sameRoute(rust[i], previewRoute(view, u.pos, to, attack, u.id, { avoidEnemyReach: true, clears }), label);
              routes++;
            });
          }
        }
        const exactPaths = exactMoves.map(([id, to]) => withPlan[planned.findIndex(([pid, pto]) => pid === id && key(pto) === key(to))].path!);
        const exact = call<RustRoute[]>(view, { m: 'routes', orders, moves: exactMoves, options: exactPaths.map((p) => ({ ...player, exact: p })) });
        exactMoves.forEach(([id, to], i) => {
          const u = own.find((x) => x.id === id)!;
          const label = `exact route of ${u.kind} #${u.id} (player ${view.me}) to ${key(to)}`;
          sameRoute(exact[i], previewRoute(view, u.pos, to, orders, u.id, { avoidEnemyReach: true, clears, exact: exactPaths[i] }), label);
          routes++;
        });
        for (const u of own.slice(0, 8)) {
          const far = Math.max(-1, ...(reach[u.id] ?? []));
          if (far < 0) continue;
          const from = hexAt(far, view.width);
          const others = orders.filter((o) => !('unit' in o && o.unit === u.id));
          const tos = around(view, from, 3);
          const legs = call<RustRoute[]>(view, { m: 'routes', orders: others, moves: tos.map((to) => [u.id, to]), options: tos.map(() => ({ from, clears: true })) });
          tos.forEach((to, i) => {
            const label = `stop leg of ${u.kind} #${u.id} (player ${view.me}) from ${key(from)} to ${key(to)}`;
            sameRoute(legs[i], previewRoute(view, from, to, others, u.id, { clears }), label);
            routes++;
          });
        }
        // Intents: with nothing selected, then with each own unit, over its range.
        for (const selected of [null, ...own]) {
          const tiles = selected ? around(view, selected.pos, 3) : own.slice(0, 3).flatMap((u) => around(view, u.pos, 2));
          for (const mode of ['normal', 'move', 'ranged'] as const) {
            const rustIntents = call<string[]>(view, { m: 'intents', selected: selected?.id ?? null, mode, tiles });
            expect(rustIntents, `intents with ${selected ? `#${selected.id}` : 'nothing'} selected, ${mode}`)
              .toEqual(tiles.map((h) => pointerIntent(view, selected, h, mode)));
          }
        }
        // Units needing orders, the sweep, and the 2a decisions.
        expect(call<number[]>(view, { m: 'units_needing_orders', orders: [] })).toEqual(unitsNeedingOrders(view, []).map((u) => u.id));
        const noAir = !(view.aircraft ?? []).some((a) => a.owner === view.me);
        if (noAir) {
          for (const current of [null, ...own.map((u) => u.id)]) {
            expect(call<number | null>(view, { m: 'next_unit', orders: [], current }), `next after ${current}`)
              .toEqual(nextUnitNeedingOrders(view, [], current)?.id ?? null);
          }
        }
        const rustDecisions = call<{ kind: string; id?: number }[]>(view, { m: 'pending_decisions', orders: [] });
        const tsDecisions = pendingDecisions(view, []).filter((d) => d.kind === 'unit' || d.kind === 'city' || d.kind === 'research');
        expect(rustDecisions.filter((d) => d.kind === 'unit').map((d) => d.id)).toEqual(tsDecisions.filter((d) => d.kind === 'unit' && !d.released).map((d) => 'id' in d && d.id));
        // Land and sea units' promotions (an aircraft's is an `air` decision there).
        expect(rustDecisions.filter((d) => d.kind === 'promotion').map((d) => d.id))
          .toEqual(pendingDecisions(view, []).flatMap((d) => (d.kind === 'promotion' && view.units.some((u) => u.id === d.id) ? [d.id] : [])));
        expect(rustDecisions.some((d) => d.kind === 'research')).toBe(tsDecisions.some((d) => d.kind === 'research'));
        // An emptied queue asks, unless a goal will fill it.
        const goalTech = view.research.catalog.find((t) => !view.research.known.includes(t.tech))?.tech ?? null;
        for (const tech of [null, goalTech]) {
          const plan: Order[] = [{ type: 'SetResearchQueue', techs: [] }, { type: 'SetResearchGoal', tech }];
          expect(call<{ kind: string }[]>(view, { m: 'pending_decisions', orders: plan }).some((d) => d.kind === 'research'), `research goal ${tech}`)
            .toBe(pendingDecisions(view, plan).some((d) => d.kind === 'research'));
        }
        // Air targets around each own city (the air wing's target list), and the campaigns.
        type RustSpot = { at: Hex; name: string; owner: number; city: boolean; camp: boolean; surprise: boolean };
        const ranges = [3, 8];
        const spots = call<{ city: number; range: number; hostile: RustSpot[]; peaceful: RustSpot[] }[]>(view, { m: 'air_spots', orders: [], ranges });
        const strip = (s: { at: Hex; name: string; owner: number; city: boolean }) => ({ at: s.at, name: s.name, owner: s.owner, city: s.city });
        spots.forEach((r) => {
          const city = view.cities.find((c) => c.id === r.city)!;
          const ts = spotsIn(view, city, r.range, []);
          const label = `air targets within ${r.range} of ${city.name} (player ${view.me})`;
          expect(r.hostile.map(strip), label).toEqual(ts.hostile.map(strip));
          expect(r.peaceful.map(strip), label).toEqual(ts.peaceful.map(strip));
        });
        expect(spots.length).toBe(view.cities.filter((c) => c.owner === view.me).length * ranges.length);
        expect(call<{ city: number; members: number[]; label: string }[]>(view, { m: 'campaigns', orders: [] }))
          .toEqual(campaignsOf(view, []).map((c) => ({ city: c.city, members: c.members.map((u) => u.id), label: phaseLabel(c) })));
        // Offers and calls to answer, by id: with nothing queued, and with a War on each offer's sender queued
        // (it settles the offer: playtest 8.9.2).
        const diplomacyIds = (ds: { kind: string; id?: number }[]) => ds.filter((d) => d.kind === 'diplomacy').map((d) => d.id);
        expect(diplomacyIds(rustDecisions)).toEqual(diplomacyIds(pendingDecisions(view, []) as { kind: string; id?: number }[]));
        for (const p of incomingOffers(view)) {
          const war: Order[] = [{ type: 'DeclareWar', against: p.from === view.team ? p.to : p.from, breach: false }];
          expect(diplomacyIds(call(view, { m: 'pending_decisions', orders: war })), `offer ${p.id} with War on its sender`)
            .toEqual(diplomacyIds(pendingDecisions(view, war) as { kind: string; id?: number }[]));
        }
        // The lists of cities and units: the same rows in the same order, as the turn starts and with a plan. The build's
        // own name may be shorter (an improvement's direction is on the city's page), and aircraft are not listed yet.
        type CityRow = { id: number; item: unknown; doing: string; turns: number | null; bad: boolean; production: number };
        type ArmyRow = { id: number; kind: string; name: string; named: string | null; hp: number; status: string; place: string | null };
        const egypt = view.players.find((p) => p.id === view.me)?.faction === 'Egypt';
        const edits: Order[] = view.cities.filter((c) => c.owner === view.me && c.detail).map((c, i): Order => {
          const options = c.detail!.options;
          return { type: 'SetProductionQueue', city: c.id, queue: i % 3 === 2 ? [] : [options[(i * 7) % options.length]!.item] };
        });
        for (const plan of [[], [...orders, ...edits]]) {
          const lists = call<{ cities: CityRow[]; army: ArmyRow[] }>(view, { m: 'empire_lists', orders: plan });
          const status = (text: string) => text.split(' · ').slice(1).join(' · ');
          const cities = cityList(view, plan, 'build');
          expect(lists.cities.map((c) => ({ id: c.id, item: c.item, status: status(c.doing), turns: c.turns, bad: c.bad })), `cities of player ${view.me}`)
            .toEqual(cities.map(({ row, doing }) => ({ id: row.id, item: doing.item, status: status(doing.text), turns: doing.turns, bad: doing.bad })));
          // Egypt's page counts no Production while a city grows or makes nothing (`cityStats`).
          if (!egypt) expect(lists.cities.map((c) => c.production)).toEqual(cities.map(({ row }) => row.production));
          expect(lists.army.map(({ id, kind, name, named, hp, status, place }) => ({ id, kind, name, named, hp, status, where: place })), `army of player ${view.me}`)
            .toEqual(sortArmy(armyList(view, plan).filter((u) => !u.air), 'idle').map(({ id, kind, name, named, hp, status, where }) => ({ id, kind, name, named, hp, status, where })));
        }
        // The race: the same teams in the same order and ranks, the same empires hidden as not met, and the same
        // people's painting on each row (RacePage.tsx: the row's first member, none for an unmet empire).
        if (!view.players.some((p) => p.score?.length)) {
          const race = call<{ team: number; rank: number; unmet: boolean; face: string | null }[]>(view, { m: 'race' });
          const tracks = buildTracks(view, { aliveOnly: true });
          expect(race.map((r) => [r.team, r.rank]), 'race order').toEqual(tracks.map((t) => [t.team, t.rank]));
          expect(race.map((r) => r.unmet), 'unmet empires').toEqual(tracks.map((t) => unmetTeam(view, t.team)));
          const faces = new Map(buildVpModel(view).rows.map((r) => [r.team, r.unmet ? null : r.members[0]!.faction]));
          expect(race.map((r) => r.face), 'faces').toEqual(tracks.map((t) => faces.get(t.team)));
        }
        units += own.length;
      }
      expect(units).toBeGreaterThan(0);
      expect(routes).toBeGreaterThan(0);
    }, 300_000);

    it(`${save.name}: the unit page's words match`, () => {
      let compared = 0;
      for (const view of views(save.text)) {
        const rust = call<Record<string, RustFacts>>(view, { m: 'unit_facts' });
        for (const u of view.units) {
          // Barbarians and aircraft have no unit page of this kind.
          if (!view.players.some((p) => p.id === u.owner)) continue;
          const { facts, gain, steps } = rust[u.id];
          const label = `${u.kind} #${u.id} seen by player ${view.me}`;
          expect({ ...facts, gain, steps, tiles: facts.tiles.map(({ parts: _parts, ...t }) => t) }, label)
            .toEqual(webFacts(view, u));
          // No hidden math: the parts of a figure add up to it.
          for (const t of facts.tiles) {
            if (t.parts.length) expect(t.parts.reduce((sum, p) => sum + p.amount, 0), `${label}: ${t.key}`).toBe(Number(t.value));
          }
          compared++;
        }
      }
      expect(compared).toBeGreaterThan(0);
    }, 300_000);

    it(`${save.name}: the deal table, the coalition and the Score ledger match`, () => {
      const seen = { coalitions: 0, moves: 0, revealed: 0, lines: 0 };
      views(save.text).forEach((view, i) => compareDiplomacy(view, i === 0, seen));
      // Each save exercises the coalition (a rival moved near its target), resources and the ledger.
      expect(seen.coalitions, 'coalition targets').toBeGreaterThan(0);
      expect(seen.revealed, 'revealed resources').toBeGreaterThan(0);
      expect(seen.lines, 'ledger lines').toBeGreaterThan(0);
      coalitionMoves += seen.moves;
    }, 300_000);
  }

  it('the saves exercise the planner\'s options', () => {
    expect(planner.danger, 'routes known enemies can catch').toBeGreaterThan(0);
    expect(planner.cleared, 'friends sure to clear their tile').toBeGreaterThan(0);
  });

  // Supply chips and their tips (`crates/client/src/supply.rs`): the chip, what uses the supply and where, the spare
  // and the deposits.
  it('supply chips and their tips match', () => {
    let tips = 0;
    let used = 0;
    for (const save of list) {
      for (const view of views(save.text)) {
        const faction = view.players.find((p) => p.id === view.me)?.faction;
        const ts = chipSupplies(view).map((s) => {
          const chip = supplyChip(view, s);
          const levy = levyUntil(view, s);
          return {
            chip: { resource: s.resource, name: chip.name, short: chip.short, missing: chip.missing, summary: chip.summary.replace(/ (Click|Tap) to see what uses it\.$/, ''), idle: chip.idle },
            atWork: supplyAtWork(s),
            missing: chip.missing ? missingNote(view, s) : null,
            users: usedEntries(view, s),
            held: heldEntries(view, s),
            idle: idleEntries(view, s),
            spare: Math.max(0, s.spare),
            spareText: spareText(s, view.research.era, faction, levy, view),
            deposits: depositRows(s, view, faction),
            signed: ['Germany: deposits supply double', ...s.supplied.parts.slice(s.deposits?.length ?? 0).map(([label]) => label)],
            noDeposit: noDepositText(s, chip.missing),
            rule: supplyRuleText(s.resource, faction),
          };
        });
        expect(call<unknown[]>(view, { m: 'supply' }), `${save.name} supply (player ${view.me})`).toEqual(ts);
        tips += ts.length;
        used += ts.reduce((n, t) => n + t.users.length, 0);
      }
    }
    expect(tips, 'supply tips compared').toBeGreaterThan(0);
    expect(used, 'supply users compared').toBeGreaterThan(0);
  }, 300_000);

  it('supply chips and their tips match with queued orders (#3347)', () => {
    let checked = 0;
    for (const save of list) {
      for (const view of views(save.text)) {
        const supplies = chipSupplies(view);
        const ownCities = view.cities.filter((c) => c.owner === view.me && c.detail);
        if (!supplies.length || !ownCities.length) continue;
        const orders: Order[] = [];
        // Queue a strategic build or switch off an existing strategic build in the first city.
        const city0 = ownCities[0]!;
        const strategicOpt = city0.detail!.options.find((o) => o.supply_need && !o.resource_blocker && o.item.kind === 'Unit');
        const plainOpt = city0.detail!.options.find((o) => !o.supply_need && o.item.kind === 'Unit');
        if (strategicOpt) orders.push({ type: 'SetProductionQueue', city: city0.id, queue: [strategicOpt.item] });
        else if (plainOpt && city0.detail!.producing) orders.push({ type: 'SetProductionQueue', city: city0.id, queue: [plainOpt.item] });
        // Queue a BuyItem if a city can buy a strategic unit.
        const buyCity = ownCities.find((c) => c.detail!.options.some((o) => o.supply_need && o.buy_cost !== null && o.buy_cost <= view.economy.gold));
        if (buyCity) {
          const buyOpt = buyCity.detail!.options.find((o) => o.supply_need && o.buy_cost !== null && o.buy_cost <= view.economy.gold)!;
          orders.push({ type: 'BuyItem', city: buyCity.id, item: buyOpt.item });
        }
        // Queue an UpgradeUnit and a DisbandUnit on distinct owned strategic units when present.
        const upg = view.units.find((u) => u.owner === view.me && u.upgrade_need && (u.upgrade_cost ?? 0) <= view.economy.gold);
        if (upg) orders.push({ type: 'UpgradeUnit', unit: upg.id });
        const disband = view.units.find((u) => u.owner === view.me && u.id !== upg?.id && (u.siege || u.kind === 'Pikeman' || u.kind === 'Musketman' || u.kind === 'Rifleman'));
        if (disband) orders.push({ type: 'DisbandUnit', unit: disband.id });
        if (!orders.length) continue;

        const faction = view.players.find((p) => p.id === view.me)?.faction;
        const run = (errs: { index: number; message: string }[]) => {
          const pending = pendingSupply(view, orders, errs);
          const ts = supplies.map((s) => {
            const effective = pending.effectiveSupply(s);
            const chip = supplyChip(view, s, orders, errs);
            const levy = levyUntil(view, effective);
            const rawHeld = heldEntries(view, effective);
            const held = pending.replacedCities.size
              ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedCities.has(t.id)))
              : rawHeld;
            const queued = pending.entries
              .filter((e) => e.resource === s.resource)
              .map((e) => ({ label: e.label, count: e.delta, targets: e.targets }));
            return {
              chip: { resource: s.resource, name: chip.name, short: chip.short, missing: chip.missing, summary: chip.summary.replace(/ (Click|Tap) to see what uses it\.$/, ''), idle: chip.idle },
              atWork: supplyAtWork(effective),
              missing: chip.missing ? missingNote(view, effective) : null,
              users: usedEntries(view, effective),
              held,
              ...(queued.length ? { queued } : {}),
              idle: idleEntries(view, effective),
              spare: Math.max(0, effective.spare),
              spareText: spareText(effective, view.research.era, faction, levy, view),
              deposits: depositRows(effective, view, faction),
              signed: ['Germany: deposits supply double', ...effective.supplied.parts.slice(effective.deposits?.length ?? 0).map(([label]) => label)],
              noDeposit: noDepositText(effective, chip.missing),
              rule: supplyRuleText(s.resource, faction),
            };
          });
          expect(call<unknown[]>(view, { m: 'supply', orders, errors: errs }), `${save.name} supply with orders (player ${view.me})`).toEqual(ts);
        };
        run([]);
        if (orders.length > 1) run([{ index: orders.length - 1, message: 'Rejected' }]);
        checked += 1;
      }
    }
    expect(checked, 'views with queued orders compared').toBeGreaterThan(0);
  }, 300_000);

  // What the phone says of a place that is not yours (`crates/client/src/look.rs`): the resources' benefits, and every
  // foreign city's lines and what the unit in hand can do to it.
  it('the looks at a tile and a foreign city match', () => {
    let attacks = 0;
    let marks = 0;
    // The phone's newer words for the same facts, and names only for empires met: compared with every empire met, since
    // the web still names one that is not (the phone's own tests are in `crates/native/tests/look.rs`).
    const metAll = (v: PlayerView): PlayerView => ({ ...v, diplomacy: { ...v.diplomacy, met: [...new Set(v.players.map((p) => p.team))] } } as PlayerView);
    const fires = (v: PlayerView, c: PlayerView['cities'][number]) => (!c.visible || !c.walls ? null
      : cityFireStatus(v, c).text.replace('fires at units within 2 tiles', 'fires at one enemy within 2 tiles each turn'));
    const burns = (text: string | undefined) => text?.replace('Taking it keeps it: an original capital is never burnt', 'An original capital never burns. You keep it.') ?? null;
    for (const save of list) {
      for (const seen of views(save.text)) {
        const view = metAll(seen);
        const faction = view.players.find((p) => p.id === view.me)?.faction;
        const resources = [...new Set(view.tiles.flatMap((t) => (t.resource ? [t.resource] : [])))];
        const foreign = view.cities.filter((c) => c.owner !== view.me);
        const near = (u: UnitView) => Math.min(...foreign.map((c) => distance(c.pos, u.pos)));
        const attacker = view.units.filter((u) => u.owner === view.me && u.military && u.occupation_lock == null)
          .sort((a, b) => near(a) - near(b))[0]?.id ?? null;
        const ts = {
          benefits: resources.map((r) => resourceBenefitLines(r, view.research.known, faction)),
          cities: foreign.map((c) => {
            const mark = capitalMark(view, c);
            const goal = goalCitiesAt(view, c.id)[0];
            const choice = foreignCityChoice(view, c, attacker, []);
            if (choice?.canAttack) attacks++;
            if (mark) marks++;
            return {
              city: c.id,
              capital: mark && capitalLine(view, mark),
              replaced: replacementKickerLine(view, c),
              exposed: cityExposedLine(view, c),
              fire: fires(view, c),
              goal: goal ? goalCityLine(view, goal) : null,
              celts: burns(celticCapture(view, c)?.line),
              choice: choice && {
                team: choice.team, relation: choice.state, declared: choice.declared,
                no_war: !choice.atWar && !('action' in choice.war) ? choice.war.blocked : null,
                unit: choice.unit?.id ?? null, ranged: choice.ranged, bow: choice.bow, tiles: choice.tiles,
                in_range: choice.inRange, can_attack: choice.canAttack, can_shoot: choice.canShoot,
              },
            };
          }),
        };
        expect(call(view, { m: 'look', attacker, resources }), `${save.name} looks (player ${view.me})`).toEqual(ts);
      }
    }
    expect(attacks, 'attacks at hand compared').toBeGreaterThan(0);
    expect(marks, 'original capitals compared').toBeGreaterThan(0);
  }, 300_000);

  it('compared a coalition move on some save', () => { expect(coalitionMoves).toBeGreaterThan(0); });

  // Age cards and paying one (`crates/client/src/age_cards.rs`), and Gold to a teammate (`diplomacy::gift_teammates`).
  it('Age cards, their Pay plate and gifts to a teammate match', () => {
    let cards = 0;
    let mates = 0;
    for (const save of list) {
      for (const view of views(save.text)) {
        const orders: Order[] = [];
        const ts = ageCards(view, orders);
        const rust = call<{ cards: { card: AgeCard; rows: unknown; vp: unknown; risk: string; words: string; first: number[]; blocker: string | null; turns: number | null }[]; recommended: number | null }>(view, { m: 'age_cards', orders });
        expect(rust.cards.map((c) => c.card), `${save.name} cards (player ${view.me})`).toEqual(ts);
        rust.cards.forEach((r, i) => {
          const c = ts[i];
          const first = firstVeterans(c);
          expect(r.rows, `${c.name} rows`).toEqual(payRows(view, c));
          expect(r.vp).toEqual(vpAfter(view, c));
          expect(r.risk).toEqual(riskLine(c));
          expect(r.words).toEqual(paymentWords(c));
          expect(r.first).toEqual(first);
          expect(r.blocker).toEqual(payBlocker(c, first));
          expect(r.turns).toEqual(turnsToScore(view, c));
          cards++;
        });
        expect(rust.recommended, `${save.name} recommended card`).toEqual(recommendedCard(view, ts.filter((c) => c.paid), null)?.era ?? null);
        // Gifts: who can take one, and the forecast of 50 Gold; a finished game as if it went on too, so the team
        // game's last turn counts.
        for (const v of [view, { ...view, finished: false }]) {
          const gifts = call<{ to: number; forecast: { keep: number; theirs: number | null } }[]>(v, { m: 'team_gifts', orders, amount: 50 });
          const tsMates = isNoGoldPlayer(v) || v.finished ? [] : v.players.filter((p) => p.team === v.team && p.id !== v.me && p.alive && !isNoGoldPlayer(v, p.id));
          expect(gifts.map((g) => g.to), `${save.name} teammates (player ${v.me})`).toEqual(tsMates.map((p) => p.id));
          gifts.forEach((g) => expect(g.forecast).toEqual(giftForecast(v, g.to, 50, orders)));
          mates += gifts.length;
        }
      }
    }
    expect(cards, 'Age cards compared').toBeGreaterThan(0);
    expect(mates, 'teammates compared').toBeGreaterThan(0);
  }, 300_000);

  it('Steel-only and combined Oil+Steel unsupplied unit facts and Industry supply entries match Rust client_call', () => {
    const baseView = views(list[0]!.text)[0]!;
    const baseUnit = baseView.units.find((u) => u.owner === baseView.me && u.military)!;
    const steelTank: UnitView = {
      ...baseUnit,
      kind: 'EarlyTank',
      strength: 52,
      ranged: 0,
      range: 0,
      level: 0,
      unsupplied: null,
      unsupplied_steel: true,
      unsupplied_loss: 13,
    };
    const combinedTank: UnitView = { ...steelTank, id: steelTank.id + 1000, unsupplied: 'Oil' };
    const trench: UnitView = {
      ...baseUnit,
      id: steelTank.id + 2000,
      kind: 'TrenchInfantry',
      strength: 45,
      ranged: 0,
      range: 0,
      unsupplied: null,
      unsupplied_steel: false,
      unsupplied_loss: undefined,
    };
    const indView: PlayerView = {
      ...baseView,
      rule_experiments: { ...baseView.rule_experiments, industry: true },
      industry: { steel_supply: 0, steel_used: 1, machines_supply: 0, machines_used: 1, factory_cities: [], active_corridors: [] },
      research: { ...baseView.research, era: 5, era_name: 'Machine Age' },
      units: [steelTank, combinedTank, trench],
      supply: [
        { resource: 'Iron', revealed: true, revealed_by: 'IronWorking', supplied: { total: 4, parts: [['Iron deposit', 4]] }, used: { total: 1, parts: [['Trench Infantry', 1]] }, idle: [], held: [], spare: 3 },
        { resource: 'Oil', revealed: true, revealed_by: 'Combustion', supplied: { total: 2, parts: [['Oil field', 2]] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 2 },
      ],
    };

    const rustAll = call<Record<string, RustFacts>>(indView, { m: 'unit_facts' });
    for (const u of [steelTank, combinedTank]) {
      const rust = rustAll[u.id]!;
      const ts = webFacts(indView, u);
      expect(rust.facts.tiles.map(({ parts: _p, ...t }) => t)).toEqual(ts.tiles);
      const str = ts.tiles.find((t) => t.key === 'strength')!;
      expect(str.value).toBe('39');
      expect(str.bad).toBe(true);
      expect(str.tip).toBe(
        u.unsupplied
          ? 'Strength 39 in attack and defence. Short of Oil and Steel: 52 once supplied.'
          : 'Strength 39 in attack and defence. Short of Steel: 52 once supplied.',
      );
    }

    const rustSupply = call<{ chip: { resource: string; short: boolean }; users: { label: string; targets: unknown[] }[]; spareText: string }[]>(indView, { m: 'supply' });
    const ironTip = rustSupply.find((t) => t.chip.resource === 'Iron')!;
    const oilTip = rustSupply.find((t) => t.chip.resource === 'Oil')!;
    expect(ironTip.users[0]?.targets).toHaveLength(1);
    expect(ironTip.spareText).toContain('Trench Infantry');
    expect(oilTip.spareText).toContain('Early Tanks or Biplanes');
    expect(oilTip.spareText).not.toContain('Stock Exchanges');
    const faction = indView.players.find((p) => p.id === indView.me)?.faction;
    expect(ironTip.spareText).toBe(spareText(indView.supply![0]!, indView.research.era, faction, null, true));
    expect(oilTip.spareText).toBe(spareText(indView.supply![1]!, indView.research.era, faction, null, true));

    // Oil chip short warning parity: Steel/Factory-limited Machines must NOT mark Oil short,
    // while genuinely Oil-limited Machines MUST mark Oil short in both Rust and web.
    const ownCity = baseView.cities.find((c) => c.owner === baseView.me && c.detail)!;
    const baseOpt = ownCity.detail!.options[0]!;
    const checkOilShort = (blocker: string, expectedShort: boolean) => {
      const oilView: PlayerView = {
        ...indView,
        supply: [
          indView.supply![0]!,
          { resource: 'Oil', revealed: true, revealed_by: 'Combustion', supplied: { total: 2, parts: [['Oil field', 2]] }, used: { total: 2, parts: [['Early Tank', 2]] }, idle: [], held: [], spare: 0 },
          { resource: 'Silicon', revealed: true, revealed_by: 'AutonomousSystems', supplied: { total: 3, parts: [['Silicon', 3]] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 3 },
        ],
        cities: baseView.cities.map((c) => c.id !== ownCity.id ? c : {
          ...c,
          detail: {
            ...c.detail!,
            options: [{ ...baseOpt, item: { kind: 'Unit', unit: 'EarlyTank' }, supply_need: 'Oil', resource_blocker: blocker }],
          },
        }),
      };
      const rustOil = call<{ chip: { resource: string; short: boolean } }[]>(oilView, { m: 'supply' }).find((t) => t.chip.resource === 'Oil')!;
      const webOil = supplyChip(oilView, oilView.supply![1]!);
      expect(rustOil.chip.short).toBe(expectedShort);
      expect(webOil.short).toBe(expectedShort);
    };
    checkOilShort('No Machines to spare: build another working Factory.', false);
    checkOilShort('No Machines to spare: all 2 of your Oil are in use.', true);
  });

  it('agrees on Provinces & Outposts pending_decisions and empire_lists before and after Occupy', () => {
    const first = views(list[0]!.text)[0]!;
    const baseCity = first.cities.find((c) => c.owner === first.me && c.detail)!;
    const seat = { ...baseCity, id: 101, name: 'Delhi', is_capital: true, detail: { ...baseCity.detail!, producing: { kind: 'Unit' as const, unit: 'Spearman' as const }, production_queue: [], turns_to_complete: 3, production_cost: 60, province_seat: true, province_of: null, disposition: 'Annexed' as const } };
    const member = { ...baseCity, id: 102, name: 'Agra', is_capital: false, detail: { ...baseCity.detail!, producing: null, production_queue: [], province_seat: false, province_of: seat.id, province_manual_override: false, province_scheduled_programmes: ['Develop' as const], disposition: 'Annexed' as const } };
    const occupied = { ...baseCity, id: 103, name: 'Nicaea', is_capital: false, detail: { ...baseCity.detail!, producing: null, production_queue: [], province_seat: false, province_of: null, disposition: 'Occupied' as const } };
    const pending = { ...baseCity, id: 104, name: 'Smyrna', is_capital: false, detail: { ...baseCity.detail!, producing: null, production_queue: [], province_seat: false, province_of: null, disposition: 'Pending' as const } };
    const view: PlayerView = {
      ...first,
      rule_experiments: { ...(first.rule_experiments ?? {}), provinces: true },
      cities: [seat, member, occupied, pending],
      provinces: [{
        seat: seat.id,
        name: seat.name,
        programme: 'Develop',
        members: [member.id],
        pattern: ['Granary'],
        remaining_pattern_production: 60,
        estimated_turns: 4,
        manual_overrides: [],
      }],
    };
    const occupyOrders: Order[] = [{ type: 'SetCityDisposition', city: pending.id, disposition: 'Occupy' }];
    // Also test Egypt actively working on the Royal Tomb: conquest disposition still waits while idle production stops.
    const tombView: PlayerView = {
      ...view,
      players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Egypt' as const } : p)),
      actions: {
        ...(view.actions ?? {}),
        tomb: { working: true, turns: 2, target: 6, site: seat.id, tomb: null, blocker: null },
      },
    };
    // Also test a saved Economy automation focus on a province-managed member, both with and without
    // a legal provincial pick: effective automation is suppressed so an unscheduled member still waits!
    const savedAutoScheduled: PlayerView = {
      ...view,
      cities: view.cities.map((c) => (c.id === member.id ? { ...c, detail: { ...c.detail!, build_automation: 'Economy' as const, province_scheduled_programmes: ['Develop' as const] } } : c)),
    };
    const savedAutoExhausted: PlayerView = {
      ...view,
      cities: view.cities.map((c) => (c.id === member.id ? { ...c, detail: { ...c.detail!, build_automation: 'Economy' as const, province_scheduled_programmes: ['Industrialize' as const] } } : c)),
    };
    for (const v of [view, tombView, savedAutoScheduled, savedAutoExhausted]) {
      for (const orders of [[], occupyOrders]) {
        const rustDecs = call<{ kind: string; id?: number; label: string }[]>(v, { m: 'pending_decisions', orders });
        const tsDecs = pendingDecisions(v, orders).filter((d) => d.kind === 'city');
        expect(rustDecs.filter((d) => d.kind === 'city').map((d) => ({ id: d.id, label: d.label })))
          .toEqual(tsDecs.map((d) => ({ id: 'id' in d ? d.id : undefined, label: d.label })));

        const rustLists = call<{ cities: { id: number; doing: string; bad: boolean; waits: boolean; production: number }[] }>(v, { m: 'empire_lists', orders });
        const tsCities = cityList(v, orders, 'build');
        expect(rustLists.cities.map((c) => ({ id: c.id, doing: c.doing, bad: c.bad, waits: c.waits })))
          .toEqual(tsCities.map((c) => ({
            id: c.row.id,
            doing: c.doing.text,
            bad: c.doing.bad,
            waits: tsDecs.some((d) => 'id' in d && d.id === c.row.id),
          })));
        // Egypt's page counts no Production while a city grows or makes nothing (`cityStats`).
        if (v.players.find((p) => p.id === v.me)?.faction !== 'Egypt') {
          expect(rustLists.cities.map((c) => c.production)).toEqual(tsCities.map((c) => c.row.production));
        }
      }
    }
  });
});
