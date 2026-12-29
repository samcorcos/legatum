// The city page (docs/design/phone-native/02-spec.md, section 8, City page): everything the tray leaves out, as 52 px
// rows in the sheet's language. What it makes and its queue, Automate, Gold to spend and Buy a tile, every build by
// kind, then the city itself: growth, defence, tiles, buildings, wonders and whatever its people or its situation add.
// A build row opens the build's detail in the tray (where a costly building is compared across your cities and an
// upgrade queues after its building). A captured city ends with Raze, which lists what it destroys before it is ordered.
// The desktop's full city panel is not opened from here: everything it lets you do is on this page or the tray.
import { cityMissionLines, MISSION_ICON, savingWarning } from '../../missions/model';
import { openMissions } from '../../missions/state';
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { cityAutomationFocus, setCityAutomation, storedCityAutomationFocus } from '../../automation';
import { BOMBARD_RULE, cityExposedLine } from '../../bombard';
import { capitalFallLine, publicCityBuy } from '../../buyCity';
import { capitalLine, capitalMark } from '../../capitalMark';
import { AskCity } from '../shared';
import { plannedGrowth } from '../../citiesOverview';
import { claimSummary, territoryCounts } from '../../cityProgress';
import { tileBuyState } from '../../cityTileBuy';
import { isGrow, isNoGoldPlayer, itemName, RULES } from '../../data';
import { empireIfMet, empireOfPlayer } from '../../empires';
import { withThe } from '../../resources';
import { feel } from '../../feel';
import { cityDefenceTip, cityFireStatus, cityHealStatus } from '../../format';
import { WALLS_STONE } from '../../map/siegeMark';
import { GOAL_CITY_ICON, goalCitiesAt, goalCityLine, tombCityNote, tombOnAfterOrders } from '../../goalCities';
import { errorsWhere, isProductionOrder, orderCity, refusalLine, toggleBuyTile } from '../../orders';
import { projectedPopulationForRaze, razeLossLines, razeLosses } from '../../razeLosses';
import { captureBounty } from '../../foreignCity';
import {
  PROVINCE_PROGRAMMES,
  canEstablishProvinceSeat,
  effectiveProvinceOverride,
  effectiveProvinceProgramme,
  effectiveProvinceSeat,
  isProvinceManagedMember,
  isUnannexedOutpost,
  outpostGarrisoned,
  pendingDispositionOrder,
  programmeSummary,
  provinceForSeat,
  withCityDisposition,
  withProvinceOverride,
  withProvinceProgramme,
  withProvinceSeat,
  withoutCityDisposition,
} from '../../provinces';
import { razeOffered, razeStep, withRaze, withoutRaze } from '../../razeOrders';
import { useFocusBack } from '../../useFocusBack';
import { useGame } from '../../store';
import type { CityView, Order, PlayerView } from '../../types';
import { Icon, Tip, YieldIcon } from '../../ui/index';
import { purchasePreviews } from '../../ui/productionPurchases';
import { cityOccupiedLine, cityProductionWarning } from '../../ui/forecastWarnings';
import { lockedWonders, otherWonderSite, ownWonder, yamRelayHint } from '../../wonderLocks';
import { WONDER_INFO, WONDER_PERCENT, cityWonders, wonderArt, wonderYieldWord } from '../../wonders';
import { LineIcon } from '../kit/lineIcons';
import { buildCards, cityNow, KIND_WORD, itemLabel, type BuildCard, type CardKind } from '../trays/cityCards';
import { CityStats, ItemPicture } from '../trays/CityTray';
import type { CityOrders } from '../trays/useCityOrders';
import '../kit/page.css';

/** "12 turns", "90 of 240 kept", "Under attack" and "Royal Tomb" never part at a line's end on a narrow phone. */
const keepTogether = (text: string) => text.replace('Royal Tomb', 'Royal\u00a0Tomb').replace(/(\d|Under) (turns?|attack|kept)\b/g, '$1\u00a0$2').replace(/(\d) of (\d)/g, '$1\u00a0of\u00a0$2');

const Chev = () => <Icon name="ui-chevron-down" size={14} className="m-chev" />;

function Row({ art, line, sub, end, onClick, testId, advisor, tone }: { art: ReactNode; line: ReactNode; sub?: ReactNode; end?: ReactNode; onClick?: () => void; testId?: string; advisor?: string; tone?: 'alarm' }) {
  const inner = <>{art}<span className="m-row-text"><span className="m-row-line">{line}</span>{sub && <small>{sub}</small>}</span>{end}</>;
  return <li data-testid={testId}>{onClick
    ? <button type="button" className={`m-row${tone ? ` ${tone}` : ''}`} data-advisor-target={advisor} onClick={onClick}>{inner}</button>
    : <div className={`m-row${tone ? ` ${tone}` : ''}`}>{inner}</div>}</li>;
}
const Emblem = ({ children, tone }: { children: ReactNode; tone?: 'alarm' | 'good' }) => <span className={`m-row-art m-emblem${tone ? ` ${tone}` : ''}`}>{children}</span>;

