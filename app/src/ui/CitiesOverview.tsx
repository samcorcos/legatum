// The Cities overview (user, 2026-10-17): "which cities have the highest population... which has the highest
// production". One screen for every empire-wide question about your cities: a table with a sticky header, sortable by
// any column, a row per city, and a click on a row takes you to that city (the map centres on it and its panel
// opens). Every number is the one the city's own panel shows (`citiesOverview.ts` reads it from the view).
import { CityMeter } from './CityMeter';
import { CityStrengthTip } from './CityStrengthTip';
import { endTurn } from '../gameOutcome';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useGame } from '../store';
import { Star } from '../brand/ornaments';
import { YieldIcon, Icon, signed } from './bits';
import { thousands } from '../score';
import { ItemArt } from './ItemArt';
import { Tip } from './Tip';
import { useModalDialog } from './useModalDialog';
import type { CityBuildFocus, Faction } from '../types';
import { costYield, isNoGoldPlayer } from '../data';
import { setCityAutomation } from '../automation';
import { GOVERNOR_BOOST_PERCENT, provincesOn } from '../provinces';
import { FocusPicker, ReplacementChoice } from './ProvinceControls';
import { cityGroups, cityRows, DEFAULT_CITY_SORT, nextSort, replacementRows, sortRows, type CityRow, type CitySort, type CitySortKey } from '../citiesOverview';
import { growThenText } from '../cityProgress';
import { tombCityNote, tombOnAfterOrders, tombShort } from '../goalCities';
import './citiesOverview.css';
import { ArmyOverview } from './ArmyOverview';
import { useCoarsePointer } from './useCoarsePointer';

const SORT_KEY = 'legatum.cities-sort.v1';
const KEYS: CitySortKey[] = ['name', 'population', 'food', 'production', 'gold', 'science', 'defence', 'build'];

function loadSort(): CitySort {
  try {
    const raw = JSON.parse(localStorage.getItem(SORT_KEY) ?? 'null') as CitySort | null;
    if (raw && KEYS.includes(raw.key) && (raw.dir === 'asc' || raw.dir === 'desc')) return raw;
  } catch { /* storage blocked: the default stands */ }
  return DEFAULT_CITY_SORT;
}
function saveSort(sort: CitySort) {
  try { localStorage.setItem(SORT_KEY, JSON.stringify(sort)); } catch { /* storage blocked */ }
}

const COLUMNS: { key: CitySortKey; label: string; yield?: 'food' | 'production' | 'gold' | 'science'; hint: string }[] = [
  { key: 'name', label: 'City', hint: 'Sort by name' },
  { key: 'population', label: 'Population', hint: 'Sort by population, with the turns to the next growth' },
  { key: 'food', label: 'Food', yield: 'food', hint: 'Sort by Food' },
  { key: 'production', label: 'Production', yield: 'production', hint: 'Sort by Production' },
  { key: 'gold', label: 'Gold', yield: 'gold', hint: 'Sort by Gold' },
  { key: 'science', label: 'Science', yield: 'science', hint: 'Sort by Science' },
  { key: 'defence', label: 'Strength', hint: "Sort by city strength. Its Walls are named under it" },
  { key: 'build', label: 'Building', hint: 'Sort by what needs you most: idle cities first, then the nearest to finishing' },
];

