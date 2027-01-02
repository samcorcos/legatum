// Every revealed strategic resource, and each good the empire makes or holds, has its own top-bar chip: what is free
// now, with "+N" for what comes in at the end of the turn. Its tip says what you have, what builds in progress have set
// aside, and where the income comes from, or how to start earning it. The numbers, the source lines and the hint come
// from the core's `StockpileView`; the orders queued this turn are already taken off.
import { Fragment, type ReactNode } from 'react';
import { itemName } from '../data';
import { canTrade, freeNow, offered, rulePurchases, ruleSale, sellable, sellingNow } from '../market';
import { showGood } from '../map/empireOpen';
import { RECIPES, isIndustryMode } from '../industry';
import { isReadOnlyObserver, useGame } from '../store';
import { iconUrl, resourceArtUrl } from '../icons';
import { STRATEGIC_RESOURCES, aWorks, digRate, eraResource, groundShare, maliDepositGold, runningLow, waitingWorks } from '../resources';
import { SMALL_COST, freeStock, needAmount, peaceReserve, shortAmount, shortKind } from '../stockpile';
import { orderTitle } from '../orders';
import type { CityView, DepositView, Order, OrderError, PlayerView, ProductionItem, Resource, StockpileView, SupplyKind } from '../types';
import { RESOURCE_HISTORY } from '../resourceHistory';
import { AskNudge } from './ask/AskLink';
import { Icon, MaskIcon, signed } from './bits';
import { Tip } from './index';
import { pendingSpend, type PendingSpend } from './productionPurchases';
import { waitingBuild } from './forecastWarnings';
import { coarsePointer, useCoarsePointer } from './useCoarsePointer';
import { HistoryLink } from './WonderHistory';

/** The shared painted resource art at both chip sizes; 32 px sources avoid needless downscaling on small chips. */
export function SupplyIcon({ resource, size }: { resource: string; size: number }) {
  const name = `resource-${resource.toLowerCase()}`;
  const art = resourceArtUrl(resource, size < 20 ? 32 : 64);
  if (art) return <img className="supply-resource-icon supply-art" src={art} width={size} height={size} alt={resource} draggable={false} />;
  const url = iconUrl(name);
  return url
    ? <MaskIcon url={url} size={size} className="supply-resource-icon" color="var(--supply-ink, #b4533f)" label={resource} />
    : <Icon name={name} size={size} fallback={<span className="supply-glyph" aria-hidden>{resource[0]}</span>} />;
}

const isRaw = (kind: SupplyKind): kind is Resource => (STRATEGIC_RESOURCES as readonly SupplyKind[]).includes(kind);

/** The stockpiles that get a chip, once you have a city: every revealed raw resource, and each good you hold, make, have the works for, or that a building waits for. `short`: what something you chose lacks (`blockingKinds`), which has one even with none of it. */
export function chipStockpiles(view: PlayerView, stock: readonly StockpileView[] = view.stockpiles ?? [], short?: ReadonlySet<SupplyKind>): StockpileView[] {
  if (!view.cities.some((c) => c.owner === view.me)) return [];
  const iv = view.industry;
  const works: Partial<Record<SupplyKind, readonly number[] | undefined>> = {
    Steel: iv?.forge_cities, Munitions: iv?.munitions_cities, Machines: iv?.factory_cities, Microchips: iv?.chip_fab_cities,
  };
  const waited = new Set(stock.map((s) => s.works?.waits_for));
  return stock.filter((s) => s.revealed && (isRaw(s.kind) || s.held > 0 || s.income.parts.length > 0 || waited.has(s.kind) || short?.has(s.kind) || !!works[s.kind]?.length));
}

/** The materials that stop something the player chose: an order the engine refused, or the next build of a city with nothing under way. */
export const blockingKinds = (view: PlayerView, errors: readonly OrderError[], spend: PendingSpend): Set<SupplyKind> =>
  new Set([...errors.map((e) => e.message), ...waitingBuilds(view, spend).map((o) => o.resource_blocker)].map(shortKind).filter((k) => k !== null));

