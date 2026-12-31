// Every revealed strategic resource, and each good the empire makes or holds, has its own top-bar chip: what is free
// now, with "+N" for what comes in at the end of the turn. Its tip says what you have, what builds in progress have set
// aside, and where the income comes from, or how to start earning it. The numbers, the source lines and the hint come
// from the core's `StockpileView`; the orders queued this turn are already taken off.
import { Fragment, type ReactNode } from 'react';
import { itemName, sameItem } from '../data';
import { canTrade, ruleSale, sellable, sellingNow } from '../market';
import { useGame } from '../store';
import { iconUrl, resourceArtUrl } from '../icons';
import { STRATEGIC_RESOURCES, eraResource } from '../resources';
import { SMALL_COST, freeStock, peaceReserve, shortKind } from '../stockpile';
import type { Order, OrderError, PlayerView, ProductionOption, Resource, StockpileView, SupplyKind } from '../types';
import { RESOURCE_HISTORY } from '../resourceHistory';
import { AskNudge } from './ask/AskLink';
import { Icon, MaskIcon, signed } from './bits';
import { useGuide } from './guideState';
import { Tip } from './index';
import { pendingSpend } from './productionPurchases';
import { coarsePointer, useCoarsePointer } from './useCoarsePointer';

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

/** The stockpiles that get a chip, once you have a city: every revealed raw resource, and each good you hold, make or have the works for. */
export function chipStockpiles(view: PlayerView, stock: readonly StockpileView[] = view.stockpiles ?? []): StockpileView[] {
  if (!view.cities.some((c) => c.owner === view.me)) return [];
  const iv = view.industry;
  const works: Partial<Record<SupplyKind, readonly number[] | undefined>> = {
    Steel: iv?.forge_cities, Munitions: iv?.munitions_cities, Machines: iv?.factory_cities, Microchips: iv?.chip_fab_cities,
  };
  return stock.filter((s) => s.revealed && (isRaw(s.kind) || s.held > 0 || s.income.parts.length > 0 || !!works[s.kind]?.length));
}

/** The materials that stop something the player chose: an order the engine refused, or the next build of a city with nothing under way. */
export function blockingKinds(view: PlayerView, errors: readonly OrderError[]): Set<SupplyKind> {
  const reasons = [...errors.map((e) => e.message), ...waitingBuilds(view).map((o) => o.resource_blocker!)];
  return new Set(reasons.map(shortKind).filter((k) => k !== null));
}

/** The next build of each city with nothing under way, where a material it needs is short. */
export const waitingBuilds = (view: PlayerView): ProductionOption[] => view.cities.flatMap((c) => {
  const next = c.owner === view.me && !c.detail?.producing ? c.detail?.production_queue?.[0] : undefined;
  const option = next && c.detail!.options.find((o) => sameItem(o.item, next));
  return option?.resource_blocker ? [option] : [];
});

/** One click from a material's chip to the form that buys it, or sells it while there is some to sell. */
function MarketLinks({ kind, sell }: { kind: SupplyKind; sell: boolean }) {
  const link = (side: 'buy' | 'sell') => <button type="button" className="btn" data-testid={`stockpile-${side}-${kind}`}
    onClick={() => useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'market', marketDraft: { kind, side } })}>{side === 'buy' ? 'Buy' : 'Sell'} {kind}</button>;
  return <div className="market-links">{link('buy')}{sell && link('sell')}</div>;
}

/** One click from a material's chip to its article in How to Play. */
function HistoryLink({ kind }: { kind: SupplyKind }) {
  const title = RESOURCE_HISTORY[kind]?.title;
  return title ? <button type="button" className="ask-link" onClick={() => useGuide.getState().show('history', title)}>{title}</button> : null;
}

/** What you hold, and how much of it is free to spend when builds, a Peace payment or this turn's sale keep some (Rust `supply::stockpile_tips`, before any sale). The last figure is always the chip's own. */
export function heldLines(s: StockpileView, selling = 0): [string, number][] {
  const have: [string, number] = ['You have', s.held], owed = peaceReserve(s);
  const kept: [string, number][] = [...(s.set_aside ? [['Set aside for builds', -s.set_aside] as [string, number]] : []), ...(owed ? [['Kept for Peace terms', -owed] as [string, number]] : []),
    ...(selling ? [['Selling this turn', -selling] as [string, number]] : [])];
  return kept.length ? [have, ...kept, ['Free to spend', Math.max(0, freeStock(s) - selling)]] : [have];
}

