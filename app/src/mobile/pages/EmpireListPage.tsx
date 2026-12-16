// The phone's Cities and Army list (docs/design/phone-native/02-spec.md, section 13; issue 2111): the sheet the menu's
// Cities row opens. A two-way control at its head, then one 52 px row per city or unit: its picture, its name and what it
// is doing, and its numbers as icons. One quiet control steps through the sorts. A tap on a row selects that city or
// unit on the map and puts the sheet away. The numbers are the Cities overview's (citiesOverview.ts), the words the
// Army overview's (armyStatus.ts).
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Star } from '../../brand/ornaments';
import { cityRows, sortRows, type CityRow, type CitySortKey } from '../../citiesOverview';
import { isNoGoldPlayer } from '../../data';
import { feel } from '../../feel';
import { tombOnAfterOrders } from '../../goalCities';
import { useGame } from '../../store';
import type { Faction, Order, PlayerView, ProductionItem } from '../../types';
import { Icon, YieldIcon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { ItemPicture } from '../trays/CityTray';
import { cityNow } from '../trays/cityCards';
import { armyList, ARMY_SORTS, citySort, citySorts, DEFAULT_PHONE_CITY_SORT, nextArmySort, nextCitySort, sortArmy, type ArmyRow, type ArmySortKey } from './empireLists';
import './empireList.css';

const SORT_KEY = 'legatum.phone-cities-sort.v1';
function loadSort(): CitySortKey {
  try {
    const raw = localStorage.getItem(SORT_KEY);
    if (raw && citySorts(false).some((s) => s.key === raw)) return raw as CitySortKey;
  } catch { /* storage blocked: the default stands */ }
  return DEFAULT_PHONE_CITY_SORT;
}
function saveSort(key: CitySortKey) {
  try { localStorage.setItem(SORT_KEY, key); } catch { /* storage blocked */ }
}

const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

/** A city's numbers as icons: population, Food after eating, Production, Gold, Science and strength; the sorted one in ink. */
function CityFigs({ row, sort, noGold }: { row: CityRow; sort: CitySortKey; noGold: boolean }) {
  const fig = (key: CitySortKey, icon: ReactNode, value: string, word: string, bad = false) =>
    <span className={`m-lfig${sort === key ? ' on' : ''}${bad ? ' m-neg' : ''}`} data-fig={key}>{icon}{value}<span className="m-sr"> {word}</span></span>;
  return <span className="m-lfigs">
    {fig('population', <LineIcon name="grow" size={14} />, String(row.population), 'population')}
    {fig('food', <YieldIcon k="food" size={13} />, signed(row.foodNet), 'Food a turn after eating', row.foodNet < 0)}
    {fig('production', <YieldIcon k="production" size={13} />, String(row.production), 'Production')}
    {!noGold && fig('gold', <YieldIcon k="gold" size={13} />, String(row.gold), 'Gold')}
    {fig('science', <YieldIcon k="science" size={13} />, String(row.science), 'Science')}
    {fig('defence', <Icon name="fortify" size={13} />, String(row.strength), 'strength', row.hp < row.maxHp)}
  </span>;
}

/** What the city is making, short, in the city tray's own words (trays/cityCards.ts::cityNow): its name and turns,
 * "Idle" in red, or why it waits. */
function cityDoing(view: PlayerView, row: CityRow, orders: Order[]): { item: ProductionItem | null; text: string; turns: number | null; bad: boolean } {
  const city = view.cities.find((c) => c.id === row.id)!;
  const now = cityNow({ view, city, orders }, !!row.focus);
  // Egypt's Royal Tomb work stops every city: an empty one is not idle.
  if (!now.item && tombOnAfterOrders(view, orders)) return { item: null, text: 'Royal Tomb', turns: null, bad: false };
  if (!now.item) return row.focus ? { item: null, text: 'Automated', turns: null, bad: false } : { item: null, text: 'Idle', turns: null, bad: true };
  const turns = /^(\d+) turns?$/.exec(now.status);
  if (turns) return { item: now.item, text: now.name, turns: Number(turns[1]), bad: false };
  // A queued build that starts when the turn ends is not a problem; any other wait, a stall or no output is.
  const status = now.status.replace(/^Waiting: /, '');
  return { item: now.item, text: status ? `${now.name} · ${status}` : now.name, turns: null, bad: status !== 'starts at turn end' && /^(Stalled|Under attack|No output|Waiting)/.test(now.status) };
}

function CityRowView({ view, orders, row, sort, noGold, faction, onGo }: { view: PlayerView; orders: Order[]; row: CityRow; sort: CitySortKey; noGold: boolean; faction?: Faction; onGo: () => void }) {
  const doing = cityDoing(view, row, orders);
  return <li><button type="button" className="m-row m-lrow" data-testid="list-city" data-city={row.id} onClick={onGo}>
    {doing.item ? <ItemPicture item={doing.item} faction={faction} size={40} className="m-row-art" />
      : <span className={`m-row-art m-emblem${doing.bad ? ' alarm' : ''}`}><Icon name={doing.bad ? 'ui-alert' : 'city'} size={18} /></span>}
    <span className="m-row-text">
      <span className="m-row-line m-lline">
        <b className="m-lname">{row.name}</b>{row.isCapital && <span className="m-lcap" aria-label="capital"><Star size={10} /></span>}
        <span className={`m-ldoing${doing.bad ? ' m-neg' : ''}`}>{doing.text}{doing.turns !== null && <span className="m-lturns"><LineIcon name="turns" size={12} />{doing.turns}</span>}</span>
      </span>
      <small><CityFigs row={row} sort={sort} noGold={noGold} /></small>
    </span>
  </button></li>;
}

function ArmyRowView({ row, faction, onGo }: { row: ArmyRow; faction?: Faction; onGo: () => void }) {
  const idle = row.status === 'Idle';
  return <li><button type="button" className="m-row m-lrow" data-testid="list-unit" data-unit={row.id} data-air={row.air || undefined} onClick={onGo}>
    <ItemPicture item={{ kind: 'Unit', unit: row.kind }} faction={faction} size={40} className="m-row-art" />
    <span className="m-row-text">
      <span className="m-row-line m-lline">
        <b className="m-lname">{row.name}</b>{row.named && <span className="m-lnamed">{row.named}</span>}
        <span className="m-lfig on m-lhp"><span className={`m-meter${row.hp < 35 ? ' low' : row.hp < 70 ? ' mid' : ''}`} role="img" aria-label={`Health ${row.hp}`}><i style={{ width: `${row.hp}%` }} /></span>{row.hp}</span>
      </span>
      <small><span className={idle ? 'm-lidle' : undefined}>{row.status}</span>{row.where ? ` · ${row.where}` : ''}</small>
    </span>
  </button></li>;
}

export function EmpireListPage({ view, onClose }: { view: PlayerView; onClose: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]);
  const [tab, setTab] = useState<'cities' | 'army'>('cities');
  const noGold = isNoGoldPlayer(view);
  const [cityKey, setCityKey] = useState<CitySortKey>(loadSort);
  const [armyKey, setArmyKey] = useState<ArmySortKey>('idle');
  const sortKey = noGold && cityKey === 'gold' ? DEFAULT_PHONE_CITY_SORT : cityKey;
  const cities = useMemo(() => sortRows(cityRows(view, orders ?? []), citySort(sortKey)), [view, orders, sortKey]);
  const army = useMemo(() => sortArmy(armyList(view, orders ?? []), armyKey), [view, orders, armyKey]);
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [onClose]);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const tomb = tombOnAfterOrders(view, orders ?? []);
  const idleCities = tomb ? 0 : cities.filter((r) => r.idle).length;
  const idleUnits = army.filter((r) => r.status === 'Idle').length;
  const go = (sel: { kind: 'city' | 'unit' | 'air'; id: number }) => {
    onClose();
    useGame.getState().select(sel, true);
    feel.select();
  };
  const sortLabel = tab === 'cities' ? citySorts(noGold).find((s) => s.key === sortKey)!.label : ARMY_SORTS.find((s) => s.key === armyKey)!.label;
  const stepSort = () => {
    if (tab === 'cities') { const next = nextCitySort(sortKey, noGold); setCityKey(next); saveSort(next); }
    else setArmyKey(nextArmySort(armyKey));
    feel.select();
  };
  const count = tab === 'cities'
    ? <>{cities.length} {cities.length === 1 ? 'city' : 'cities'}{idleCities > 0 && <> · <b className="m-neg">{idleCities} idle</b></>}</>
    : <>{army.length} {army.length === 1 ? 'unit' : 'units'}{idleUnits > 0 && <> · <b>{idleUnits} idle</b></>}</>;

  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-list-page" role="dialog" aria-label={tab === 'cities' ? 'Your cities' : 'Your army'} data-testid="empire-list" data-tab={tab} data-game-overlay="">
      <header className="m-lhead">
        <div className="m-seg" role="tablist" aria-label="Cities or army">
          <button type="button" role="tab" aria-selected={tab === 'cities'} className={tab === 'cities' ? 'on' : ''} data-testid="list-tab-cities" onClick={() => { setTab('cities'); feel.select(); }}>
            Cities <span className="m-lcount">{cities.length}</span></button>
          <button type="button" role="tab" aria-selected={tab === 'army'} className={tab === 'army' ? 'on' : ''} data-testid="list-tab-army" onClick={() => { setTab('army'); feel.select(); }}>
            Army <span className="m-lcount">{army.length}</span></button>
        </div>
        <button type="button" className="m-x" aria-label="Close" data-testid="list-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-lbar">
        <span className="m-mut" data-testid="list-count">{count}</span>
        <span className="m-grow" />
        {(tab === 'cities' ? cities.length : army.length) > 1 && <button type="button" className="m-link m-lsort" data-testid="list-sort" aria-label={`Sorted by ${sortLabel}. Tap for the next order.`} onClick={stepSort}>
          <Icon name="ui-chevron-down" size={12} />{sortLabel}</button>}
      </div>
      <div className="m-sheet-body">
        {tab === 'cities'
          ? cities.length ? <ul className="m-rows" aria-label="Your cities">{cities.map((row) => <CityRowView key={row.id} view={view} orders={orders ?? []} row={row} sort={sortKey} noGold={noGold} faction={faction} onGo={() => go({ kind: 'city', id: row.id })} />)}</ul>
            : <p className="m-empty">No cities yet. A Settler founds one.</p>
          : army.length ? <ul className="m-rows" aria-label="Your army">{army.map((row) => <ArmyRowView key={`${row.air}-${row.id}`} row={row} faction={faction} onGo={() => go({ kind: row.air ? 'air' : 'unit', id: row.id })} />)}</ul>
            : <p className="m-empty">No units.</p>}
      </div>
    </section>
  </>;
}
