// @vitest-environment happy-dom
// An online guest's browser is not sent the facts of empires it has not met (issue 4185). Its screens must look as if it had been.
import { act, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { advisorOrders } from './automation';
import { alarmFacts, alarmHeadline, alarmsForTurn } from './celebrate/alarms';
import { CelebrationProvider } from './celebrate/MomentLane';
import { lossesCard } from './celebrate/losses';
import { momentsForTurn } from './celebrate/moments';
import { hideUnmetLandmarks, unmetPlayer, withDeclaredWars } from './empires';
import { turnLines } from './format';
import { cityRow } from './map/cityOrigin';
import { WarPlate } from './negotiation/WarTables';
import { liveCharts } from './postgame';
import { rivalEraNotices, rivalPointNotices } from './rivalNotices';
import { coalitionTarget } from './rivalWin';
import { useGame } from './store';
import { atWar, queuedWarTeams, withQueuedWars } from './diplomacy';
import { cityMissionLines, missionSeal, targetSeal } from './missions/model';
import { MissionsPage } from './missions/MissionsPage';
import { useMissionsUi } from './missions/state';
import { deliberateClicks } from './test/deliberateClicks';
import { formingCoalition, guestSave, openRoom, type Told } from './test/onlineGuest';
import type { Order, PlayerView } from './types';
import { strategyTip } from './ui/advisorTips';
import { CityPanel } from './ui/CityPanel';
import { DiplomacyPanel } from './ui/DiplomacyPanel';
import { ScoreLedger } from './ui/ScoreLedger';
import { TileCard } from './ui/TileCard';
import { VpTrack } from './ui/VpTrack';
import { buildVpModel } from './vpModel';
import { tileIndex } from './hex';
import { loadWasmModule } from './wasmClient';

// Every tooltip's words are part of the screen.
vi.mock('./ui/Tip', async (original) => ({
  ...(await original<typeof import('./ui/Tip')>()),
  Tip: ({ content, children }: { content: ReactNode; children?: ReactNode }) => <span>{children}<i className="tip">{content}</i></span>,
}));

beforeAll(async () => { vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true); await loadWasmModule(); });
afterAll(() => vi.unstubAllGlobals());
beforeEach(() => { deliberateClicks(); useGame.setState(useGame.getInitialState(), true); });
// Timers the screens left behind would keep every position's pages in memory.
afterEach(async () => { document.body.replaceChildren(); await (window as unknown as { happyDOM: { abort(): Promise<void> } }).happyDOM.abort(); });

/** What `node` draws, menus and cards outside it too. `press` is a button to click first. */
function draw(node: ReactNode, press?: string): string {
  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  act(() => root.render(<CelebrationProvider>{node}</CelebrationProvider>));
  if (press) act(() => container.querySelector<HTMLElement>(press)?.click());
  const html = document.body.innerHTML;
  act(() => root.unmount());
  container.remove();
  return html;
}

