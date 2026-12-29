// The city tray (docs/design/phone-native/02-spec.md, section 8): the one bottom surface while one of your cities is
// selected. The name and the city's yields as painted icons with numbers, what it makes now (what follows it on the
// same row's second line; the queue itself is on the city page), and a sideways strip of build cards, the advisor's
// pick first. A card opens its build detail in the same tray; the
// quiet City link opens the city page. While a tile is being chosen on the map (a wonder's site, a tile to buy) the tray
// steps back to the short aim tray (trays/TileAim.tsx).
import { cityAfterMission } from '../../missions/model';
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { advisorOrders, cityAutomationFocus } from '../../automation';
import { advisorBuildPick } from '../../cityBuildPick';
import { plannedGrowth } from '../../citiesOverview';
import { cityAfterTombOrder } from '../../tombForecast';
import { itemKey, itemName, sameItem } from '../../data';
import { empireIfMet } from '../../empires';
import { feel } from '../../feel';
import { undoNotice } from '../../notice';
import { errorsWhere, isProductionOrder, refusalLine } from '../../orders';
import { withThe } from '../../resources';
import { foodEaten, isUnannexedOutpost, outpostGarrisoned, pendingDispositionOrder, withoutCityDisposition } from '../../provinces';
import { razeOffered, razeStep } from '../../razeOrders';
import { missionAt, wonderToChoose } from '../../missions/model';
import { useGame } from '../../store';
import type { CityView, Faction, Order, OrderError, PlayerView, ProductionItem } from '../../types';
import { loadedWasmModule, loadWasmModule } from '../../wasmClient';
import { Icon, Tip, TileFocusNote, YieldIcon, YieldSourceTable } from '../../ui/index';
import { cityOccupiedLine } from '../../ui/forecastWarnings';
import { useCityAlarms } from '../../ui/useCityAlarms';
import { LineIcon } from '../kit/lineIcons';
import { BuildDetail } from './BuildDetail';
import { buildCards, cityNow, cityStats, itemLabel, nowNext, type BuildCard } from './cityCards';
import { pictureArt, pictureIcon } from './itemPicture';
import { TileAim } from './TileAim';
import { useCityOrders, type CityOrders } from './useCityOrders';
import { CityPage } from '../pages/CityPage';
import { WherePage } from '../pages/WherePage';
import './city.css';

/** A build's painting: a unit's figure, a building's or improvement's miniature; an engraved icon while unpainted. */
export function ItemPicture({ item, faction, size, className = '' }: { item: ProductionItem; faction?: Faction; size: number; className?: string }) {
  const art = pictureArt(item, faction, size);
  return art ? <img className={`m-pic ${className}`} src={art} alt="" width={size} height={size} draggable={false} />
    : <span className={`m-pic m-pic-icon ${className}`} style={{ width: size, height: size }}><Icon name={pictureIcon(item, faction)} size={Math.round(size * 0.55)} /></span>;
}