/** What the player chose that lacks this material, the one that lacks most first: how much it needs and how much is missing. */
export function shortFor(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): { what: string; needs: number; short: number }[] {
  const me = view.players.find((p) => p.id === view.me)?.faction, spend = pendingSpend(view, orders, errors);
  const chosen = [
    ...errors.flatMap((e) => (orders[e.index] ? [[orderTitle(orders[e.index]!, view), e.message] as const] : [])),
    ...view.cities.flatMap((c) => { const o = lackingBuild(view, c, spend); return o ? [[`${c.name}: build ${itemName(o.item, me)}`, o.resource_blocker!] as const] : []; }),
  ];
  return chosen.filter(([, why]) => shortKind(why) === kind).map(([what, why]) => ({ what, needs: needAmount(why), short: shortAmount(why) })).sort((a, b) => b.short - a.short);
}

/** The next build of a city with nothing under way, where a material it needs will be short when the turn ends, after this turn's orders. */
function lackingBuild(view: PlayerView, c: CityView, spend: PendingSpend): LackingBuild | null {
  const next = waitingBuild(view, c, spend);
  return next?.block?.kind === 'resource' ? { item: next.item, resource_blocker: next.block.why } : null;
}
type LackingBuild = { item: ProductionItem; resource_blocker: string };
export const waitingBuilds = (view: PlayerView, spend: PendingSpend): LackingBuild[] => view.cities.flatMap((c) => lackingBuild(view, c, spend) ?? []);

/** One click from a material's chip to the form that buys it, or sells it while there is some to sell. */
function MarketLinks({ kind, sell }: { kind: SupplyKind; sell: boolean }) {
  const link = (side: 'buy' | 'sell') => <button type="button" className="btn" data-testid={`stockpile-${side}-${kind}`}
    onClick={() => showGood(kind, side)}>{side === 'buy' ? 'Buy' : 'Sell'} {kind}</button>;
  return <div className="market-links">{link('buy')}{sell && link('sell')}</div>;
}

/** What you hold, and how much of it is free to spend when builds, a Peace payment, this turn's sale or an offer keep some (Rust `supply::stockpile_tips`, before any sale). The last figure is always the chip's own. */
export function heldLines(s: StockpileView, selling = 0, promised = 0): [string, number][] {
  const have: [string, number] = ['You have', s.held], owed = peaceReserve(s);
  const kept: [string, number][] = [...(s.set_aside ? [['Set aside for builds', -s.set_aside] as [string, number]] : []), ...(owed ? [['Kept for Peace terms', -owed] as [string, number]] : []),
    ...(selling ? [['Selling this turn', -selling] as [string, number]] : []), ...(promised ? [['Promised in offers', -promised] as [string, number]] : [])];
  return kept.length ? [have, ...kept, ['Free to spend', Math.max(0, freeStock(s) - selling - promised)]] : [have];
}

const turnsText = (n: number) => `${n} ${n === 1 ? 'turn' : 'turns'}`;
/** How long a deposit lasts, or why nothing is dug there. */
export function depositNote(d: DepositView, kind: Resource): string {
  if (d.unguarded_outpost) return 'occupied city';
  if (d.blocked) return 'enemy on it';
  if (d.pillaged) return 'pillaged';
  return d.turns_left ? turnsText(d.turns_left) : `needs ${aWorks(kind)}`;
}