export function CityPage({ city, view, act, onClose, onDetail }: { city: CityView; view: PlayerView; act: CityOrders; onClose: () => void; onDetail: (key: string) => void }) {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  // Raze asks first, in place: what it destroys, then Keep or Raze.
  const [razeAsk, setRazeAsk] = useState(false);
  useEffect(() => { setRazeAsk(false); }, [city.id]);
  const razeButton = useFocusBack();
  const { back } = razeButton;
  const keep = useCallback(() => { back(); setRazeAsk(false); }, [back]);
  useEffect(() => {
    if (!razeAsk) return;
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); keep(); } };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [razeAsk, keep]);
  // Online, the host's answer about aircraft arrives after the raze confirm opens.
  useGame((s) => (razeAsk ? s.forecastTick : 0));
  const purchases = useMemo(() => purchasePreviews(client, city, view, orders, errors), [client, city, view, orders, errors]);

  const d = city.detail!;
  const owner = view.players.find((p) => p.id === city.owner);
  const faction = owner?.faction;
  /** The Walls bar under the owner's own name ("Alpine Redoubt"), as on every surface that labels it. */
  const wallsName = itemName({ kind: 'Building', building: 'Walls' }, faction);
  const done = view.finished;
  const noGold = isNoGoldPlayer(view);
  const automated = !!cityAutomationFocus(city.id, view, orders);
  const now = cityNow({ view, city, orders, errors }, automated);
  const occupied = cityOccupiedLine(view, city);
  const unannexed = Boolean(view.rule_experiments?.provinces) && isUnannexedOutpost(city);
  const provinceMember = !unannexed && isProvinceManagedMember(view, city, orders);
  const provincesOn = Boolean(view.rule_experiments?.provinces) && city.owner === view.me && !unannexed;
  const isSeat = provincesOn && effectiveProvinceSeat(city, orders);
  const standingSeat = Boolean(d.province_seat);
  const seatId = provincesOn && !isSeat ? d.province_of ?? null : null;
  const canMakeSeat = provincesOn && !isSeat && canEstablishProvinceSeat(view, city, orders);
  const disp = d.disposition ?? 'Annexed';
  const pendingDisp = unannexed ? pendingDispositionOrder(orders, city.id) : undefined;
  const garrisoned = unannexed && disp === 'Occupied' ? outpostGarrisoned(view, city) : false;
  const canOccupy = !city.original_capital && !city.is_capital && city.founder !== view.me;
  const dispRazeBlocked = Boolean(d.raze_blocker || city.original_capital);
  const cards = occupied || unannexed ? [] : buildCards({ view, city, orders, errors }, null);
  const refused = errorsWhere(orders, errors, (o) => isProductionOrder(o, city.id))[0];
  const buying = orders.find((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  const buyingPrice = buying ? [...purchases.options.values()].find((p) => p.selected)?.cost ?? null : null;
  const tile = tileBuyState(city, view, orders, errors);
  const { planned, surplus, growth, taken: foodTaken, razing, turns: buildTurns } = plannedGrowth(view, city, orders);
  const claim = claimSummary(city, view);
  const counts = territoryCounts(d);
  const mark = capitalMark(view, city);
  const fall = capitalFallLine(view, city);
  const exposed = cityExposedLine(view, city);
  const fire = cityFireStatus(view, city);
  const heal = cityHealStatus(city);
  const wonders = cityWonders(view, city);
  const based = (view.aircraft ?? []).filter((a) => a.city === city.id);
  const idle = d.idle_buildings ?? [];
  const egyptBuilding = faction === 'Egypt' && !!act.producing && !isGrow(act.producing);
  // Offered only while there is surplus Food to grow on instead.
  const growOption = egyptBuilding ? d.options.find((o) => isGrow(o.item) && (!o.yields || o.yields.total.food > 2 * city.population)) : undefined;
  // The catalogue by kind, each folded to its best few (units by upgrade line; an older unit only in the open list,
  // after its line's lead). A kind with a single build joins the others under "Other builds".
  // The world wonders this city can't start and the one you built close the World wonders group, which then stands
  // even with one card or none; the Mongols' Yam Relay line closes Buildings (the old panel's locked list and hint).
  const locked = occupied || unannexed ? [] : lockedWonders(view, city);
  const built = occupied || unannexed ? null : ownWonder(view);
  const yam = occupied || unannexed ? null : yamRelayHint(view, city);
  const otherWonder = otherWonderSite(view, city);
  const wonderRows = locked.length > 0 || !!built;
  const byKind = new Map<CardKind, BuildCard[]>();
  for (const c of cards) byKind.set(c.kind, [...(byKind.get(c.kind) ?? []), c]);
  if (wonderRows && !byKind.has('wonder')) byKind.set('wonder', []);
  const groups: { key: string; title: string; list: BuildCard[] }[] = [];
  const singles: BuildCard[] = [];
  for (const [kind, list] of byKind) {
    if (list.filter((c) => !c.olderOf).length > 1 || (kind === 'wonder' && wonderRows)) groups.push({ key: kind, title: KIND_WORD[kind], list });
    else singles.push(...list);
  }
  if (singles.length) groups.push({ key: 'other', title: groups.length ? 'Other builds' : 'Builds', list: singles });
  // Projects come last, whatever order the cards arrived in.
  groups.sort((a, b) => Number(a.key === 'project') - Number(b.key === 'project'));
  const yamHome = groups.find((g) => g.key === 'building')?.key ?? groups.find((g) => g.key !== 'project')?.key ?? null;
  // What a captor would take from your treasury with this city (Switzerland), once it is worth defending over.
  const bounty = captureBounty(view, city);
  // The captor's take is a standing fact: alarm only while the city is under attack or an enemy stands next to it.
  const danger = !!(d.attacked_last_turn || d.heal_blocked || d.walls_blocked);
  // A refused order sits under the row it concerns: Raze's in the Raze row, a purchase's under Gold, the rest under
  // Production.
  const refusedOf = (pred: (o: Order) => boolean) => errorsWhere(orders, errors, (o) => orderCity(o) === city.id && !isProductionOrder(o, city.id) && pred(o));
  const razeRefused = refusedOf((o) => o.type === 'Raze');
  const saving = savingWarning(view, orders);
  const goldRefused = refusedOf((o) => o.type === 'BuyTile' || o.type === 'BuyItem');
  const otherRefused = refusedOf((o) => o.type !== 'Raze' && o.type !== 'BuyTile' && o.type !== 'BuyItem');
  const refusedRows = (list: string[], key: string) => list.map((m, i) => <Row key={`${key}-${i}`} testId="city-order-refused" tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line={<b>Order refused</b>} sub={refusalLine(m)} />);
  // A Byzantium that could buy this city now: its price, and what raises it (the old panel's offer line).
  const offer = publicCityBuy(view, city.id);
  // Raze (rules 151 and 160): only a city you captured, never an original capital.
  const raze = razeOffered(city);
  const step = razeStep(city, orders);
  const razePop = projectedPopulationForRaze(city, orders, tombOnAfterOrders(view, orders), view);
  const razeTurns = Math.max(1, razePop);
  const razeLeft = `${razeTurns} turn${razeTurns === 1 ? '' : 's'}`;
  const goldPerPop = RULES.razeGoldPerPopulation;
  const razeLoss = razeAsk ? razeLossLines(razeLosses(view, city, orders, client)) : [];
  const editOrders = useGame.getState().editOrders;
  const meter = (value: number, max: number, color: string) => <span className="m-meter m-row-meter" role="img" aria-label={`${value} of ${max}`}><i style={{ width: `${Math.min(100, Math.round((100 * value) / Math.max(1, max)))}%`, background: color }} /></span>;
  const kicker = unannexed
    ? `${disp === 'Pending' ? 'Conquered city' : 'Occupied outpost'} · ${city.population} population`
    : `${city.is_capital ? 'Your capital' : 'Your city'} · ${city.population} population`;
  const gold = purchases.gold.toLocaleString('en-US');
  // A row past the fold stays mounted, hidden, so the advisor can find it and ring the All row first.
  const buildRow = (c: BuildCard, older = false, hidden = false) => <li key={c.key} hidden={hidden}><button type="button" className={`m-row${c.state === 'notyet' || older ? ' quiet' : ''}${older ? ' m-row-older' : ''}`} data-advisor-build="" data-item={c.key} data-name={c.name} data-unavailable={c.state === 'notyet' || undefined}
    onClick={() => { onDetail(c.key); feel.select(); }}>
    <ItemPicture item={c.item} faction={faction} size={40} className="m-row-art" />
    <span className="m-row-text"><span className="m-row-line"><b>{c.name}</b>{c.state === 'active' ? ' · building' : c.queued ? ' · queued' : ''}</span>
      <small>{c.state === 'notyet' ? (c.queueable ? c.why : `Not yet · ${c.why}`) : c.state === 'blocked' ? c.why
        : c.rate ?? <span className="m-figs"><YieldIcon k={c.costUnit === 'Food' ? 'food' : 'production'} size={13} />{c.cost}{c.noOutput ? ' · No output' : c.turns !== null && <><LineIcon name="turns" size={13} />{c.turns}</>}
          {c.note ? ` · ${c.note}` : ''}{c.where ? ` · ${c.where}` : ''}{c.tiles > 1 ? ` · ${c.tiles} tiles to choose from` : ''}</span>}</small></span>
    <Chev />
  </button></li>;
  const SHOWN = 3;
  // One kind of build as a section, folded to its best few.
  const groupView = (g: { key: string; title: string; list: BuildCard[] }, extra: ReactNode = null) => {
    const leads = g.list.filter((c) => !c.olderOf);
    const all = open.has(g.key) || g.list.length <= SHOWN + 1;
    const folded = all ? [] : [...leads.slice(SHOWN), ...g.list.filter((c) => c.olderOf)];
    return <section key={g.key} aria-label={g.title} data-advisor-fold={all ? undefined : ''}>
      <h3 className="m-sec">{g.title}</h3>
      <ul className="m-rows" data-testid={`city-page-builds-${g.key}`}>
        {leads.flatMap((c, i) => [buildRow(c, false, !all && i >= SHOWN), ...g.list.filter((o) => o.olderOf === c.key).map((o) => buildRow(o, true, !all))])}
        {!all && <li><button type="button" className="m-row" data-testid={`city-page-all-${g.key}`} data-advisor-unfold="" onClick={() => setOpen(new Set([...open, g.key]))}>
          <span className="m-row-art m-emblem"><Icon name="ui-chevron-down" size={16} /></span>
          <span className="m-row-text"><span className="m-row-line"><b>All {g.list.length}</b> {g.title.toLowerCase()}</span><small>{folded.map((c) => c.name).join(', ')}</small></span>
        </button></li>}
        {extra}
      </ul>
    </section>;
  };
  const yamRow = yam && <Row key="yam" testId="city-yam" art={<ItemPicture item={{ kind: 'Building', building: 'YamRelayStation' }} faction={faction} size={40} className="m-row-art" />} line={<b>Yam Relay Station</b>} sub={yam} />;
  const wonderExtra = <>
    {locked.length > 0 && (open.has('locked') ? locked.map((w) => <li key={w.building} data-testid="wonder-locked" data-wonder={w.building}><div className="m-row quiet">
      <ItemPicture item={{ kind: 'Building', building: w.building }} faction={faction} size={40} className="m-row-art" />
      <span className="m-row-text"><span className="m-row-line"><b>{w.name}</b> · <YieldIcon k="production" size={13} />{w.cost}</span><small>{w.blocker}</small></span>
    </div></li>)
      : <li><button type="button" className="m-row" data-testid="city-page-locked" onClick={() => setOpen(new Set([...open, 'locked']))}>
        <span className="m-row-art m-emblem"><Icon name="mark-lock" size={18} /></span>
        <span className="m-row-text"><span className="m-row-line"><b>{locked.length} world wonder{locked.length === 1 ? '' : 's'}</b> you can't build yet</span>
          <small>{otherWonder ? `${otherWonder.city.name} ${otherWonder.now ? 'is building' : 'has queued'} ${itemName({ kind: 'Building', building: otherWonder.building }, faction)}` : 'Tap to see what each needs'}</small></span>
        <Icon name="ui-chevron-down" size={16} />
      </button></li>)}
    {built && <Row testId="wonder-limit-used" art={<ItemPicture item={{ kind: 'Building', building: built }} faction={faction} size={40} className="m-row-art" />} line={<>You built <b>{itemName({ kind: 'Building', building: built }, faction)}</b></>}
      sub="Each empire builds one world wonder" />}
  </>;

  // It covers the map but asks no decision (data-dismissible, as the unit page): the advisor keeps teaching and rings
  // what is on it. Without the mark the advisor hid as the page opened for its ring, and the page shut again, in a loop.
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-city-page" role="dialog" aria-label={city.name} data-testid="city-page" data-game-overlay="" data-dismissible="city-page">
      <header className="m-unit-head">
        <span className="m-unit-who">
          <h2>{city.name}</h2>
          <span className="m-mut">{kicker}</span>
        </span>
        <button type="button" className="m-x" aria-label={`Close ${city.name}`} data-testid="city-page-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        <div className="m-cstats big" data-testid="city-page-yields"><CityStats city={city} view={view} big /></div>
        {!done && !occupied && !unannexed && !provinceMember && !razing && city.owner === view.me && <AskCity key={city.id}
          view={view} cityId={city.id} orders={orders} surplus={surplus} faction={faction} yields={planned} idle={d.idle_yields ?? d.yields} queue={act.queue}
          producing={act.producing} turns={buildTurns} warning={cityProductionWarning(city, orders, faction, view)}
          options={d.resistance > 0 ? [] : cards.flatMap(c => c.state === 'ready' && c.option ? [c.option] : [])} />}

        {unannexed && <>
          <h3 className="m-sec">{disp === 'Pending' ? 'Conquest disposition' : 'Occupied outpost'}</h3>
          <ul className="m-rows" data-testid={disp === 'Pending' ? 'conquest-disposition-card' : 'occupied-outpost-card'} data-advisor-target={disp === 'Pending' ? 'conquestDisposition' : undefined}>
            {disp === 'Occupied' && (
              <Row
                testId="outpost-garrison-status"
                tone={garrisoned ? undefined : 'alarm'}
                art={<Emblem tone={garrisoned ? 'good' : 'alarm'}><Icon name="fortify" size={18} /></Emblem>}
                line={<b>{garrisoned ? 'Garrisoned outpost' : 'Ungarrisoned outpost'}</b>}
                sub={garrisoned ? 'No upkeep · deposits and roads active' : 'No upkeep · station your military unit here to use deposits and roads'}
              />
            )}
            {pendingDisp && (
              <Row
                testId="disposition-queued"
                art={<Emblem tone="good"><Icon name="ui-check" size={18} /></Emblem>}
                line={<>Queued: <b>{pendingDisp.disposition}</b> at turn end</>}
                sub="Tap to undo"
                onClick={done ? undefined : () => { editOrders((list) => withoutCityDisposition(list, city.id)); setRazeAsk(false); feel.select(); }}
              />
            )}
            {razeAsk ? (
              <li data-testid="raze-confirm" role="alertdialog" aria-label={`Raze ${city.name}?`}><div className="m-raze-ask">
                <p className="m-raze-q"><b>Raze {city.name}?</b> {razePop <= 1 ? 'It is destroyed at the end of this turn.' : `It loses 1 population a turn and is destroyed in ${razeLeft}.`}</p>
                {(razeLoss.length > 0 || !noGold) && <p className="m-raze-loses">{razeLoss.length > 0 && `It also destroys: ${razeLoss.join('; ')}.`}{razeLoss.length > 0 && !noGold && ' '}{!noGold && `+${razePop * goldPerPop} Gold in all.`}</p>}
                <div className="m-raze-buttons">
                  <button type="button" className="m-btn grow" data-testid="raze-keep" autoFocus onClick={keep}>Keep it</button>
                  <button type="button" className="m-btn grow danger" data-testid="raze-confirm-go" disabled={done}
                    onClick={() => { editOrders((list) => withCityDisposition(list, city.id, 'Raze'), 'commit'); setRazeAsk(false); feel.commit(); }}>Raze {city.name}</button>
                </div>
              </div></li>
            ) : <>
              <Row
                testId={disp === 'Pending' ? 'disposition-annex' : 'outpost-annex'}
                art={<Emblem><Icon name="city" size={18} /></Emblem>}
                line={<b>Annex {city.name}</b>}
                sub={d.annex_remaining_production ? `Becomes a full city after resistance ends · needs ${d.annex_remaining_production} Production for Pattern` : 'Becomes a full city after resistance ends.'}
                onClick={done ? undefined : () => { editOrders((list) => withCityDisposition(list, city.id, 'Annex'), 'commit'); feel.commit(); }}
                end={<Chev />}
              />
              {disp === 'Pending' && canOccupy && (
                <Row
                  testId="disposition-occupy"
                  art={<Emblem><Icon name="fortify" size={18} /></Emblem>}
                  line={<b>Occupy as outpost</b>}
                  sub="No upkeep. Your military unit keeps roads and deposits active here."
                  onClick={done ? undefined : () => { editOrders((list) => withCityDisposition(list, city.id, 'Occupy'), 'commit'); feel.commit(); }}
                  end={<Chev />}
                />
              )}
              <li data-testid={disp === 'Pending' ? 'disposition-raze' : 'outpost-raze'}>
                <button type="button" ref={razeButton.ref} className="m-row" disabled={done || dispRazeBlocked} onClick={() => { setRazeAsk(true); feel.select(); }}>
                  <span className="m-row-art m-emblem"><Icon name="ui-alert" size={18} /></span>
                  <span className="m-row-text">
                    <span className="m-row-line"><b>Raze {city.name}</b></span>
                    <small>{dispRazeBlocked ? (d.raze_blocker ?? 'An original capital cannot be razed') : `Gone in ${razeLeft}${noGold ? '' : ` · +${goldPerPop} Gold a turn`}`}</small>
                  </span>
                  {!dispRazeBlocked && <Chev />}
                </button>
              </li>
            </>}
          </ul>
        </>}

        {isSeat && (() => {
          const province = provinceForSeat(view, city.id);
          const currentProgramme = province?.programme ?? 'Develop';
          const programme = effectiveProvinceProgramme(city.id, view, orders);
          const members = (province?.members ?? [])
            .map((id) => view.cities.find((c) => c.id === id))
            .filter((c): c is CityView => Boolean(c));
          const patternNames = (province?.pattern ?? []).map((b) => itemName({ kind: 'Building', building: b }, faction));
          const remaining = province?.remaining_pattern_production ?? 0;
          const eta = province?.estimated_turns;
          return <section data-testid="province-seat-card" aria-label={`Provincial Seat ${city.name}`}>
            <h3 className="m-sec">Provincial Seat</h3>
            {!standingSeat && <p className="m-hint">Provincial Seat starts when you end the turn.</p>}
            <div className="m-seg" role="radiogroup" aria-label="Standing programme" data-testid="province-programme-picker" data-advisor-target="provinceProgramme">
              {PROVINCE_PROGRAMMES.map((p) => (
                <button
                  key={p}
                  type="button"
                  role="radio"
                  aria-checked={programme === p}
                  className={programme === p ? 'on' : ''}
                  data-testid={`province-programme-${p.toLowerCase()}`}
                  disabled={done || !standingSeat}
                  onClick={() => { editOrders((list) => withProvinceProgramme(list, city.id, p, currentProgramme), 'commit'); feel.select(); }}
                >
                  <b>{p}</b>
                </button>
              ))}
            </div>
            <p className="m-hint" data-testid="province-programme-summary">{programmeSummary(programme, faction)}</p>
            <ul className="m-rows">
              {province && (
                <Row
                  testId="province-pattern"
                  art={<Emblem><Icon name="city" size={18} /></Emblem>}
                  line={<b>{patternNames.length ? `Pattern: ${patternNames.join(', ')}` : 'Pattern: no buildings yet'}</b>}
                  sub={remaining <= 0 ? 'Pattern complete' : `${remaining} Production left${eta != null ? ` · ~${eta} turn${eta === 1 ? '' : 's'}` : ''}`}
                />
              )}
              {members.map((m) => {
                const manual = effectiveProvinceOverride(m, orders);
                return (
                  <Row
                    key={m.id}
                    testId={`province-member-${m.id}`}
                    art={<Emblem><Icon name="city" size={18} /></Emblem>}
                    line={<><b>{m.name}</b>{manual ? ' · Manual' : ''}</>}
                    sub={manual ? 'Managed manually' : `Managed by ${city.name}`}
                    onClick={() => { onClose(); useGame.getState().select({ kind: 'city', id: m.id }, true); feel.select(); }}
                    end={<Chev />}
                  />
                );
              })}
              {!done && (
                <Row
                  testId="province-retire-seat"
                  art={<Emblem><Icon name="ui-cross" size={16} /></Emblem>}
                  line={<b>{standingSeat ? 'Retire Seat' : 'Undo Seat'}</b>}
                  sub={standingSeat ? 'At turn end, another nearby Seat can take over.' : 'Cancel establishing this Provincial Seat'}
                  onClick={() => { editOrders((list) => withProvinceSeat(list, city.id, false, standingSeat), 'commit'); feel.select(); }}
                />
              )}
            </ul>
          </section>;
        })()}

        {seatId !== null && (() => {
          const seatCity = view.cities.find((c) => c.id === seatId);
          const province = provinceForSeat(view, seatId);
          const programme = effectiveProvinceProgramme(seatId, view, orders);
          const standingManual = Boolean(d.province_manual_override);
          const manual = effectiveProvinceOverride(city, orders);
          const seatName = seatCity?.name ?? province?.name ?? 'Provincial Seat';
          return <section data-testid="city-province-card" aria-label={`Province of ${seatName}`}>
            <h3 className="m-sec">Province</h3>
            <ul className="m-rows">
              <Row
                testId="province-jump-seat"
                art={<Emblem><Icon name="city" size={18} /></Emblem>}
                line={<><b>{seatName}</b> · {programme}</>}
                sub={manual ? 'Manual override on' : `Managed by ${seatName}`}
                onClick={seatCity ? () => { onClose(); useGame.getState().select({ kind: 'city', id: seatCity.id }, true); feel.select(); } : undefined}
                end={seatCity ? <Chev /> : undefined}
              />
              <li>
                <button
                  type="button"
                  className="m-row m-switch-row"
                  role="switch"
                  data-testid="province-override-toggle"
                  data-advisor-target="provinceOverride"
                  aria-checked={manual}
                  disabled={done}
                  onClick={() => {
                    editOrders((list) => {
                      const nextManual = !manual;
                      let next = withProvinceOverride(list, city.id, nextManual, standingManual);
                      if (!nextManual && storedCityAutomationFocus(city.id, view, next)) {
                        next = d.build_automation
                          ? setCityAutomation(next, city.id, null)
                          : next.filter((o) => !(o.type === 'SetCityAutomation' && o.city === city.id));
                      }
                      return next;
                    }, 'commit');
                    feel.select();
                  }}
                >
                  <span className="m-row-art m-emblem"><YieldIcon k="production" size={18} /></span>
                  <span className="m-row-text">
                    <span className="m-row-line"><b>Manage city manually</b></span>
                    <small>{manual ? 'You choose builds here; tap to return to province' : `${seatName} schedules local builds; tap to take control`}</small>
                  </span>
                  <span className={`m-switch${manual ? ' on' : ''}`} aria-hidden="true" />
                </button>
              </li>
              {canMakeSeat && !done && (
                <Row
                  testId="province-make-seat"
                  art={<Emblem><Icon name="city" size={18} /></Emblem>}
                  line={<b>{standingSeat ? 'Restore Provincial Seat' : 'Make Provincial Seat'}</b>}
                  sub={standingSeat ? 'Cancel retiring this Provincial Seat' : 'Manage nearby annexed cities with a standing programme'}
                  onClick={() => { editOrders((list) => withProvinceSeat(list, city.id, true, standingSeat), 'commit'); feel.select(); }}
                  end={<Chev />}
                />
              )}
            </ul>
          </section>;
        })()}

        {seatId === null && canMakeSeat && !done && (
          <section data-testid="province-make-seat-card" aria-label="Establish Provincial Seat">
            <h3 className="m-sec">Province</h3>
            <ul className="m-rows">
              <Row
                testId="province-make-seat"
                art={<Emblem><Icon name="city" size={18} /></Emblem>}
                line={<b>{standingSeat ? 'Restore Provincial Seat' : 'Make Provincial Seat'}</b>}
                sub={standingSeat ? 'Cancel retiring this Provincial Seat' : 'Manage nearby annexed cities with a standing programme'}
                onClick={() => { editOrders((list) => withProvinceSeat(list, city.id, true, standingSeat), 'commit'); feel.select(); }}
                end={<Chev />}
              />
            </ul>
          </section>
        )}

        {!unannexed && <>
        <h3 className="m-sec">Production</h3>
        <ul className="m-rows" data-testid="city-page-production">
          {occupied && <Row testId="city-occupied" tone="alarm" art={<Emblem tone="alarm"><Icon name="mark-lock" size={18} /></Emblem>} line={<b>Occupied</b>} sub={occupied} />}
          {refused && <Row testId="production-refused" tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line={<b>Build refused</b>} sub={`${refusalLine(refused)} Choose another build.`} />}
          {refusedRows(otherRefused, 'other')}
          {now.item ? <li data-testid="city-page-now"><div className="m-row">
            <ItemPicture item={now.item} faction={faction} size={40} className="m-row-art" />
            <span className="m-row-text"><span className="m-row-line"><b>{now.name}</b></span><small>{now.level ? `${now.level} · ` : now.cost !== null ? `${now.stored} of ${now.cost} · ` : ''}{keepTogether(now.status)}{now.mission && !now.then && ` · ${now.mission}`}</small></span>
            {now.cost !== null && meter(now.stored, now.cost, now.underAttack ? 'var(--muted)' : 'var(--y-production)')}
            {!done && <button type="button" className="m-x m-qx" aria-label={`Stop building ${now.name}`} onClick={act.stop}><Icon name="ui-cross" size={12} /></button>}
          </div></li>
            : !occupied && <Row art={<Emblem><Icon name="city" size={18} /></Emblem>} line={now.choose ? <b>Choose what {city.name} builds</b> : <b>{now.provinceSeatName ? `${now.provinceSeatName} picks at turn end` : automated ? 'Automate picks at turn end' : 'Nothing to build'}</b>} sub={now.choose ? 'Pick from the builds below' : undefined} />}
          {now.then && <Row testId="queue-mission" art={<ItemPicture item={now.then.next} faction={faction} size={40} className="m-row-art" />} line={<b>{itemLabel(view, city, now.then.next)}</b>} sub={`For “${now.then.name}”${now.rows.length ? ', before your queue' : ''}`} />}
          {now.rows.map((r) => <li key={r.key} data-testid="city-page-queue-row"><div className="m-row">
            <ItemPicture item={r.item} faction={faction} size={40} className="m-row-art" />
            <span className="m-row-text"><span className="m-row-line">{r.index + 1}. <b>{r.name}</b></span>{r.note && <small>{keepTogether(r.note)}</small>}</span>
            {!done && <button type="button" className="m-x m-qx" aria-label={`Move ${r.name} up`} onClick={() => act.moveUp(r.index)}><LineIcon name="up" size={16} /></button>}
            {!done && <button type="button" className="m-x m-qx" aria-label={`Remove ${r.name} from queue`} onClick={() => act.remove(r.index)}><Icon name="ui-cross" size={12} /></button>}
          </div></li>)}
          {now.setAside && <Row testId="city-set-aside" art={<Emblem><Icon name="ui-check" size={18} /></Emblem>} line={<><b>{now.setAside.name}</b> keeps {now.setAside.progress} {faction === 'Egypt' ? 'Food' : 'Production'}</>}
            sub="Kept for when you build it again" />}
          {now.banked.length > 0 && <Row testId="city-banked" art={<Emblem><YieldIcon k="production" size={18} /></Emblem>} line={<b>Kept for later</b>}
            sub={now.banked.map((b) => `${b.name}: ${b.progress}${b.cost === null ? '' : ` of ${b.cost}`} kept${b.why ? ` (${b.why.charAt(0).toLowerCase()}${b.why.slice(1)})` : ''}`).join(' · ')} />}
          {d.wonder_lost && !now.item && act.queue.length > 0 && <Row art={<Emblem><Icon name="ui-alert" size={18} /></Emblem>} line={<><b>{itemName({ kind: 'Building', building: d.wonder_lost.building }, faction)}</b> lost to {withThe(empireIfMet(view, d.wonder_lost.winner))}</>}
            sub={`Resume ${itemLabel(view, city, act.queue[0]!)}`} onClick={done ? undefined : act.resume} />}
          {growOption && <Row advisor="egyptGrow" testId="egypt-grow-instead" art={<ItemPicture item={growOption.item} faction={faction} size={40} className="m-row-art" />} line={<b>Grow instead</b>}
            sub={`Surplus Food goes into the ${act.producing ? itemName(act.producing, faction) : 'build'} now`} onClick={done ? undefined : () => act.build(growOption.item)} end={<Chev />} />}
          {!occupied && !provinceMember && <li data-testid="city-automate"><button type="button" className="m-row m-switch-row" role="switch" data-advisor-target="automate" aria-checked={automated} disabled={done}
            onClick={() => { act.automate(!automated); feel.select(); }}>
            <span className="m-row-art m-emblem"><YieldIcon k="production" size={18} /></span>
            <span className="m-row-text"><span className="m-row-line"><b>Automate</b></span><small>{automated ? 'Your queue first, then builds that grow your economy' : 'Picks builds that grow your economy when the queue is empty'}</small></span>
            <span className={`m-switch${automated ? ' on' : ''}`} aria-hidden="true" />
          </button></li>}
        </ul>
        </>}

        {!noGold && !unannexed && <>
          <h3 className="m-sec">Gold</h3>
          <ul className="m-rows" data-testid="city-page-gold">
            {buying && <Row testId="pending-purchase" art={<ItemPicture item={buying.item} faction={faction} size={40} className="m-row-art" />} line={<>Buying <b>{itemLabel(view, city, buying.item)}</b></>}
              sub={`Arrives at turn end${buyingPrice ? ` · ${buyingPrice} Gold` : ''} · tap to cancel`} onClick={done ? undefined : () => act.cancelBuy(buying.item)} />}
            {occupied ? <Row art={<Emblem><YieldIcon k="gold" size={20} /></Emblem>} line={<><b>{gold}</b> Gold to spend</>} sub="One purchase per city each turn" />
              : tile.queued
              ? <Row testId="city-buy-tile" advisor="buyTile" art={<Emblem><Icon name="ui-check" size={18} /></Emblem>} line={<>Buying <b>{tile.queued.what}</b></>} sub={`${tile.queued.price} Gold at turn end · tap to cancel`}
                onClick={done ? undefined : () => useGame.getState().editOrders((o) => toggleBuyTile(o, city.id, tile.queued!.tile))} />
              : <li data-testid="city-buy-tile"><button type="button" className="m-row" data-advisor-target="buyTile" disabled={done || !!tile.reason} onClick={() => { onClose(); act.buyTile(); }}>
                <span className="m-row-art m-emblem"><YieldIcon k="gold" size={18} /></span>
                <span className="m-row-text"><span className="m-row-line"><b>Buy a tile</b></span><small>{tile.reason ? `${tile.reason} · ${gold} Gold to spend` : `From ${tile.cheapest} Gold (you have ${gold}) · pick it on the map`}</small></span>
                {!tile.reason && <Chev />}
              </button></li>}
            {saving && <Row testId="saving-warning" art={<Emblem><Icon name={MISSION_ICON} size={18} /></Emblem>} line={saving} />}
            {refusedRows(goldRefused, 'gold')}
          </ul>
        </>}

        <h3 className="m-sec">Growth and defence</h3>
        <ul className="m-rows" data-testid="city-page-city">
          {!unannexed && growth && <li><Tip as="div" className="m-row" content={growth.state === 'growing' ? `Grows at ${d.growth_threshold} Food; ${d.food_stored} stored. Each growth claims one more tile.` : razing ? `Growth is paused while ${city.name} is being razed.` : foodTaken ? foodTaken.why : 'A city grows when it has Food left after its people eat.'}>
            <span className="m-row-art m-emblem"><LineIcon name="grow" size={20} /></span>
            <span className="m-row-text"><span className="m-row-line"><b>{growth.state === 'growing' && growth.turns !== null ? `Grows to ${city.population + 1} in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}` : growth.state === 'starving' ? 'Starving' : growth.state === 'resisting' ? 'Not growing while it resists' : razing ? 'Paused' : foodTaken ? foodTaken.word : growth.state === 'shortage' ? 'Short of Food' : 'Not growing'}</b></span>
              <small>{growth.state === 'starving' && growth.turns !== null ? `Loses 1 population in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}` : claim ? `Next tile ${claim.place}` : `${d.food_stored} of ${d.growth_threshold} Food`}</small></span>
            {meter(d.food_stored, d.growth_threshold, growth.state === 'starving' ? 'var(--bad)' : 'var(--y-food)')}
          </Tip></li>}
          {d.resistance > 0 && <Row tone="alarm" art={<Emblem tone="alarm"><Icon name="mark-lock" size={18} /></Emblem>} line={<b>Resisting</b>} sub={`${d.resistance} turn${d.resistance === 1 ? '' : 's'} left: no Food, Production or growth`} />}
          <li data-testid="city-defence"><Tip as="div" className="m-row" content={cityDefenceTip(city, faction)}>
            <span className="m-row-art m-emblem"><Icon name="building-walls" size={20} /></span>
            {/* The bar in front is the title; health moves to the line under it, so 320 px never breaks after a dot. */}
            <span className="m-row-text">{(city.walls_max_hp ?? 0) > 0
              ? <><span className="m-row-line" data-testid="city-defence-line">{wallsName} <b>{city.walls_hp ?? 0}</b></span>
                <small>Health {city.hp} · Strength {city.strength}{heal ? ` · ${heal.text}` : ''}</small></>
              : <><span className="m-row-line" data-testid="city-defence-line">Health <b>{city.hp}</b></span>
                <small>Strength {city.strength}{heal ? ` · ${heal.text}` : ''}</small></>}</span>
            {(city.walls_max_hp ?? 0) > 0 ? meter(city.walls_hp ?? 0, city.walls_max_hp ?? 0, WALLS_STONE) : meter(city.hp, city.max_hp, 'var(--good)')}
          </Tip></li>
          {bounty !== null && <Row testId="city-bounty" tone={danger ? 'alarm' : undefined} art={<Emblem tone={danger ? 'alarm' : undefined}><YieldIcon k="gold" size={18} /></Emblem>} line={<>A captor takes about <b>{bounty.toLocaleString('en-US')}</b> Gold</>}
            sub={city.is_capital ? 'Doubled: it is your capital' : 'Its share of your treasury'} />}
          <Row art={<Emblem><Icon name="city" size={18} /></Emblem>} line={<><b>{counts.worked}</b> tiles worked · {counts.owned} owned</>} sub="Works every tile it owns" />
          {fire && <Row art={<Emblem><Icon name="mark-autofire" size={18} /></Emblem>} line={fire.text} />}
          {exposed && <li><Tip as="div" className="m-row alarm" content={BOMBARD_RULE}><span className="m-row-art m-emblem alarm"><Icon name="ui-alert" size={18} /></span><span className="m-row-text"><span className="m-row-line">{exposed}</span></span></Tip></li>}
          {mark && <Row art={<Emblem><Icon name="capital" size={18} /></Emblem>} line={<b>Original capital</b>} sub={capitalLine(view, mark)} />}
          {cityMissionLines(view, city.id, orders).map(({ text, slot }) => <Row key={text} testId="city-mission" art={<Emblem><Icon name={MISSION_ICON} size={18} /></Emblem>} line={text}
            onClick={slot ? () => { onClose(); openMissions({ slot }); feel.select(); } : undefined} end={slot ? <Chev /> : undefined} />)}
          {goalCitiesAt(view, city.id).map((g) => <Row key={g.kind} testId={`city-goal-${g.kind}`} art={<Emblem><Icon name={GOAL_CITY_ICON[g.kind]} size={18} /></Emblem>} line={goalCityLine(view, g)} />)}
          {now.tomb && <Row testId="city-tomb-work" art={<Emblem><Icon name="goal-royal-tomb" size={18} /></Emblem>} line={<b>Royal Tomb</b>} sub={tombCityNote(growth?.state === 'growing', buildTurns === 1)} />}
          {fall && <Row art={<Emblem><Icon name="capital" size={18} /></Emblem>} line={fall} />}
          {offer && <Row testId="city-buy-owner" art={<Emblem><YieldIcon k="gold" size={18} /></Emblem>} line={<>{empireOfPlayer(view, offer.buyer)} can buy it for <b>{offer.price.toLocaleString('en-US')}</b> Gold</>}
            sub="Units in or next to it and Walls raise the price" />}
          {city.greece_captive_at_risk && <Row tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line="If a rival takes it, they get a free technology" />}
          {based.map((a) => <Row key={a.id} art={<ItemPicture item={{ kind: 'Unit', unit: a.kind }} faction={faction} size={40} className="m-row-art" />} line={<b>{itemName({ kind: 'Unit', unit: a.kind }, faction)}</b>} sub={`In the hangar · health ${a.hp}`}
            onClick={() => useGame.getState().select({ kind: 'air', id: a.id }, true)} end={<Chev />} />)}
          {wonders.map((w) => <li key={`${w.hex.q},${w.hex.r}`}><div className="m-row">
            <img className="m-row-art" src={wonderArt(w.wonder, 'b', 128)} alt="" width={40} height={40} />
            <span className="m-row-text"><span className="m-row-line"><b>{WONDER_INFO[w.wonder].name}</b></span><small>+{WONDER_PERCENT}% {wonderYieldWord(w.wonder)}{w.amount ? ` (+${w.amount})` : ''}</small></span>
          </div></li>)}
        </ul>
        <h3 className="m-sec">Built</h3>
        {d.buildings.length ? <ul className="m-chips m-city-buildings" data-testid="city-buildings">
          {d.buildings.map((b) => {
            const off = idle.find((x) => x.building === b);
            return <li key={b}><span className={`m-chip${off ? ' off' : ''}`}>{itemName({ kind: 'Building', building: b }, faction)}{off ? ` · idle, no ${off.resource}` : ''}</span></li>;
          })}
        </ul> : <p className="m-empty">Nothing yet</p>}
        <button type="button" className="m-link m-city-compare" data-testid="city-page-compare" onClick={() => { onClose(); useGame.getState().set({ citiesOpen: true }); feel.select(); }}>
          Cities<span aria-hidden="true"> ›</span></button>

        {groups.map((g) => groupView(g, <>{g.key === 'wonder' && wonderExtra}{g.key === yamHome && yamRow}</>))}
        {!yamHome && yamRow && <ul className="m-rows">{yamRow}</ul>}



        {raze !== 'no' && !unannexed && <>
          <ul className="m-rows m-city-raze" data-testid="city-raze">
            {raze === 'capital'
              ? <Row testId="city-raze-never" art={<Emblem><Icon name="capital" size={18} /></Emblem>} line={<b>Can't be razed</b>}
                sub="An original capital is never razed or burnt." />
              : step === 'on' ? <li data-testid="city-raze-row"><div className="m-row alarm">
                <span className="m-row-art m-emblem alarm"><Icon name="ui-alert" size={18} /></span>
                <span className="m-row-text"><span className="m-row-line"><b>Being razed</b></span><small>{razeLeft} left · growth paused{noGold ? '' : ` · +${goldPerPop} Gold a turn`}</small></span>
                <button type="button" className="m-btn" data-testid="raze-stop" disabled={done} onClick={() => { editOrders((list) => withRaze(list, city.id, false), 'commit'); feel.commit(); }}>Stop</button>
              </div></li>
              : step === 'starting' ? <Row testId="city-raze-row" tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line={<b>Razing starts this turn</b>}
                sub={`Loses 1 population a turn, ${razeLeft} left · tap to undo`} onClick={() => editOrders((list) => withoutRaze(list, city.id))} />
              : step === 'stopping' ? <Row testId="city-raze-row" art={<Emblem><Icon name="ui-check" size={18} /></Emblem>} line={<b>Razing stops this turn</b>}
                sub={`Keeps its ${city.population} population · tap to undo`} onClick={() => editOrders((list) => withoutRaze(list, city.id))} />
              : razeAsk ? <li data-testid="raze-confirm" role="group" aria-label={`Raze ${city.name}?`}><div className="m-raze-ask">
                <p className="m-raze-q"><b>Raze {city.name}?</b> {razePop <= 1 ? 'It is destroyed at the end of this turn.' : `It loses 1 population a turn and is destroyed in ${razeLeft}.`}</p>
                {(razeLoss.length > 0 || !noGold) && <p className="m-raze-loses">{razeLoss.length > 0 && `It also destroys: ${razeLoss.join('; ')}.`}{razeLoss.length > 0 && !noGold && ' '}{!noGold && `+${razePop * goldPerPop} Gold in all.`}</p>}
                <div className="m-raze-buttons">
                  <button type="button" className="m-btn grow" data-testid="raze-keep" autoFocus onClick={keep}>Keep it</button>
                  <button type="button" className="m-btn grow danger" data-testid="raze-confirm-go" disabled={done}
                    onClick={() => { editOrders((list) => withRaze(list, city.id, true), 'commit'); setRazeAsk(false); feel.commit(); }}>Raze {city.name}</button>
                </div>
              </div></li>
              : <li data-testid="city-raze-row"><button type="button" ref={razeButton.ref} className="m-row" disabled={done || !!d.raze_blocker} onClick={() => { setRazeAsk(true); feel.select(); }}>
                <span className="m-row-art m-emblem"><Icon name="ui-alert" size={18} /></span>
                <span className="m-row-text"><span className="m-row-line"><b>Raze {city.name}</b></span>
                  <small>{d.raze_blocker ?? `Gone in ${razeLeft}${noGold ? '' : ` · +${goldPerPop} Gold a turn`}`}</small></span>
                {!d.raze_blocker && <Chev />}
              </button></li>}
            {refusedRows(razeRefused, 'raze')}
          </ul>
        </>}
      </div>
    </section>
  </>;
}