/** A card's figure: a project's rate, else its cost and turns, each as an icon and a number; no turns while the Royal Tomb stops the city. */
export function CardFig({ card, size = 13 }: { card: BuildCard; size?: number }) {
  if (card.fig) return <span className="m-bcard-fig">{card.fig.icon === 'grow' ? <LineIcon name="grow" size={size} /> : <YieldIcon k={card.fig.icon} size={size} />}{card.fig.value}</span>;
  if (card.rate) return <span className="m-bcard-fig">{card.rate}</span>;
  return <span className="m-bcard-fig"><YieldIcon k={card.costUnit === 'Food' ? 'food' : 'production'} size={size} />{card.cost}{(card.turns !== null || card.noOutput) && <><LineIcon name="turns" size={size} />{card.turns ?? '—'}</>}</span>;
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

const NO_ORDERS: Order[] = [];
const NO_ERRORS: OrderError[] = [];

/** The city's yields as painted icons with numbers, then growth; each opens its breakdown. How the city picks its next tile is said once, under growth. */
export function CityStats({ city, view, big = false }: { city: CityView; view: PlayerView; big?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const { growth, planned } = plannedGrowth(view, city, orders);
  const growing = growth?.state === 'growing';
  return <>{cityStats(view, city, orders).map((st) => (
    <Tip key={st.key} className={`m-st m-cstat${big ? ' big' : ''}`} placement="top" summary={st.tip}
      content={st.key === 'grow' ? <><p>{st.tip}</p>{growing && <TileFocusNote yields={planned} />}</> : <><p>{st.tip}</p>{!(st.key === 'production' && view.players.find((p) => p.id === city.owner)?.faction === 'Egypt') && <YieldSourceTable yields={planned} k={st.key} title={false} focusNote={false} population={foodEaten(city) ? city.population : undefined} />}</>}>
      {st.key === 'grow' ? <LineIcon name="grow" size={big ? 18 : 15} /> : <YieldIcon k={st.key} size={big ? 17 : 14} />}
      <b className={st.bad ? 'm-neg' : undefined} data-testid={`city-stat-${st.key}`}>{st.value}</b>
    </Tip>
  ))}</>;
}

/** A name this long ("Upgrade Alpine Redoubt") can't set in two lines on the 92 px card, so its card is wider (#2152). */
const WIDE_NAME = 20;

function CardButton({ card, faction, onOpen }: { card: BuildCard; faction?: Faction; onOpen: () => void }) {
  const no = card.state === 'notyet' || card.state === 'blocked';
  return (
    <button type="button" className={`m-bcard ${card.state}${card.pick ? ' pick' : ''}${card.name.length > WIDE_NAME ? ' wide' : ''}`} data-testid="build-card" data-advisor-build="" data-item={card.key} data-name={card.name} data-unavailable={card.state === 'notyet' || undefined}
      aria-label={`${card.name}: ${card.state === 'notyet' ? `not yet, ${card.why}` : card.why ?? (card.rate ?? `${card.cost} ${card.costUnit}${card.noOutput ? ', no output' : card.turns === null ? '' : `, ${card.turns} turn${card.turns === 1 ? '' : 's'}`}`)}`} aria-current={card.state === 'active' || undefined}
      onClick={() => { onOpen(); feel.select(); }}>
      <ItemPicture item={card.item} faction={faction} size={36} />
      <b>{card.name}</b>
      {card.state === 'notyet' ? <span className="m-bcard-no">{card.queueable ? card.why : 'Not yet'}</span>
        : card.state === 'blocked' ? <span className="m-bcard-no">{card.why}</span>
        : <CardFig card={card} />}
      {no ? null : card.queued > 0 && card.state !== 'active' ? <i className="m-bcard-q" aria-hidden="true">{card.queued > 1 ? `×${card.queued}` : 'Queued'}</i> : null}
    </button>
  );
}

/**
 * The Now row's second line: the status, then what follows when the strip doesn't show it. Whole or not at all: when
 * "then Upgrade Alpine Redoubt" won't fit, the line says how many are queued instead (#2176).
 */
function NowLine({ status, mission, next }: { status: string; mission: string | null; next: (fits: boolean) => string | null }) {
  // A mission's work comes before the queue, so the line names only the mission, and wraps rather than cut its name.
  const full = mission ?? next(true);
  const text = `${status}${full ? ` · ${full}` : ''}`;
  const [tooLong, setTooLong] = useState<string | null>(null);
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || tooLong === text || !full) return;
    // The text's own width, unrounded (scrollWidth rounds a fraction of a pixel away, and the ellipsis shows).
    const range = document.createRange();
    if (typeof range.getBoundingClientRect !== 'function') return;
    range.selectNodeContents(el);
    if (range.getBoundingClientRect().width > el.getBoundingClientRect().width + 0.5) setTooLong(text);
  });
  const shown = tooLong === text && !mission ? next(false) : full;
  return <small ref={ref} className={mission ? 'wrap' : undefined} data-testid="city-now-next">{status}{shown ? ` · ${shown}` : ''}</small>;
}