/** Each deposit inside your borders, the soonest to end first: what it pays, what is left of what it held, and for how long. */
function DepositRows({ deposits, kind, view }: { deposits: readonly DepositView[]; kind: Resource; view: PlayerView }) {
  const placeOf = (d: DepositView) => { const city = view.cities.find((c) => c.id === d.city); return city ? `Near ${city.name}` : 'In your land'; };
  const rows = [...deposits].sort((a, b) => (a.turns_left ?? Infinity) - (b.turns_left ?? Infinity) || a.ground.left - b.ground.left);
  const places = rows.map(placeOf);
  const isMali = view.players.find((p) => p.id === view.me)?.faction === 'Mali';
  const industry = isIndustryMode(view);
  return <div className="deposit-rows" data-testid={`deposits-${kind}`}>
    {rows.map((d, i) => {
      const place = places[i]!, same = places.filter((p) => p === place).length > 1 ? places.slice(0, i + 1).filter((p) => p === place).length : 0;
      const pays = isMali
        ? (d.turns_left ? `+${maliDepositGold(kind, view.research.known, industry, d.ground.left)} Gold` : null)
        : (d.supply ? signed(d.supply) : null);
      return <div className={`deposit-row${runningLow(d.ground, digRate(view, kind, view.me)) ? ' low' : ''}`} key={`${d.hex.q},${d.hex.r}`}>
        <button type="button" className="link" aria-label={`${place}${same ? `, deposit ${same}` : ''}, show on map`} onClick={() => useGame.getState().jumpTo(d.hex, true, true)}>{place}</button>
        <span className="deposit-pays">{pays}</span>
        <span className="deposit-bar" aria-hidden><i style={{ width: `${Math.max(4, 100 * groundShare(d.ground))}%` }} /></span>
        <b>{d.ground.left}</b><em>{depositNote(d, kind)}</em>
      </div>;
    })}
    <div className="bd-row"><span>Left in your ground</span><span>{deposits.reduce((sum, d) => sum + d.ground.left, 0)}</span></div>
  </div>;
}

/** What the builds that wait are about to use, in the words of every place that says it. */
export const BUILDS_TAKE = 'Waiting builds will take';

/** What a chip opens: the same lines on every screen. `ruleSells` is said apart from the sum: builds can still use that stock first. So is `ruleBuys`, which arrives next turn, and `buildsTake`: you can still spend that first. */
export function StockpileTip({ s, view, stock = view.stockpiles ?? [], selling = 0, promised = 0, ruleSells = 0, ruleBuys = 0, buildsTake = 0, children }: { s: StockpileView; view: PlayerView; stock?: readonly StockpileView[]; selling?: number; promised?: number; ruleSells?: number; ruleBuys?: number; buildsTake?: number; children?: ReactNode }) {
  const { total } = s.income;
  // The core lists the deposits' lines first, one for each: their rows below say more.
  const waiting = waitingWorks(s, view.players.find((p) => p.id === view.me)?.faction, stock);
  const kept = s.saved && stock.some((made) => made.works && RECIPES[made.kind as keyof typeof RECIPES]?.uses.some((c) => c.kind === s.kind)) ? s.saved : 0;
  const deposits = s.deposits ?? [], parts = s.income.parts.slice(deposits.length);
  return <div className="bd supply-tip" data-testid={`stockpile-tip-${s.kind}`}>
    <div className="bd-title">{s.kind}</div>
    {heldLines(s, selling, promised).map(([label, n], i) => <Fragment key={label}>
      <div className="bd-row"><span>{label}</span><span>{n < 0 ? signed(n) : n}</span></div>
      {i === 1 && !!s.set_aside && (s.set_aside_by ?? []).map(({ city, item }) => { const c = view.cities.find((x) => x.id === city);
        return c && <div className="bd-row stock-aside" key={city}><span>{c.name}: {itemName(item, view.players.find((p) => p.id === c.owner)?.faction ?? 'India')}</span></div>; })}
    </Fragment>)}
    {promised > 0 && <div className="bd-note">A build can still use what you promised. An offer lapses if you don’t have enough when it is accepted.</div>}
    {ruleSells > 0 && <div className="bd-row" data-testid="stockpile-rule-sale"><span>Your market rule will sell</span><span>{ruleSells}</span></div>}
    {buildsTake > 0 && <div className="bd-row" data-testid="stockpile-builds-take"><span>{BUILDS_TAKE}</span><span>{buildsTake}</span></div>}
    {ruleBuys > 0 && <div className="bd-row" data-testid="stockpile-rule-purchase"><span>Your market rule will buy</span><span>{ruleBuys}</span></div>}
    {s.income.parts.length > 0 && <>
      <div className="bd-row bd-total"><span>{signed(total)} a turn</span></div>
      {parts.map(([label, n], i) => <div className="bd-row" key={`${label}-${i}`}><span>{label}</span><span>{signed(n)}</span></div>)}
    </>}
    {deposits.length > 0 && isRaw(s.kind) && <DepositRows deposits={deposits} kind={s.kind} view={view} />}
    {kept > 0 && <div className="bd-row" data-testid="works-leave"><span>Kept for a queued build</span><span>{kept}</span></div>}
    {waiting && <div className="bd-note" data-testid="works-waiting">{waiting}.</div>}
    {total <= 0 && !waiting && <div className="bd-note">{s.hint}</div>}
    {children}
  </div>;
}

