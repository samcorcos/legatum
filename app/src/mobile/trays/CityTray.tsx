// The city tray (docs/design/phone-native/02-spec.md, section 8): the one bottom surface while one of your cities is
// selected. The name and the city's yields as painted icons with numbers, what it makes now with the queue under it,
// and a sideways strip of build cards, the advisor's pick first. A card opens its build detail in the same tray; the
// quiet City link opens the city page. While a tile is being chosen on the map (a wonder's site, a tile to buy) the tray
// steps back to one aiming line.
import { useEffect, useState, type ReactNode } from 'react';
import { advisorOrders, cityAutomationFocus } from '../../automation';
import { advisorBuildPick } from '../../cityBuildPick';
import { itemIcon, itemName } from '../../data';
import { feel } from '../../feel';
import { errorsWhere, isProductionOrder, refusalLine } from '../../orders';
import { useGame } from '../../store';
import type { CityView, Faction, Order, PlayerView, ProductionItem } from '../../types';
import { itemArtUrl } from '../../unlockArt';
import { unitCardUrl } from '../../unitArt';
import { loadedWasmModule, loadWasmModule } from '../../wasmClient';
import { Icon, Tip, YieldIcon, YieldSourceTable } from '../../ui/index';
import { cityOccupiedLine } from '../../ui/forecastWarnings';
import { LineIcon } from '../kit/lineIcons';
import { BuildDetail } from './BuildDetail';
import { buildCards, cityNow, cityStats, itemLabel, type BuildCard } from './cityCards';
import { useCityOrders, type CityOrders } from './useCityOrders';
import { CityPage } from '../pages/CityPage';
import './city.css';

/** A build's painting: a unit's figure, a building's or improvement's miniature; the engraved icon while unpainted. */
export function ItemPicture({ item, faction, size, className = '' }: { item: ProductionItem; faction?: Faction; size: number; className?: string }) {
  const art = item.kind === 'Unit' ? unitCardUrl(item.unit, faction) ?? itemArtUrl(item, faction, 128) : itemArtUrl(item, faction, size > 64 ? 256 : 128);
  return art ? <img className={`m-pic ${className}`} src={art} alt="" width={size} height={size} draggable={false} />
    : <span className={`m-pic m-pic-icon ${className}`} style={{ width: size, height: size }}><Icon name={itemIcon(item, faction)} size={Math.round(size * 0.55)} /></span>;
}

/** The advisor's pick for this idle city (the plan loads with the engine; until then nothing is ringed). */
function useAdvisorPick(city: CityView, view: PlayerView): string | null {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const [, loaded] = useState(0);
  const idle = !city.detail?.producing && !city.detail?.production_queue?.length;
  useEffect(() => {
    if (!idle || loadedWasmModule()) return;
    let live = true;
    void loadWasmModule().then(() => { if (live) loaded((n) => n + 1); }).catch(() => { /* No pick without the plan. */ });
    return () => { live = false; };
  }, [idle]);
  return idle && loadedWasmModule() ? advisorBuildPick(view, orders, city.id, advisorOrders(view)) : null;
}

