// The city page (docs/design/phone-native/02-spec.md, section 8, City page): everything the tray leaves out, as 52 px
// rows in the sheet's language. What it makes and its queue, Automate, Gold to spend and Buy a tile, every build by
// kind, then the city itself: growth, defence, tiles, buildings, wonders and whatever its people or its situation add.
// A build row opens the build's detail in the tray. What the page does not carry yet (Raze, a building's where-to-build
// list, the upgrade chains) is one row away, on the older city sheet.
import { useMemo, useState, type ReactNode } from 'react';
import { cityAutomationFocus } from '../../automation';
import { BOMBARD_RULE, cityExposedLine } from '../../bombard';
import { capitalFallLine } from '../../buyCity';
import { capitalLine, capitalMark } from '../../capitalMark';
import { claimSummary, growthProgress, territoryCounts } from '../../cityProgress';
import { tileBuyState } from '../../cityTileBuy';
import { CAPTURE_RESISTANCE_TURNS, isGrow, isNoGoldPlayer, itemName } from '../../data';
import { empireOfPlayer } from '../../empires';
import { feel } from '../../feel';
import { CITY_HEAL_RULE, cityFireStatus, cityHealStatus, cityStrengthRule, wallsBarRule } from '../../format';
import { GOAL_CITY_ICON, TOMB_CITY_NOTE, goalCitiesAt, goalCityLine } from '../../goalCities';
import { errorsWhere, isProductionOrder, refusalLine, toggleBuyTile } from '../../orders';
import { useGame } from '../../store';
import type { CityView, Order, PlayerView } from '../../types';
import { Icon, Tip, YieldIcon } from '../../ui/index';
import { purchasePreviews } from '../../ui/productionPurchases';
import { cityOccupiedLine } from '../../ui/forecastWarnings';
import { WONDER_INFO, WONDER_PERCENT, cityWonders, wonderArt, wonderYieldWord } from '../../wonders';
import { LineIcon } from '../kit/lineIcons';
import { LegacyCityPanel } from '../legacy';
import { buildCards, cityNow, KIND_WORD, itemLabel, type BuildCard, type CardKind } from '../trays/cityCards';
import { CityStats, ItemPicture } from '../trays/CityTray';
import type { CityOrders } from '../trays/useCityOrders';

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
  const [legacy, setLegacy] = useState(false);
  const purchases = useMemo(() => purchasePreviews(client, city, view, orders, errors), [client, city, view, orders, errors]);
  if (legacy) return <LegacyCityPanel city={city} view={view} onClose={() => setLegacy(false)} />;

  const d = city.detail!;
  const owner = view.players.find((p) => p.id === city.owner);
  const faction = owner?.faction;
  const done = view.finished;
  const noGold = isNoGoldPlayer(view);
  const automated = !!cityAutomationFocus(city.id, view, orders);
  const now = cityNow({ view, city, orders }, automated);
  const occupied = cityOccupiedLine(view, city);
  const cards = occupied ? [] : buildCards({ view, city, orders }, null);
  const refused = errorsWhere(orders, errors, (o) => isProductionOrder(o, city.id))[0];
  const buying = orders.find((o): o is Extract<Order, { type: 'BuyItem' }> => o.type === 'BuyItem' && o.city === city.id);
  const buyingPrice = buying ? [...purchases.options.values()].find((p) => p.selected)?.cost ?? null : null;
  const tile = tileBuyState(city, view, orders, errors);
  const growth = growthProgress(city);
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
  const growOption = egyptBuilding ? d.options.find((o) => isGrow(o.item)) : undefined;
  const byKind = new Map<CardKind, BuildCard[]>();
  for (const c of cards) byKind.set(c.kind, [...(byKind.get(c.kind) ?? []), c]);
  const meter = (value: number, max: number, color: string) => <span className="m-meter m-row-meter" role="img" aria-label={`${value} of ${max}`}><i style={{ width: `${Math.min(100, Math.round((100 * value) / Math.max(1, max)))}%`, background: color }} /></span>;
  const kicker = `${city.is_capital ? 'Your capital' : 'Your city'} · ${city.population} population`;

  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-city-page" role="dialog" aria-label={city.name} data-testid="city-page" data-game-overlay="">
      <header className="m-unit-head">
        <span className="m-unit-who">
          <h2>{city.name}</h2>
          <span className="m-mut">{kicker}</span>
        </span>
        <button type="button" className="m-x" aria-label={`Close ${city.name}`} data-testid="city-page-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        <div className="m-cstats big" data-testid="city-page-yields"><CityStats city={city} view={view} big /></div>

        <h3 className="m-sec">Production</h3>
        <ul className="m-rows" data-testid="city-page-production">
          {occupied && <Row testId="city-occupied" tone="alarm" art={<Emblem tone="alarm"><Icon name="mark-lock" size={18} /></Emblem>} line={<b>Occupied</b>} sub={occupied} />}
          {refused && <Row testId="production-refused" tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line={<b>Build refused</b>} sub={`${refusalLine(refused)} Choose another build.`} />}
          {now.item ? <li data-testid="city-page-now"><div className="m-row">
            <ItemPicture item={now.item} faction={faction} size={40} className="m-row-art" />
            <span className="m-row-text"><span className="m-row-line"><b>{now.name}</b></span><small>{now.cost !== null ? `${now.stored} of ${now.cost} · ` : ''}{now.status}</small></span>
            {now.cost !== null && meter(now.stored, now.cost, 'var(--y-production)')}
            {!done && <button type="button" className="m-x m-qx" aria-label={`Stop building ${now.name}`} onClick={act.stop}><Icon name="ui-cross" size={12} /></button>}
          </div></li>
            : !occupied && <Row art={<Emblem><Icon name="city" size={18} /></Emblem>} line={now.choose ? <b>Choose what {city.name} builds</b> : <b>{automated ? 'Automate picks at turn end' : 'Nothing to build'}</b>} sub={now.choose ? 'Pick from the builds below' : undefined} />}
          {now.rows.map((r) => <li key={r.key} data-testid="city-page-queue-row"><div className="m-row">
            <ItemPicture item={r.item} faction={faction} size={40} className="m-row-art" />
            <span className="m-row-text"><span className="m-row-line">{r.index + 1}. <b>{r.name}</b></span>{r.note && <small>{r.note}</small>}</span>
            {!done && <button type="button" className="m-x m-qx" aria-label={`Move ${r.name} up`} onClick={() => act.moveUp(r.index)}><LineIcon name="up" size={16} /></button>}
            {!done && <button type="button" className="m-x m-qx" aria-label={`Remove ${r.name} from queue`} onClick={() => act.remove(r.index)}><Icon name="ui-cross" size={12} /></button>}
          </div></li>)}
          {d.wonder_lost && !now.item && act.queue.length > 0 && <Row art={<Emblem><Icon name="ui-alert" size={18} /></Emblem>} line={<><b>{itemName({ kind: 'Building', building: d.wonder_lost.building }, faction)}</b> lost to {empireOfPlayer(view, d.wonder_lost.winner)}</>}
            sub={`Resume ${itemLabel(view, city, act.queue[0]!)}`} onClick={done ? undefined : act.resume} />}
          {growOption && <Row advisor="egyptGrow" testId="egypt-grow-instead" art={<ItemPicture item={growOption.item} faction={faction} size={40} className="m-row-art" />} line={<b>Grow instead</b>}
            sub={`Surplus Food goes into the ${act.producing ? itemName(act.producing, faction) : 'build'} now`} onClick={done ? undefined : () => act.build(growOption.item)} end={<Chev />} />}
          {!occupied && <li data-testid="city-automate"><button type="button" className="m-row" data-advisor-target="automate" aria-pressed={automated} disabled={done}
            onClick={() => { act.automate(!automated); feel.select(); }}>
            <span className="m-row-art m-emblem"><YieldIcon k="production" size={18} /></span>
            <span className="m-row-text"><span className="m-row-line"><b>Automate</b></span><small>{automated ? 'Your queue first, then economic builds' : 'Picks economic builds when the queue is empty'}</small></span>
            <span className={`m-switch${automated ? ' on' : ''}`} aria-hidden="true"><i /></span>
          </button></li>}
        </ul>

        {!noGold && <>
          <h3 className="m-sec">Gold</h3>
          <ul className="m-rows" data-testid="city-page-gold">
            <Row art={<Emblem><YieldIcon k="gold" size={20} /></Emblem>} line={<><b>{purchases.gold.toLocaleString('en-US')}</b> Gold to spend</>} sub={`One purchase a city each turn`} />
            {buying && <Row testId="pending-purchase" art={<ItemPicture item={buying.item} faction={faction} size={40} className="m-row-art" />} line={<>Buying <b>{itemLabel(view, city, buying.item)}</b></>}
              sub={`Arrives at turn end${buyingPrice ? ` · ${buyingPrice} Gold` : ''} · tap to cancel`} onClick={done ? undefined : () => act.cancelBuy(buying.item)} />}
            {!occupied && (tile.queued
              ? <Row testId="city-buy-tile" advisor="buyTile" art={<Emblem><Icon name="ui-check" size={18} /></Emblem>} line={<>Buying <b>{tile.queued.what}</b></>} sub={`${tile.queued.price} Gold at turn end · tap to cancel`}
                onClick={done ? undefined : () => useGame.getState().editOrders((o) => toggleBuyTile(o, city.id, tile.queued!.tile))} />
              : <li data-testid="city-buy-tile"><button type="button" className="m-row" data-advisor-target="buyTile" disabled={done || !!tile.reason} onClick={() => { onClose(); act.buyTile(); }}>
                <span className="m-row-art m-emblem"><YieldIcon k="gold" size={18} /></span>
                <span className="m-row-text"><span className="m-row-line"><b>Buy a tile</b></span><small>{tile.reason ?? `From ${tile.cheapest} Gold · pick it on the map`}</small></span>
                {!tile.reason && <Chev />}
              </button></li>)}
          </ul>
        </>}

        {[...byKind.entries()].map(([kind, list]) => <section key={kind} aria-label={KIND_WORD[kind]}>
          <h3 className="m-sec">{KIND_WORD[kind]}</h3>
          <ul className="m-rows" data-testid={`city-page-builds-${kind}`}>
            {list.map((c) => <li key={c.key}><button type="button" className={`m-row${c.state === 'notyet' ? ' quiet' : ''}`} data-advisor-build="" data-item={c.key} data-unavailable={c.state === 'notyet' || undefined}
              onClick={() => { onDetail(c.key); feel.select(); }}>
              <ItemPicture item={c.item} faction={faction} size={40} className="m-row-art" />
              <span className="m-row-text"><span className="m-row-line"><b>{c.name}</b>{c.state === 'active' ? ' · building' : c.queued ? ' · queued' : ''}</span>
                <small>{c.state === 'notyet' ? `Not yet · ${c.why}` : c.state === 'blocked' ? c.why
                  : c.rate ?? <span className="m-figs"><YieldIcon k={c.costUnit === 'Food' ? 'food' : 'production'} size={12} />{c.cost}<LineIcon name="turns" size={12} />{c.turns ?? '—'}{c.where ? ` · ${c.where}` : ''}</span>}</small></span>
              <Chev />
            </button></li>)}
          </ul>
        </section>)}

        <h3 className="m-sec">{city.name}</h3>
        <ul className="m-rows" data-testid="city-page-city">
          {growth && <li><Tip as="div" className="m-row" content={growth.state === 'growing' ? `Grows at ${d.growth_threshold} Food; ${d.food_stored} stored. Each growth claims one more tile.` : 'A city grows when it has Food left after its people eat.'}>
            <span className="m-row-art m-emblem"><LineIcon name="grow" size={20} /></span>
            <span className="m-row-text"><span className="m-row-line"><b>{growth.state === 'growing' && growth.turns !== null ? `Grows to ${city.population + 1} in ${growth.turns} turn${growth.turns === 1 ? '' : 's'}` : growth.state === 'starving' ? 'Starving' : growth.state === 'resisting' ? 'Not growing while it resists' : 'Not growing'}</b></span>
              <small>{claim ? `Next tile ${claim.place}` : `${d.food_stored} of ${d.growth_threshold} Food`}</small></span>
            {meter(d.food_stored, d.growth_threshold, 'var(--y-food)')}
          </Tip></li>}
          {d.resistance > 0 && <Row tone="alarm" art={<Emblem tone="alarm"><Icon name="mark-lock" size={18} /></Emblem>} line={<b>Resisting</b>} sub={`${d.resistance} turn${d.resistance === 1 ? '' : 's'} left of ${CAPTURE_RESISTANCE_TURNS}: no Food, Production or growth`} />}
          <li data-testid="city-defence"><Tip as="div" className="m-row" content={`${cityStrengthRule(city, faction, owner ? owner.era - 1 : 0)} ${(city.walls_max_hp ?? 0) > 0 ? wallsBarRule('Upgrade Walls', city) : ''} ${CITY_HEAL_RULE}`}>
            <span className="m-row-art m-emblem"><Icon name="building-walls" size={20} /></span>
            <span className="m-row-text"><span className="m-row-line">{(city.walls_max_hp ?? 0) > 0 ? <>Walls <b>{city.walls_hp ?? 0}</b> · </> : ''}Health <b>{city.hp}</b></span>
              <small>Strength {city.strength}{heal ? ` · ${heal.text}` : ''}</small></span>
            {meter(city.hp, city.max_hp, 'var(--good)')}
          </Tip></li>
          <Row art={<Emblem><Icon name="city" size={18} /></Emblem>} line={<><b>{counts.worked}</b> tiles worked · {counts.owned} owned</>} sub="It works every tile it owns within 3 tiles" />
          {fire && <Row art={<Emblem><Icon name="mark-autofire" size={18} /></Emblem>} line={fire.text} />}
          {exposed && <li><Tip as="div" className="m-row alarm" content={BOMBARD_RULE}><span className="m-row-art m-emblem alarm"><Icon name="ui-alert" size={18} /></span><span className="m-row-text"><span className="m-row-line">{exposed}</span></span></Tip></li>}
          {mark && <Row art={<Emblem><Icon name="capital" size={18} /></Emblem>} line={<b>Original capital</b>} sub={capitalLine(view, mark)} />}
          {goalCitiesAt(view, city.id).map((g) => <Row key={g.kind} testId={`city-goal-${g.kind}`} art={<Emblem><Icon name={GOAL_CITY_ICON[g.kind]} size={18} /></Emblem>} line={goalCityLine(view, g)} />)}
          {now.tomb && <Row testId="city-tomb-work" art={<Emblem><Icon name="goal-royal-tomb" size={18} /></Emblem>} line={<b>Royal Tomb</b>} sub={TOMB_CITY_NOTE} />}
          {fall && <Row art={<Emblem><Icon name="capital" size={18} /></Emblem>} line={fall} />}
          {city.greece_captive_at_risk && <Row tone="alarm" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line="If a rival takes it, they get a free technology" />}
          {based.map((a) => <Row key={a.id} art={<ItemPicture item={{ kind: 'Unit', unit: a.kind }} faction={faction} size={40} className="m-row-art" />} line={<b>{itemName({ kind: 'Unit', unit: a.kind }, faction)}</b>} sub={`In the hangar · health ${a.hp}`}
            onClick={() => useGame.getState().select({ kind: 'air', id: a.id }, true)} end={<Chev />} />)}
          {wonders.map((w) => <li key={`${w.hex.q},${w.hex.r}`}><div className="m-row">
            <img className="m-row-art" src={wonderArt(w.wonder, 'b', 128)} alt="" width={40} height={40} />
            <span className="m-row-text"><span className="m-row-line"><b>{WONDER_INFO[w.wonder].name}</b></span><small>+{WONDER_PERCENT}% {wonderYieldWord(w.wonder)}{w.amount ? ` (+${w.amount})` : ''}</small></span>
          </div></li>)}
        </ul>
        <h3 className="m-sec">Buildings</h3>
        {d.buildings.length ? <ul className="m-chips m-city-buildings" data-testid="city-buildings">
          {d.buildings.map((b) => {
            const off = idle.find((x) => x.building === b);
            return <li key={b}><span className={`m-chip${off ? ' off' : ''}`}>{itemName({ kind: 'Building', building: b }, faction)}{off ? ` · idle, no ${off.resource}` : ''}</span></li>;
          })}
        </ul> : <p className="m-empty">None yet</p>}
        <ul className="m-rows m-city-more">
          {d.captured && <Row testId="city-raze-row" art={<Emblem tone="alarm"><Icon name="ui-alert" size={18} /></Emblem>} line={<b>{city.razing ? 'Being razed' : 'Raze or keep'}</b>} sub="On the full city sheet" onClick={() => setLegacy(true)} end={<Chev />} />}
          <Row testId="city-page-legacy" art={<Emblem><Icon name="city" size={18} /></Emblem>} line={<b>Full city sheet</b>} sub="Where to build, upgrade chains, offers" onClick={() => setLegacy(true)} end={<Chev />} />
        </ul>
      </div>
    </section>
  </>;
}