function BuildCell({ row, faction, tomb }: { row: CityRow; faction?: Faction; tomb?: boolean }) {
  // Egypt's Royal Tomb work stops every city: the row says so rather than "Idle".
  if (tomb) {
    const finishes = row.build?.turns === 1;
    return <Tip content={tombCityNote(row.growth?.state === 'growing', finishes)}><span className="co-building co-tomb" data-testid="city-tomb"><span className="co-build-top"><Icon name="goal-royal-tomb" size={14} /><span className="co-build-name">Royal Tomb</span></span><span className="co-sub">{row.build ? `${row.build.name}${finishes ? ' · 1 turn' : ' waits'}` : 'Nothing queued'}</span></span></Tip>;
  }
  if (row.occupied) return <span className="co-building" data-testid="city-held"><b>Occupied</b><span className="co-sub">until Peace settles who owns it</span></span>;
  if (row.runsItself && !row.build) {
    return <span className="co-building" data-testid="city-province-wait"><b>{row.colony ? 'Colony' : 'The governor'}</b><span className="co-sub">{row.colony ? 'Automatic development' : 'picks at turn end'}</span></span>;
  }
  if (row.focus && !row.build) return <span className="co-building" data-testid="city-auto-wait">Choosing at Ready</span>;
  if (row.idle || !row.build) {
    return <span className="co-idle" data-testid="city-idle"><span className="co-idle-mark" aria-hidden="true">!</span><b>Idle</b><span className="co-sub">choose what it builds</span></span>;
  }
  const b = row.build;
  const governed = row.governed ? ` · governor, +${GOVERNOR_BOOST_PERCENT}%` : null;
  if (b.rate) {
    // A project never finishes: no fraction, no bar, no "stalled"; the per-turn result stands in. Grow with an item
    // queued after it is the exception: it ends when the city grows, so it says what starts next.
    return (
      <span className="co-building" data-testid="city-build">
        <span className="co-build-top">
          <ItemArt item={b.item} faction={faction} size={16} />
          <span className="co-build-name">{b.name}</span>
          <b className="co-turns">{b.state === 'waiting' ? 'waiting' : b.then ? 'grow once' : 'ongoing'}</b>
          {b.pending && <span className="co-pending">pending</span>}
        </span>
        <span className="co-sub">{b.then ? growThenText(b.rate, b.then) : b.rate}{governed}</span>
      </span>
    );
  }
  const left = b.state === 'waiting' ? 'waiting' : b.turns === null ? 'stalled' : `${b.turns} turn${b.turns === 1 ? '' : 's'}`;
  const f = b.cost > 0 ? Math.max(0, Math.min(1, b.stored / b.cost)) : 0;
  return (
    <span className="co-building" data-testid="city-build">
      <span className="co-build-top">
        <ItemArt item={b.item} faction={faction} size={16} />
        <span className="co-build-name">{b.name}</span>
        <b className="co-turns">{left}</b>
        {b.pending && <span className="co-pending">pending</span>}
      </span>
      <span className="co-bar" role="progressbar" aria-label={`${b.name} progress`} aria-valuemin={0} aria-valuemax={b.cost} aria-valuenow={b.stored}><i style={{ width: `${f * 100}%` }} /></span>
      <span className="co-sub">{b.stored}/{b.cost} {faction ? costYield(faction) : 'Production'}{governed}</span>
    </span>
  );
}