/** Every screen that shows something of a rival, by name. */
function screens(view: PlayerView, orders: Order[] = []): Record<string, unknown> {
  useGame.setState({ screen: 'game', views: [view], humans: [view.me], seat: 0, orders: [orders], errors: [[]], ready: [false], diplomacyOpen: false });
  const out: Record<string, unknown> = {
    race: draw(<VpTrack />, '[data-testid="leader-ribbon-toggle"]'),
    score: draw(<ScoreLedger model={buildVpModel(view)} turn={view.turn} close={() => {}} closeRef={{ current: null }} />),
    charts: liveCharts(view)?.empires.map((e) => ({ ...e, faction: e.unmet ? null : e.faction })),
    plan: advisorOrders(view) ?? expect.fail('the advisor made no plan'),
    tip: strategyTip(view, {}),
  };
  // The map's own view: a queued War shows its empire's landmarks.
  const drawn = hideUnmetLandmarks(view, withDeclaredWars(view, orders));
  out.marks = { tiles: drawn.tiles.flatMap((t, i) => (t.landmark ? [[i, t.landmark]] : [])), cities: drawn.cities.map((c) => [c.id, missionSeal(drawn, c.id), targetSeal(drawn, c.id), cityMissionLines(drawn, c.id, orders)]) };
  // Whose units a battle preview treats as hostile.
  const projected = withQueuedWars(view, queuedWarTeams(view, orders));
  out.hostile = [...view.units, ...view.cities].map((x) => [x.id, atWar(projected, x.owner)]);
  const others = view.players.filter((p) => p.team !== view.team).map((p) => p.team);
  for (const team of new Set(others)) {
    useGame.setState({ diplomacyOpen: true, diplomacyTeam: team });
    out[`diplomacy ${team}`] = draw(<DiplomacyPanel />);
    useGame.setState({ diplomacyOpen: false });
    // The tree of an empire it has not met is not offered, so the page then shows the guest's own.
    useMissionsUi.setState({ player: view.players.find((p) => p.team === team)!.id });
    out[`missions ${team}`] = draw(<MissionsPage view={view} close={() => {}} closeRef={{ current: null }} ledger={null} />);
    useMissionsUi.setState({ player: null });
    const war = view.diplomacy?.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === team);
    // The plate opens from an empire's city or unit, or for the coalition's target.
    const found = [...view.cities, ...view.units].some((x) => view.players.some((p) => p.id === x.owner && p.team === team)) || coalitionTarget(view)?.team === team;
    if (war && !war.blocked_reason && found) out[`war ${team}`] = draw(<WarPlate view={view} team={team} onConfirm={() => {}} onClose={() => {}} />);
  }
  const rival = (id: number | null | undefined) => id != null && view.players.some((p) => p.id === id && p.team !== view.team);
  for (const city of view.cities.filter((c) => rival(c.owner))) {
    out[`city ${city.name}`] = draw(<CityPanel city={city} view={view} />);
    out[`town ${city.name}`] = cityRow(drawn, drawn.cities.find((c) => c.id === city.id)!, tileIndex(city.pos, view.width, view.height));
    out[`tile ${city.name}`] = draw(<TileCard view={view} hex={city.pos} />);
  }
  for (const unit of view.units.filter((u) => rival(u.owner))) out[`tile of unit ${unit.id}`] = draw(<TileCard view={view} hex={unit.pos} />);
  return out;
}

/** The turn's news: report lines, rival notices, alarms and moments. */
function news(before: PlayerView, { view, events }: Told): Record<string, unknown> {
  const alarms = alarmsForTurn(events, before, view);
  return {
    // Which empires a line is about is not drawn. It only picks out the team's own lines.
    report: turnLines(events, before, view, false).map((l) => ({ ...l, players: l.players.map((id) => (unmetPlayer(view, id) ? 'unmet' : id)) })),
    points: rivalPointNotices(events, view),
    eras: rivalEraNotices(events, view, before.turn),
    alarms: alarms.map((a) => [a, alarmHeadline(view, [a]), alarmFacts(view, a)]),
    moments: momentsForTurn(events, view.me, before, view),
    losses: lossesCard(events, view.me, before, view),
  };
}

/** Fails with every screen that differs, and what each says from the first difference on. */
function same(guest: Record<string, unknown>, host: Record<string, unknown>) {
  expect.soft(Object.keys(guest)).toEqual(Object.keys(host));
  const text = (x: unknown) => (typeof x === 'string' ? x : JSON.stringify(x) ?? '');
  const differ = Object.keys(host).flatMap((key) => {
    const [a, b] = [text(guest[key]), text(host[key])];
    if (a === b) return [];
    let at = 0;
    while (a[at] === b[at]) at++;
    return [`${key}: "${a.slice(Math.max(0, at - 80), at + 120)}" instead of "${b.slice(Math.max(0, at - 80), at + 120)}"`];
  });
  expect.soft(differ).toEqual([]);
}

const POSITIONS: [string, number, boolean, boolean?, boolean?][] = [
  ['p892-alliance-loop-t20', 4, false],
  ['p895-athens-bomber-1916', 4, false],
  ['p892-race-panel-t203', 5, false],
  ['p892-race-panel-t203', 6, true],
  ['p892-race-panel-t203', 5, false, true],
  ['sidebar-mid-t119', 4, true],
  ['sidebar-mid-t119', 4, true, false, true],
];

