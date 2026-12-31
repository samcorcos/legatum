import type { useGame } from '../src/store';
import type { CityView, Hex, Order, ProductionItem } from '../src/types';

/**
 * Queue one plain turn for the player: settle, explore, research, begin missions, build. Runs in the page and uses only what the
 * player's own screen has (the fogged view, the settling advice, the order check), so it can win a short Easy game
 * without knowing anything hidden.
 */
export function planTurn(): Order[] {
  const s = (window as unknown as { legatum: typeof useGame }).legatum.getState();
  const v = s.views![s.seat]!, me = v.me, client = s.client!;
  const orders = [...s.orders[s.seat]!], reserved: Hex[] = [];
  const submit = (o: Order) => client.validate(me, [...orders, o]).length === 0 && !!orders.push(o);
  const dist = (a: Hex, b: Hex) => Math.max(Math.abs(a.q - b.q), Math.abs(a.r - b.r), Math.abs(a.q + a.r - b.q - b.r));
  const cities = v.cities.filter((c) => c.owner === me), units = v.units.filter((u) => u.owner === me);
  const home = cities.find((c) => c.is_capital) ?? cities[0];
  for (const u of units.filter((x) => x.kind === 'Settler')) {
    const near = (p: Hex) => reserved.some((r) => dist(p, r) < 2);
    if (!near(u.pos) && submit({ type: 'FoundCity', unit: u.id })) { reserved.push(u.pos); continue; }
    if (u.goto) { reserved.push(u.goto); continue; }
    const value = (t: { score: number; travel_turns: number | null; pos: Hex }) =>
      t.score - 25 * t.travel_turns! - 30 * Math.max(0, dist(home!.pos, t.pos) - 4);
    const sites = client.settlementSites!(v, u.id, reserved).filter((t) => t.travel_turns !== null && !near(t.pos) && dist(t.pos, u.pos) > 0);
    const site = sites.sort((a, b) => value(b) - value(a)).find((t) => submit({ type: 'MoveUnit', unit: u.id, to: t.pos }));
    if (site) reserved.push(site.pos);
  }
  for (const u of units) if (u.kind === 'Scout' && !u.automation && !u.goto) submit({ type: 'SetAutomation', unit: u.id, automation: 'Explore' });
  if (!v.research.current) {
    const first = ['Irrigation', 'BronzeWorking', 'Writing', 'Currency', 'Masonry', 'Sailing'];
    const rank = (t: { tech: string; cost: { total: number } }) => first.includes(t.tech) ? first.indexOf(t.tech) : 10 + t.cost.total;
    v.research.available.filter((t) => t.researchable).sort((a, b) => rank(a) - rank(b)).find((t) => submit({ type: 'SetResearch', tech: t.tech }));
  }
  // Missions are where the VP come from: every open one goes to its best city, listed first.
  for (const m of v.missions ?? []) {
    const at = m.player === me && m.status === 'available' && m.cities?.find((c) => !c.blocker);
    if (at) submit({ type: 'PursueMission', chapter: m.chapter, route: m.route, city: at.city });
  }
  // No team wins without a fight: late on, the Spearmen attack the nearest rival city we know.
  const foe = v.turn >= 33 && home && v.cities.filter((c) => c.owner !== me && c.owner !== 255).sort((a, b) => dist(home.pos, a.pos) - dist(home.pos, b.pos))[0];
  if (foe) {
    submit({ type: 'DeclareWar', against: v.players.find((p) => p.id === foe.owner)!.team });
    for (const u of units) if (u.kind === 'Spearman' && !u.goto) submit({ type: 'MoveUnit', unit: u.id, to: foe.pos });
  }
  const early = ['Workshop', 'Granary', 'RiceStorehouse', 'Library', 'Market', 'Mill', 'University', 'Forge', 'Walls'];
  const build = (c: CityView) => {
    const d = c.detail;
    if (!d) return;
    const rank = (o: { item: ProductionItem; turns: number }) => {
      const at = o.item.kind === 'Building' && v.turn < 26 ? early.indexOf(o.item.building) : -1;
      return at >= 0 ? at : 12 + o.turns;
    };
    const options = d.options.filter((o) => o.item.kind === 'Building' && !o.resource_blocker).sort((a, b) => rank(a) - rank(b));
    const buy = options.find((o) => o.buy_cost != null && !o.buy_blocker && (o.turns > 1 || v.turn >= 38));
    const bought = !!buy && submit({ type: 'BuyItem', city: c.id, item: buy.item });
    if (d.producing && d.producing.kind !== 'Project') return;
    const science = d.options.filter((o) => o.item.kind === 'Project' && o.item.project === 'Science');
    [...options, ...science].filter((o) => !bought || o !== buy).find((o) => submit({ type: 'SetProduction', city: c.id, item: o.item }));
  };
  cities.forEach(build);
  if (cities.length) s.jumpTo(cities[(v.turn - 1) % cities.length]!.pos);
  s.editOrders(() => orders);
  return orders;
}
