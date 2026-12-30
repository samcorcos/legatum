// Shared by the victory-holdings specs: give the empires something to hold, in the store only.
import { expect, type Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { PlayerView, VpSource } from '../src/types';
import { withRace } from '../src/test/raceFixture';
import { openRivals } from './rivalsDrawer';

type GameWindow = Window & { legatum: typeof useGame };

/**
 * Give the empires something to hold (render only): you scored a Classical mission (kept for good) and an Industrial
 * one (held while you keep its city); the first rival scored a Classical mission.
 */
export async function stageHoldings(page: Page) {
  const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
  const v = withRace(base, { era: 2 });
  // These ledger cases inspect every empire's named holdings. Meeting each team is part of
  // the staged view; an unmet rival deliberately shows only a question mark in the live UI.
  v.diplomacy.met = [...new Set(v.players.map((p) => p.team))].filter((t) => t !== v.team);
  const rival = v.players.find((p) => p.team !== v.team && p.alive)!;
  const scored: Record<number, [number, number][]> = { [v.me]: [[1, 1], [4, 1]], [rival.id]: [[1, 1]] };
  v.players = v.players.map((p) => {
    const missions = (scored[p.id] ?? []).map(([chapter, route]): [VpSource, number] => [{ kind: 'Mission', chapter, route }, 1]);
    return { ...p, vp: p.vp + missions.length, vp_sources: [...p.vp_sources, ...missions] };
  });
  v.standings = v.standings.map((row) => ({ ...row, vp: row.vp + row.members.reduce((n, id) => n + (scored[id]?.length ?? 0), 0) }));
  await page.evaluate((view) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? view : x)), seat: s.seat });
  }, v);
  // Your row in the rivals table shows the staged points.
  await openRivals(page);
  await expect(page.locator('.rivals .rv-row.mine .rv-vp b')).toHaveText(String(v.standings.find((row) => row.members.includes(v.me))!.vp));
}

/** Offer your people's great deed in the live view, as a mission that asks for it does. Render only. */
export async function stageGreatDeed(page: Page, goal: PlayerView['faction_goal'], tomb = false) {
  const [chapter, route] = tomb ? [6, 2] : [7, 1]; // the Royal Tomb's mission, or the Reserve's
  await page.evaluate(({ goal, tomb, chapter, route }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    store.setState({ views: s.views!.map((x, i) => (i !== s.seat ? x : {
      ...x, faction_goal: goal, world_age: Math.max(x.world_age, chapter + 1),
      missions: [...(x.missions ?? []).filter((m) => m.player !== x.me || m.chapter !== chapter || m.route !== route), { player: x.me, chapter, route, status: 'active' as const, city: x.cities.find((c) => c.owner === x.me)!.id }],
      ...(tomb ? { actions: { ...x.actions, tomb: { working: false, turns: 0, target: 15, site: x.cities.find((c) => c.owner === x.me)!.id, tomb: null, blocker: null } } } : {}),
    } as typeof x)) });
  }, { goal, tomb, chapter, route });
}

/** Stage the hold-to-win countdown (render only): the first rival has held its target 7 of 10 turns; with `mine`, so have you, 9 of 10. */
export async function stageHold(page: Page, { mine = false }: { mine?: boolean } = {}) {
  await page.evaluate((mine) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v = structuredClone(s.views![s.seat]);
    const rival = v.standings.find((x) => x.team !== v.team)!;
    // Holding means standing at the target: the standings and each member's VP say so.
    const reach = (st: typeof rival, held: number) => {
      st.victory_hold = { turns_held: held, turns_needed: 10 };
      st.vp = st.target;
      st.fought = true;
      v.players = v.players.map((p) => (st.members.includes(p.id) ? { ...p, vp: Math.ceil(st.target / st.members.length) } : p));
    };
    reach(rival, 7);
    if (mine) reach(v.standings.find((x) => x.team === v.team)!, 9);
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)), seat: s.seat });
  }, mine);
  await expect(page.locator('.vhc-hold').first()).toBeVisible();
}

/**
 * Stage decadence on your first city (render only), the way the core reports it: the city's tiles and
 * citizens give some yields, and each cut of Production, Gold and Science is its own source line
 * ("Decadence −11% of Production: sloth"). Food has no line: decadence adds a positive "growth" part to the
 * growth threshold breakdown instead. `percent` comes from the staged view.
 */
export async function stageCityDecadence(page: Page, percent: number) {
  await page.evaluate((pct) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v = structuredClone(s.views![s.seat]);
    v.rule_experiments = { ...v.rule_experiments, decadence_slope: 45 };
    const me = v.players.find((p) => p.id === v.me)!;
    me.decadence_percent = pct;
    me.lead_percent = Math.round(pct * 100 / 45);
    const city = v.cities.find((c) => c.owner === v.me && c.detail)!;
    city.population = Math.max(city.population, 3);
    const base = { food: 14, production: 13, gold: 11, science: 9 };
    const share = (n: number) => Math.floor((Math.max(n, 0) * pct + 50) / 100);
    const cut = { production: share(base.production), gold: share(base.gold), science: share(base.science) };
    const line = (label: string, key: 'production' | 'gold' | 'science') => ({ label: `Decadence −${pct}% ${label}`, yields: { food: 0, production: 0, gold: 0, science: 0, [key]: -cut[key] } });
    const y = city.detail!.yields;
    y.sources = [
      { label: 'Tiles worked', yields: { food: 9, production: 8, gold: 5, science: 3 } },
      { label: 'Citizens', yields: { food: 5, production: 5, gold: 6, science: 6 } },
      line('of Production: sloth', 'production'),
      line('of Gold: luxury', 'gold'), line('of Science: complacency', 'science'),
    ];
    y.total = { food: base.food, production: base.production - cut.production, gold: base.gold - cut.gold, science: base.science - cut.science };
    const d = city.detail!, threshold = d.growth_threshold;
    d.growth_breakdown = { total: Math.round((threshold * 100) / (100 - pct)), parts: [['Growth threshold', threshold], [`Decadence −${pct}% growth: smaller families`, Math.round((threshold * 100) / (100 - pct)) - threshold]] };
    d.growth_threshold = d.growth_breakdown.total;
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, percent);
}