/** The city's yields as painted icons with numbers, then growth; each opens its breakdown. */
export function CityStats({ city, view, big = false }: { city: CityView; view: PlayerView; big?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const d = city.detail!;
  return <>{cityStats(view, city, orders).map((st) => (
    <Tip key={st.key} className={`m-st m-cstat${big ? ' big' : ''}`} placement="top" summary={st.tip}
      content={st.key === 'grow' ? st.tip : <><p>{st.tip}</p>{!(st.key === 'production' && view.players.find((p) => p.id === city.owner)?.faction === 'Egypt') && <YieldSourceTable yields={d.yields} k={st.key} />}</>}>
      {st.key === 'grow' ? <LineIcon name="grow" size={big ? 18 : 15} /> : <YieldIcon k={st.key} size={big ? 17 : 14} />}
      <b className={st.bad ? 'm-neg' : undefined} data-testid={`city-stat-${st.key}`}>{st.value}</b>
    </Tip>
  ))}</>;
}

function CardButton({ card, faction, onOpen }: { card: BuildCard; faction?: Faction; onOpen: () => void }) {
  const no = card.state === 'notyet' || card.state === 'blocked';
  return (
    <button type="button" className={`m-bcard ${card.state}${card.pick ? ' pick' : ''}`} data-testid="build-card" data-advisor-build="" data-item={card.key} data-unavailable={card.state === 'notyet' || undefined}
      aria-label={`${card.name}: ${card.state === 'notyet' ? 'not yet' : card.why ?? (card.rate ?? `${card.cost} ${card.costUnit}, ${card.turns ?? 'no'} turns`)}`} aria-current={card.state === 'active' || undefined}
      onClick={() => { onOpen(); feel.select(); }}>
      <ItemPicture item={card.item} faction={faction} size={42} />
      <b>{card.name}</b>
      {card.state === 'notyet' ? <span className="m-bcard-no">Not yet</span>
        : card.state === 'blocked' ? <span className="m-bcard-no">{card.why}</span>
        : card.rate ? <span className="m-bcard-fig">{card.rate}</span>
        : <span className="m-bcard-fig"><YieldIcon k={card.costUnit === 'Food' ? 'food' : 'production'} size={12} />{card.cost}<LineIcon name="turns" size={12} />{card.turns ?? '—'}</span>}
      {no ? null : card.queued > 0 && card.state !== 'active' ? <i className="m-bcard-q" aria-hidden="true">{card.queued > 1 ? `×${card.queued}` : 'Queued'}</i> : null}
    </button>
  );
}

export function CityTray({ city, view, act, onDetail, onPage }: { city: CityView; view: PlayerView; act: CityOrders; onDetail: (key: string) => void; onPage: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const pick = useAdvisorPick(city, view);
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const automated = !!cityAutomationFocus(city.id, view, orders);
  const now = cityNow({ view, city, orders }, automated);
  const occupied = cityOccupiedLine(view, city);
  const cards = occupied ? [] : buildCards({ view, city, orders }, pick);
  const refused = errorsWhere(orders, errors, (o) => isProductionOrder(o, city.id))[0];
  const d = city.detail!;
  const buying = orders.find((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  const close = () => useGame.getState().select(null);
  // One line, the most pressing: frozen, refused, being razed, waiting on the tomb, a wonder race lost.
  const line: ReactNode = occupied ? <p className="m-line warn" data-testid="city-occupied">{occupied}</p>
    : refused ? <p className="m-line warn" role="alert" data-testid="production-refused">{refusalLine(refused)} Choose another build.</p>
    : city.razing ? <p className="m-line warn" data-testid="city-razing-status">Being razed: {Math.max(1, city.population)} turn{city.population === 1 ? '' : 's'} left</p>
    : d.wonder_lost && !now.item ? <p className="m-line warn">{itemName({ kind: 'Building', building: d.wonder_lost.building }, faction)} was completed elsewhere. Choose a new build.</p>
    : buying ? <p className="m-line m-buying" data-testid="pending-purchase">Buying <b>{itemLabel(view, city, buying.item)}</b> at turn end
      <button type="button" className="m-link" disabled={view.finished} onClick={() => act.cancelBuy(buying.item)}>Cancel</button></p>
    : null;
  const first = now.rows[0];
  const title = now.choose ? `Choose what ${city.name} builds` : automated && !now.item ? `${city.name} · automated` : city.name;
  return (
    <section className={`m-fl m-tray m-city${now.choose ? ' choose' : ''}`} data-testid="city-tray" data-advisor-actions="" aria-label={title}>
      <div className="m-th">
        <h2 data-testid="city-tray-title">{title}</h2>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label={`Close ${city.name}`} data-testid="city-tray-close" onClick={close}><Icon name="ui-cross" size={16} /></button>
      </div>
      <div className="m-cstats">
        <CityStats city={city} view={view} />
        <span className="m-grow" />
        <button type="button" className="m-link m-city-link" data-testid="city-tray-page" onClick={() => { onPage(); feel.select(); }}>City<span aria-hidden="true"> ›</span></button>
      </div>
      {line}
      {now.item && !occupied && <div className="m-now" data-testid="city-now">
        <ItemPicture item={now.item} faction={faction} size={28} className="round" />
        <span className="m-now-name"><b>{now.name}</b><small>{now.status}</small></span>
        {now.cost !== null && <span className={`m-meter${now.waiting ? ' low' : ''}`} role="img" aria-label={`${now.stored} of ${now.cost}`}><i style={{ width: `${Math.min(100, Math.round((100 * now.stored) / Math.max(1, now.cost)))}%`, background: 'var(--y-production)' }} /></span>}
        {!view.finished && <button type="button" className="m-x m-qx" aria-label={`Stop building ${now.name}`} data-testid="production-stop" onClick={act.stop}><Icon name="ui-cross" size={12} /></button>}
      </div>}
      {first && !occupied && <div className="m-qrow" data-testid="city-queue-row">
        <ItemPicture item={first.item} faction={faction} size={22} className="round" />
        <button type="button" className="m-qname" onClick={onPage}>{first.name}<small>{first.note}{now.rows.length > 1 ? ` · +${now.rows.length - 1} more` : ''}</small></button>
        {!view.finished && <button type="button" className="m-x m-qx" aria-label={`Remove ${first.name} from queue`} onClick={() => act.remove(first.index)}><Icon name="ui-cross" size={12} /></button>}
      </div>}
      {cards.length > 0 && <div className="m-bcards" role="group" aria-label={`What ${city.name} can build`} data-testid="build-cards">
        {cards.map((c) => <CardButton key={c.key} card={c} faction={faction} onOpen={() => onDetail(c.key)} />)}
      </div>}
    </section>
  );
}

/** Choosing a tile on the map: the tray is one aiming line with Cancel (the map prices the tiles; a tap there orders). */
function CityAim({ city, view }: { city: CityView; view: PlayerView }) {
  const place = useGame((s) => s.place)!;
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  useEffect(() => {
    const cancel = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); useGame.getState().set({ place: null }); } };
    window.addEventListener('keydown', cancel, true);
    return () => window.removeEventListener('keydown', cancel, true);
  }, []);
  const name = place.building ? itemName({ kind: 'Building', building: place.building }, faction) : null;
  const verb = place.intent === 'buy' ? 'Buy' : place.intent === 'queue' ? 'Queue' : 'Build';
  return (
    <section className="m-fl m-tray" data-testid="city-placement" aria-label={name ? `Choose a tile for ${name}` : 'Choose a tile to buy'}>
      <div className="m-aim">
        <p>{name ? `Tap a marked tile for ${name}` : `Tap a priced tile to buy it`}<small>{name ? `${verb} in ${city.name}` : `For ${city.name} · ${view.economy.gold} Gold`}</small></p>
        <button type="button" className="m-btn" data-testid="city-placement-cancel" onClick={() => useGame.getState().set({ place: null })}>Cancel</button>
      </div>
    </section>
  );
}

/**
 * The bottom surface for your own city: its tray, a build's detail or the city page, or the aiming line while a tile is
 * chosen. An advisor step that names a control only the page has (Automate, Buy a tile) opens the page.
 */
export function CitySurface({ city, view }: { city: CityView; view: PlayerView }) {
  const [detail, setDetail] = useState<string | null>(null);
  const [page, setPage] = useState<'player' | 'advisor' | null>(null);
  const placing = useGame((s) => s.place?.city === city.id);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const act = useCityOrders(city, view);
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  useEffect(() => {
    if (!host) return;
    const open = () => setPage((p) => p ?? 'advisor');
    const release = () => setPage((p) => (p === 'advisor' ? null : p));
    host.addEventListener('advisor-expand', open);
    host.addEventListener('advisor-release', release);
    return () => { host.removeEventListener('advisor-expand', open); host.removeEventListener('advisor-release', release); };
  }, [host]);
  // A placement or a purchase from the page goes to the map: the page steps aside for it.
  useEffect(() => { if (placing) { setPage(null); setDetail(null); } }, [placing]);
  // A card's key can move on as its tile is queued (a terrain improvement, a wonder's site): it is found again by kind.
  const cards = detail ? buildCards({ view, city, orders }, null) : [];
  const card = detail ? cards.find((c) => c.key === detail)
    ?? cards.find((c) => (c.item.kind === 'Improvement' && detail.startsWith(`i:${c.item.improvement}:`)) || (c.item.kind === 'Wonder' && detail.startsWith(`w:${c.item.building}:`))) : undefined;
  return (
    <div ref={setHost} className="m-city-host" data-advisor-expand="">
      {placing ? <CityAim city={city} view={view} />
        : page ? <CityPage city={city} view={view} act={act} onClose={() => setPage(null)} onDetail={(key) => { setPage(null); setDetail(key); }} />
        : card ? <BuildDetail key={card.key} card={card} city={city} view={view} act={act} onBack={() => setDetail(null)} />
        : <CityTray city={city} view={view} act={act} onDetail={setDetail} onPage={() => setPage('player')} />}
    </div>
  );
}