describe('an online guest', () => {
  it.each(POSITIONS)('sees the same screens as if it were sent everything (%s, empire %i, strangers %s, betrayals %s, chips %s)', (name, guest, strangers, betrayals = false, chips = false) => {
    const save = guestSave(name, guest, strangers, betrayals, chips);
    const [told, all] = [openRoom(save, guest, false), openRoom(save, guest, true)];
    const hidden = told.first.players.filter((p) => p.unmet);
    expect.soft(hidden.length).toBeGreaterThan(0);
    expect.soft(all.first.players.some((p) => p.unmet)).toBe(false);
    if (betrayals) {
      const panel = Object.entries(screens(told.first)).find(([name]) => name.startsWith('diplomacy'))![1] as string;
      expect.soft(panel.match(/Betrayal on turn \d+: an unknown empire/g)).toHaveLength(3);
    }
    same(screens(told.first), screens(all.first));
    // A War queued on an empire it has not met shows its landmarks and names nobody.
    const wars = told.first.diplomacy?.actions.filter(({ order: o, blocked_reason }) => o.type === 'DeclareWar' && !blocked_reason
      && hidden.some((p) => p.team === o.against)).map((a) => a.order) ?? [];
    expect.soft(wars.length > 0 || !chips).toBe(true);
    const byzantium = all.first.players.find((p) => p.faction === 'Byzantium')?.team;
    wars.filter((o, i) => i === 0 || (o.type === 'DeclareWar' && o.against === byzantium)).forEach((war, i) => {
      const shown = screens(told.orders([war]), [war]);
      if (chips && i === 0) for (const line of ['Royal Tomb will stand here in 9 turns', 'A rival mission: ', ' VP while its empire holds this city']) expect.soft(JSON.stringify(shown)).toContain(line);
      same(shown, screens(all.orders([war]), [war]));
      told.orders([]); all.orders([]);
    });
    const [mine, full] = [told.endTurn(), all.endTurn()];
    same(news(told.first, mine), news(all.first, full));
    // Both rooms share one WASM advisor. Give each its own previous turn before
    // asking for the next plan. A fresh object bypasses the browser's cached orders.
    const nextScreens = (first: PlayerView, next: PlayerView) => {
      advisorOrders({ ...first });
      return screens(next);
    };
    same(nextScreens(told.first, mine.view), nextScreens(all.first, full.view));
    told.free(); all.free();
  });

  // The strip adds up the armies of the members it knows; the guest is sent no other (#4682).
  it.each([
    ['a member', 4, [3, 7], /at least [\d,]+\u00a0of\u00a0[\d,]+\. You haven't met every member\./],
    ['the leader', 7, [1, 3], /You haven't met the leader\. Its army strength is unknown\./],
  ] as const)('reads the same coalition strip when it has not met %s', (_, leader, members, line) => {
    // Empire 6 has met 0, 2, 3 and 4, but not 1, 5 and 7.
    const guest = 6;
    const save = formingCoalition(guestSave('p892-race-panel-t203', guest, false), leader, [...members]);
    const [told, all] = [openRoom(save, guest, false), openRoom(save, guest, true)];
    const unmet = (team: number) => unmetPlayer(told.first, told.first.players.find((p) => p.team === team)!.id);
    const armies = (view: PlayerView) => view.diplomacy.pact!.parts!.map((p) => p.army);
    expect.soft(armies(all.first).every((n) => n > 0)).toBe(true);
    expect.soft(armies(told.first)).toEqual(armies(all.first).map((n, i) => (unmet(members[i]!) ? 0 : n)));
    expect.soft(armies(told.first).filter((n) => n === 0)).toHaveLength(1);
    const seen = screens(told.first);
    expect.soft((seen.race as string).replace(/<[^>]+>/g, '').replaceAll('&nbsp;', '\u00a0')).toMatch(line);
    same(seen, screens(all.first));
    told.free(); all.free();
  });
});