export function CityTray({ city, view, act, onDetail, onPage }: { city: CityView; view: PlayerView; act: CityOrders; onDetail: (key: string) => void; onPage: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const pick = useAdvisorPick(city, view);
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const automated = !!cityAutomationFocus(city.id, view, orders);
  const now = cityNow({ view, city, orders, errors }, automated);
  const occupied = cityOccupiedLine(view, city);
  const unannexed = Boolean(view.rule_experiments?.provinces) && isUnannexedOutpost(city);
  const disp = city.detail?.disposition ?? 'Annexed';
  const pendingDisp = unannexed ? pendingDispositionOrder(orders, city.id) : undefined;
  const garrisoned = unannexed && disp === 'Occupied' ? outpostGarrisoned(view, city) : false;
  // The strip: what the city could start; what it makes now is the row above (a waiting first build too, #2152), and older units are on the page.
  const at = city.owner === view.me ? missionAt(view, city.id, orders) : null, wonderFor = at && wonderToChoose(view, at, orders) === 'now' ? at.text.name : null;
  const cards = occupied || unannexed ? [] : buildCards({ view, city, orders, errors }, pick).filter((c) => c.state !== 'active' && !(now.waiting && sameItem(c.item, now.item)) && (!c.olderOf || c.pick));
  const strip = new Set(cards.filter((c) => c.queued > 0).map((c) => itemKey(c.item)));
  const onStrip = (item: ProductionItem) => strip.has(itemKey(item));
  const notice = useGame((s) => s.notice);
  const alarm = useCityAlarms().find((a) => a.cityId === city.id);
  const refused = errorsWhere(orders, errors, (o) => isProductionOrder(o, city.id))[0];
  const buying = orders.find((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  const close = () => useGame.getState().select(null);
  // One line, the most pressing: what just happened with Undo (G17; the floating notice steps back while the tray is
  // up), frozen, refused, being razed, under attack, a purchase waiting for the turn's end, a wonder race lost, a captured city to keep or raze.
  const line: ReactNode = notice ? <p className="m-line m-buying" role="status" data-testid="city-notice"><span>{notice.text}</span>
      <button type="button" className="m-link" onClick={undoNotice}>Undo</button></p>
    : unannexed && pendingDisp ? <p className="m-line m-buying" role="status" data-testid="city-disposition-queued">
      <span>Queued: <b>{pendingDisp.disposition}</b> at turn end</span>
      <button type="button" className="m-link" disabled={view.finished} onClick={() => useGame.getState().editOrders((list) => withoutCityDisposition(list, city.id))}>Undo</button></p>
    : unannexed && disp === 'Pending' ? <p className="m-line warn" data-testid="city-disposition-prompt">
      <button type="button" className="m-link" onClick={() => { onPage(); feel.select(); }}>Conquered: choose Annex, Occupy, or Raze<span aria-hidden="true"> ›</span></button></p>
    : unannexed && disp === 'Occupied' ? <p className="m-line" data-testid="city-outpost-status">
      <button type="button" className="m-link" onClick={() => { onPage(); feel.select(); }}>Occupied outpost ({garrisoned ? 'garrisoned' : 'ungarrisoned'}): Annex or Raze<span aria-hidden="true"> ›</span></button></p>
    : occupied ? <p className="m-line warn" data-testid="city-occupied">{occupied}</p>
    : refused ? <p className="m-line warn" role="alert" data-testid="production-refused">{refusalLine(refused)} Choose another build.</p>
    : city.razing ? <p className="m-line warn" data-testid="city-razing-status">Being razed: {Math.max(1, city.population)} turn{city.population === 1 ? '' : 's'} left</p>
    : alarm ? <p className={`m-line ${alarm.kind === 'attack' ? 'warn' : 'closing'}`} data-testid="city-alarm">{alarm.kind === 'attack' ? `${city.name} is under attack` : `Army closing on ${city.name}`}</p>
    : buying ? <p className="m-line m-buying" data-testid="pending-purchase"><span>Buying <b>{itemLabel(view, city, buying.item)}</b> at turn end</span>
      <button type="button" className="m-link" disabled={view.finished} onClick={() => act.cancelBuy(buying.item)}>Cancel</button></p>
    : now.raceLost ? <p className="m-line m-buying warn" data-testid="city-race-lost"><span><b>{itemName({ kind: 'Building', building: now.raceLost.building }, faction)}</b> lost to {withThe(empireIfMet(view, now.raceLost.winner))}</span>
      {now.item && !automated && <button type="button" className="m-link" data-testid="race-lost-resume" aria-label={`Resume ${now.name}`} disabled={view.finished} onClick={act.resume}>Resume</button>}</p>
    : razeOffered(city) === 'yes' && razeStep(city, orders) === 'off' ? <p className="m-line" data-testid="city-captured-status">
      <button type="button" className="m-link" onClick={() => { onPage(); feel.select(); }}>Captured: keep or raze on its page<span aria-hidden="true"> ›</span></button></p>
    : !now.item && now.provinceSeatName ? <p className="m-line" data-testid="city-province-status">{now.provinceSeatName} picks at turn end</p>
    : null;
  const title = unannexed
    ? (disp === 'Pending' ? (pendingDisp ? `${city.name} · ${pendingDisp.disposition}` : `Decide ${city.name}`) : `${city.name} · outpost`)
    : now.choose ? `Choose what ${city.name} builds`
    : now.provinceSeatName && !now.item ? `${city.name} · province`
    : automated && !now.item ? `${city.name} · automated` : city.name;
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
      {now.item && !occupied && !unannexed && <div className="m-now" data-testid="city-now">
        <ItemPicture item={now.item} faction={faction} size={28} className="round" />
        <span className="m-now-name"><b>{now.name}</b><NowLine status={now.status} mission={now.mission} next={(fits) => nowNext(now, onStrip, fits)} /></span>
        {now.cost !== null && <span className={`m-meter${now.waiting ? ' low' : ''}`} role="img" aria-label={`${now.stored} of ${now.cost}`}><i style={{ width: `${Math.min(100, Math.round((100 * now.stored) / Math.max(1, now.cost)))}%`, background: now.underAttack ? 'var(--muted)' : 'var(--y-production)' }} /></span>}
        {!view.finished && <button type="button" className="m-x m-qx" aria-label={`Stop building ${now.name}`} data-testid="production-stop" onClick={act.stop}><Icon name="ui-cross" size={12} /></button>}
      </div>}
      {cards.length > 0 && wonderFor && <p className="m-line m-ask" data-testid="city-wonder-ask">Start the wonder for “{wonderFor}”</p>}
      {cards.length > 0 && <div className="m-bcards" role="group" aria-label={`What ${city.name} can build`} data-testid="build-cards">
        {cards.map((c) => <CardButton key={c.key} card={c} faction={faction} onOpen={() => onDetail(c.key)} />)}
      </div>}
    </section>
  );
}

/**
 * The bottom surface for your own city: its tray, a build's detail or the city page, or the aiming line while a tile is
 * chosen. An advisor step that names a control only the page has (Automate, Buy a tile) opens the page.
 */
export function CitySurface({ city: standing, view }: { city: CityView; view: PlayerView }) {
  const [detail, setDetail] = useState<string | null>(null);
  const [page, setPage] = useState<'player' | 'advisor' | null>(null);
  // Where to build a costly building, over its detail (pages/WherePage.tsx).
  const [where, setWhere] = useState<ProductionItem | null>(null);
  const placing = useGame((s) => s.place?.city === standing.id);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS;
  const errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  // Every card, figure and page below reads the city as the Royal Tomb order given this turn leaves it.
  const city = useMemo(() => cityAfterTombOrder(view, cityAfterMission(view, standing, orders), orders), [view, standing, orders]);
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
  useEffect(() => { if (placing) { setPage(null); setDetail(null); setWhere(null); } }, [placing]);
  useEffect(() => setWhere(null), [detail]);
  // A card's key can move on as its tile is queued (a terrain improvement, a wonder's site): it is found again by kind.
  const cards = detail ? buildCards({ view, city, orders, errors }, null) : [];
  const card = detail ? cards.find((c) => c.key === detail)
    ?? cards.find((c) => (c.item.kind === 'Improvement' && detail.startsWith(`i:${c.item.improvement}:`)) || (c.item.kind === 'Wonder' && detail.startsWith(`w:${c.item.building}:`))) : undefined;
  return (
    <div ref={setHost} className="m-city-host" data-advisor-expand="">
      {placing ? <TileAim city={city} view={view} />
        : page ? <CityPage city={city} view={view} act={act} onClose={() => setPage(null)} onDetail={(key) => { setPage(null); setDetail(key); }} />
        : card ? <>
          <BuildDetail key={card.key} card={card} city={city} view={view} act={act} onBack={() => setDetail(null)} onWhere={() => setWhere(card.item)} />
          {where && <WherePage item={where} here={city.id} view={view} onClose={() => setWhere(null)} />}
        </>
        : <CityTray city={city} view={view} act={act} onDetail={setDetail} onPage={() => setPage('player')} />}
    </div>
  );
}