/** Whether nobody here can give orders: someone only watches, or the game is over. Nothing is offered for sale then, and no shortage needs an answer. */
export const useIdle = (view: PlayerView) => useGame(isReadOnlyObserver) || !!view.finished;

/** Every chip as the top bar shows it, after the orders queued this turn. `idle`: see `useIdle`. */
export function stockpileChips(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = [], idle = false) {
  const spend = pendingSpend(view, orders, errors), stock = spend.forecast();
  const blocked = idle ? new Set<SupplyKind>() : blockingKinds(view, errors, spend);
  const bought = rulePurchases(view, orders, errors);
  return chipStockpiles(view, stock, blocked).map((s) => {
    const selling = sellingNow(orders, errors, s.kind);
    const free = freeNow(view, orders, errors, s.kind, stock), promised = offered(view, orders, errors, s.kind);
    const market = canTrade(view, s.kind) && view.market?.find((m) => m.kind === s.kind);
    const income = s.income.total;
    return {
      kind: s.kind, free, income, blocked: blocked.has(s.kind), tip: <StockpileTip s={s} view={view} stock={stock} selling={selling} promised={promised} ruleSells={market ? ruleSale(view, orders, errors, market)?.sold : 0} ruleBuys={bought.get(s.kind)?.bought} buildsTake={idle ? 0 : spend.buildsTake(s.kind)}>{market && !idle && <MarketLinks kind={s.kind} sell={sellable(view, orders, errors, market) > 0} />}</StockpileTip>,
      label: `${s.kind}: ${free} free, ${signed(income)} a turn`,
      summary: `${s.kind}: ${free} free, ${signed(income)} a turn. ${coarsePointer() ? 'Tap' : 'Click'} to see where it comes from.`,
    };
  });
}

/** What a chip opens on a click, and a row of materials in the Empire view too. */
export const chipDetails = (c: ReturnType<typeof stockpileChips>[number]) => <Fragment>{c.tip}<HistoryLink article={RESOURCE_HISTORY[c.kind]} /><AskNudge id="iron" when={c.kind === 'Iron' && c.free < SMALL_COST} /></Fragment>;

export function SupplyChips({ view, orders, errors }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const chips = stockpileChips(view, orders, errors, useIdle(view));
  const touch = useCoarsePointer(true);
  if (!chips.length) return null;
  const era = eraResource(view.research.era);
  const many = chips.length > 5;
  const figures = (c: (typeof chips)[number], testid?: string) => <>
    <SupplyIcon resource={c.kind} size={24} />
    <span className="supply-name">{c.kind}</span>
    {c.blocked && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label={`Not enough ${c.kind}`} />}
    <span className="supply-figures" role="img" aria-label={c.label}>
      <b data-testid={testid}>{c.free}</b>
      {c.income !== 0 && <span className={`supply-income ${c.income > 0 ? 'pos' : 'neg'}`}>{signed(c.income)}</span>}
    </span>
  </>;
  return <div className={`supplies${many ? ' many' : ''}`}>
    {/* A finger needs 44 px a chip: where they would be narrower (the top bar's last step), one button opens them as a list. */}
    {many && touch && <Tip rich className={`stat materials-button${chips.some((c) => c.blocked) ? ' supply-short' : ''}`} summary="Tap to see what you have of each material."
      content={<div className="materials-list"><div className="bd-title">Materials</div>
        {chips.map((c) => <details key={c.kind} data-material={c.kind}><summary>{figures(c)}</summary>{chipDetails(c)}</details>)}</div>}>
      Materials{chips.some((c) => c.blocked) && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label="Material shortage" />}
    </Tip>}
    {chips.map((c) => <Tip key={c.kind} rich content={chipDetails(c)} summary={c.summary}
      className={`stat supply-stat supply-${c.kind.toLowerCase()}${c.kind === era ? ' supply-era' : ''}${c.blocked ? ' supply-short' : ''}`}>
      {figures(c, `supply-${c.kind}`)}
    </Tip>)}
  </div>;
}