/** What a chip opens: the same lines on every screen. `ruleSells` is said apart from the sum: builds can still use that stock first. */
export function StockpileTip({ s, view, selling = 0, ruleSells = 0, children }: { s: StockpileView; view: PlayerView; selling?: number; ruleSells?: number; children?: ReactNode }) {
  const { total, parts } = s.income;
  return <div className="bd supply-tip" data-testid={`stockpile-tip-${s.kind}`}>
    <div className="bd-title">{s.kind}</div>
    {heldLines(s, selling).map(([label, n], i) => <Fragment key={label}>
      <div className="bd-row"><span>{label}</span><span>{n < 0 ? signed(n) : n}</span></div>
      {i === 1 && !!s.set_aside && (s.set_aside_by ?? []).map(({ city, item }) => { const c = view.cities.find((x) => x.id === city);
        return c && <div className="bd-row stock-aside" key={city}><span>{c.name}: {itemName(item, view.players.find((p) => p.id === c.owner)?.faction ?? 'India')}</span></div>; })}
    </Fragment>)}
    {ruleSells > 0 && <div className="bd-row" data-testid="stockpile-rule-sale"><span>Your market rule will sell</span><span>{ruleSells}</span></div>}
    {parts.length > 0 && <>
      <div className="bd-row bd-total"><span>{signed(total)} a turn</span></div>
      {parts.map(([label, n], i) => <div className="bd-row" key={`${label}-${i}`}><span>{label}</span><span>{signed(n)}</span></div>)}
    </>}
    {total <= 0 && <div className="bd-note">{s.hint}</div>}
    {children}
  </div>;
}

/** Every chip as the top bar shows it, after the orders queued this turn. */
export function stockpileChips(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = []) {
  const blocked = blockingKinds(view, errors);
  const stock = pendingSpend(view, orders, errors).stock;
  return chipStockpiles(view, stock).map((s) => {
    const selling = sellingNow(orders, errors, s.kind);
    const free = Math.max(0, freeStock(s) - selling);
    const market = canTrade(view, s.kind) && view.market?.find((m) => m.kind === s.kind);
    const income = s.income.total;
    return {
      kind: s.kind, free, income, blocked: blocked.has(s.kind), tip: <StockpileTip s={s} view={view} selling={selling} ruleSells={market ? ruleSale(view, orders, errors, market)?.sold : 0}>{market && <MarketLinks kind={s.kind} sell={sellable(view, orders, errors, market) > 0} />}</StockpileTip>,
      label: `${s.kind}: ${free} free, ${signed(income)} a turn`,
      summary: `${s.kind}: ${free} free, ${signed(income)} a turn. ${coarsePointer() ? 'Tap' : 'Click'} to see where it comes from.`,
    };
  });
}

export function SupplyChips({ view, orders, errors }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const chips = stockpileChips(view, orders, errors);
  const touch = useCoarsePointer(true);
  if (!chips.length) return null;
  const era = eraResource(view.research.era);
  const many = chips.length > 5;
  const content = (c: (typeof chips)[number]) => <Fragment>{c.tip}<HistoryLink kind={c.kind} /><AskNudge id="iron" when={c.kind === 'Iron' && c.free < SMALL_COST} /></Fragment>;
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
        {chips.map((c) => <details key={c.kind} data-material={c.kind}><summary>{figures(c)}</summary>{content(c)}</details>)}</div>}>
      Materials{chips.some((c) => c.blocked) && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label="Material shortage" />}
    </Tip>}
    {chips.map((c) => <Tip key={c.kind} rich content={content(c)} summary={c.summary}
      className={`stat supply-stat supply-${c.kind.toLowerCase()}${c.kind === era ? ' supply-era' : ''}${c.blocked ? ' supply-short' : ''}`}>
      {figures(c, `supply-${c.kind}`)}
    </Tip>)}
  </div>;
}