export function CitiesOverview() {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat]);
  const open = useGame((s) => s.citiesOpen);
  const set = useGame((s) => s.set);
  const tab = useGame((s) => s.citiesTab);
  const errors = useGame((s) => s.errors[s.seat]);
  const humans = useGame((s) => s.humans);
  const [sort, setSort] = useState<CitySort>(loadSort);
  const [selected, setSelected] = useState<number[]>([]);
  const editOrders = useGame((s) => s.editOrders);
  const closeButton = useRef<HTMLButtonElement>(null);
  const act = useCoarsePointer() ? 'Tap' : 'Click';
  const shown = open && !!view;
  const noGold = !!view && isNoGoldPlayer(view);
  const effectiveSort = noGold && sort.key === 'gold' ? DEFAULT_CITY_SORT : sort;
  const rows = useMemo(() => (view ? sortRows(cityRows(view, orders ?? []), effectiveSort) : []), [view, orders, effectiveSort]);
  useEffect(() => setSelected([]), [view?.me]);
  const governed = !!view && provincesOn(view);
  const groups = view ? cityGroups(view, rows) : [];
  // From the Industrial era any province city may take the place, so each city's own panel has the choice.
  const replacements = view && !view.provinces?.free_choice ? replacementRows(view, rows) : [];
  const automatableRows = rows.filter((row) => row.automatable !== false);
  const chosen = selected.filter((id) => automatableRows.some((row) => row.id === id));
  const close = () => set({ citiesOpen: false });
  const { dialogProps } = useModalDialog({
    open: shown, onClose: close, initialFocus: closeButton, backdrop: 'pointerdown',
    trapKeys: { onKeyDown: (e) => { if ((e.key === 'c' || e.key === 'C') && !e.metaKey && !e.ctrlKey && !e.altKey) { e.preventDefault(); close(); return true; } } },
  });
  if (!shown || !view) return null;
  const readOnly = view.finished || !humans.includes(view.me) || !view.players.find((p) => p.id === view.me)?.is_human;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const visibleColumns = noGold ? COLUMNS.filter((c) => c.key !== 'gold') : COLUMNS;
  const tomb = tombOnAfterOrders(view, orders ?? []);
  const tombNow = view.actions?.tomb;
  const idle = tomb ? 0 : rows.filter((r) => r.idle).length;
  const sortBy = (key: CitySortKey) => { const next = nextSort(effectiveSort, key); setSort(next); saveSort(next); };
  const go = (row: CityRow) => {
    set({ citiesOpen: false });
    useGame.getState().select({ kind: 'city', id: row.id }, true);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true }));
  };
  const apply = (next: CityBuildFocus | null) => editOrders((list) => chosen.reduce((orders, id) => setCityAutomation(orders, id, next), list));
  return (
    <dialog {...dialogProps} className="co-sheet paper-grain" aria-labelledby="co-title" data-dismissible="cities" data-testid="cities-overview">
      <header className="co-head">
        <div className="co-brand">
          <span className="co-kick"><Star size={8} /> Your empire · turn {endTurn(view)}</span>
          <h2 id="co-title">{tab === 'cities' ? 'Cities' : 'Army'}</h2>
        </div>
        <p hidden={tab !== 'cities'} className="co-count" data-testid="cities-count"><b>{rows.length}</b> {rows.length === 1 ? 'city' : 'cities'}{idle > 0 && <> · <b className="co-idle-count">{idle} idle</b></>}{tomb && tombNow && <> · <span className="co-tomb-count" data-testid="cities-tomb">{tombShort({ working: true, turns: tombNow.turns, target: tombNow.target, left: tombNow.target - tombNow.turns })}: no city builds{rows.some((r) => r.growth?.state === 'growing') ? '' : ' or grows'}</span></>}</p>
        <nav className="co-tabs" aria-label="Empire overview">
          <button type="button" className={`btn${tab === 'cities' ? ' active' : ''}`} aria-pressed={tab === 'cities'} onClick={() => set({ citiesTab: 'cities' })}>Cities</button>
          <button type="button" className={`btn${tab === 'army' ? ' active' : ''}`} aria-pressed={tab === 'army'} onClick={() => set({ citiesTab: 'army' })}>Army</button>
        </nav>
        <button ref={closeButton} className="btn quiet co-close" onClick={close} aria-label={tab === 'cities' ? 'Close cities' : 'Close army'}>Close <kbd className="kbd">Esc</kbd></button>
      </header>
      {tab === 'army' ? <ArmyOverview view={view} orders={orders ?? []} errors={errors ?? []} readOnly={readOnly} /> : <>
      {governed ? <div className="co-automation" data-testid="cities-provinces">
        {replacements.length > 0 && <div className="co-replace" data-testid="cities-replacements"><b>You can run one more city yourself</b>
          <ReplacementChoice view={view} rows={replacements} orders={orders ?? []} disabled={readOnly} /></div>}
        <p className="co-help">{act} a heading to sort · {act} a city to go to it</p>
      </div> : <div className="co-automation" aria-label="Automate selected cities" data-chosen={chosen.length || undefined}>
        <span className="co-auto-label">{chosen.length ? `${chosen.length} selected` : 'Select cities to automate'}</span>
        <button type="button" className={`btn${chosen.length ? ' primary' : ''}`} disabled={readOnly || !chosen.length} onClick={() => apply('Economy')}>Automate</button>
        <button type="button" className="btn" disabled={readOnly || !chosen.length} onClick={() => apply(null)}>Stop automating</button>
        <p className="co-help">{act} a heading to sort · {act} a city to go to it</p>
      </div>}
      <div className="co-scroll" tabIndex={-1}>
        {rows.length === 0 ? <p className="co-empty">You have no cities yet. Found one with a Settler.</p> : (
          <table className={`co-table${governed ? ' governed' : ''}`}>
            <thead>
              <tr>
                {!governed && <th className="co-select"><label className="co-check"><input type="checkbox" disabled={readOnly || automatableRows.length === 0} aria-label="Select all cities" checked={chosen.length === automatableRows.length && automatableRows.length > 0} onChange={(e) => setSelected(e.target.checked ? automatableRows.map((r) => r.id) : [])} /></label></th>}
                {visibleColumns.map((c) => {
                  const active = effectiveSort.key === c.key;
                  return (
                    <th key={c.key} scope="col" className={`co-${c.key}${active ? ' sorted' : ''}`} aria-sort={active ? (effectiveSort.dir === 'asc' ? 'ascending' : 'descending') : 'none'}>
                      <button type="button" className="co-sort" title={c.hint} data-sort={c.key} onClick={() => sortBy(c.key)}>
                        {c.yield && <YieldIcon k={c.yield} size={14} />}
                        <span>{c.label}</span>
                        <Icon name={active ? (effectiveSort.dir === 'asc' ? 'ui-chevron-up' : 'ui-chevron-down') : 'ui-chevron-down'} size={10} className={`co-arrow${active ? ' on' : ''}`} />
                      </button>
                    </th>
                  );
                })}
                <th className="co-go" aria-hidden="true" />
              </tr>
            </thead>
            {groups.map((g) => <tbody key={g.key} data-testid={g.title ? 'city-group' : undefined}>
              {g.title && <tr className="co-group"><th scope="rowgroup" colSpan={visibleColumns.length + 1}><div>
                <b>{g.title}</b><span className="co-sub">{g.rows.length} {g.rows.length === 1 ? 'city' : 'cities'}</span>
                {g.province && <FocusPicker province={g.province} orders={orders ?? []} disabled={readOnly} />}
              </div></th></tr>}
              {g.rows.map((row) => (
                <tr key={row.id} data-testid="city-row" data-city={row.id} className={row.idle && !tomb ? 'idle' : undefined} onClick={() => go(row)}>
                  {!governed && <td className="co-select" onClick={(e) => e.stopPropagation()}><label className="co-check"><input type="checkbox" disabled={readOnly || row.automatable === false} aria-label={`Select ${row.name}`} checked={row.automatable !== false && selected.includes(row.id)} onChange={(e) => setSelected((ids) => e.target.checked ? [...ids, row.id] : ids.filter((id) => id !== row.id))} /></label></td>}
                  <th scope="row" className="co-name">
                    <button type="button" className="co-city" onClick={(e) => { e.stopPropagation(); go(row); }} aria-label={`Go to ${row.name}`}>
                      {row.isCapital && <span className="co-capital" title="Capital"><Star size={9} /></span>}
                      {row.name}
                    </button>
                    {row.focus && <span className="co-auto-badge">Automated</span>}
                  </th>
                  <td className="co-pop" data-label="Population"><b>{row.population}</b><span className={`co-sub${row.growthBad ? ' bad' : ''}`}>{row.growthText}</span></td>
                  <td className="co-num" data-label="Food"><span className={row.foodNet < 0 ? 'bad' : undefined}>{signed(row.foodNet)}</span><span className="co-sub" title={`${row.food} Food from tiles, ${row.food - row.foodNet} eaten by its population`}>{row.food} grown</span></td>
                  <td className="co-num" data-label="Production">{thousands(row.production)}</td>
                  {!noGold && <td className="co-num" data-label="Gold">{thousands(row.gold)}</td>}
                  <td className="co-num" data-label="Science">{thousands(row.science)}</td>
                  <td className="co-def" data-label="Strength"><Tip content={<CityStrengthTip parts={row.strengthParts} />}><span><b>{row.strength}</b><span className="co-sub">{row.fort ?? 'No Walls'}{row.hp < row.maxHp && <span className="co-hurt"> · health <CityMeter kind="health" value={row.hp} max={row.maxHp} className="co-hp" /></span>}</span></span></Tip></td>
                  <td className="co-buildcell"><BuildCell row={row} faction={faction} tomb={tomb} /></td>
                  <td className="co-go" aria-hidden="true"><span className="co-chevron">›</span></td>
                </tr>
              ))}
            </tbody>)}
          </table>
        )}
      </div>
      </>}
    </dialog>
  );
}

/** The top bar's entry: opens the overview. The shortcut is C. */
export function CitiesButton() {
  const open = useGame((s) => s.citiesOpen);
  const set = useGame((s) => s.set);
  return (
    <button className="tb-nav tb-nav-cities" data-testid="cities-button" aria-haspopup="dialog" aria-expanded={open} aria-keyshortcuts="C" aria-label="Cities"
      title="Every city of yours, plus your army and upgrades (C)" onClick={() => set({ citiesOpen: !open })}>
      <Icon name="city" size={15} /><span className="tb-label">Cities</span>
    </button>
  );
}
