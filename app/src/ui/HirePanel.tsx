// Celtic soldiers for hire (core `hire`, the peoples test). Two places show the same list:
// - a selected camp's own panel: each soldier with its price, one a turn, and where it will appear;
// - a Celtic city, which trains no soldiers: each row leads to the nearest camp. The capital hires by itself while no camp can stand.
import { useGame } from '../store';
import { feel } from '../feel';
import { hexEq } from '../hex';
import { refusalLine } from '../orders';
import { campId, hireChoices, hireSiteAt, nearestSite, noCampLine, soldierName, withHire, withoutHire } from '../hire';
import type { CityView, HireOption, HireSite, Hex, Order, PlayerView, ProductionItem } from '../types';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import { ClassLabel, classSentence } from './ClassLabel';
import { ItemArt } from './ItemArt';
import { PieceVsLine } from './PieceVs';
import { RowDetails } from './RowDetails';
import { Tip } from './Tip';
import { HistoryLink } from './WonderHistory';
import { useScrollHint } from './useScrollHint';
import { itemDescription, unitStatsFor } from '../data';
import { upkeepText } from '../format';
import { historyOf } from '../historyLookup';
import { savingWarning } from '../missions/model';
import { pieceComparison } from '../pieceCompare';
import { thousands } from '../score';
import './HirePanel.css';

const NO_ORDERS: Order[] = [];

/** The price in Gold and materials, as on a build row. */
const price = (o: HireOption) => <span className="prod-cost" aria-label={`${o.gold} Gold${(o.costs ?? []).map((c) => ` and ${c.amount} ${c.kind}`).join('')}`}>
  {thousands(o.gold)} <Icon name="yield-gold" size={12} />{(o.costs ?? []).map((c) => <span key={c.kind}> {c.amount} <Icon name={`resource-${c.kind.toLowerCase()}`} size={12} /></span>)}</span>;

/** "15 ranged · 8 strength · 2 moves". */
const facts = (o: HireOption): string => {
  const { ranged, strength, moves } = unitStatsFor('Celts', o.unit);
  return [ranged > 0 && `${ranged} ranged`, `${strength} strength`, `${moves} moves`].filter(Boolean).join(' · ');
};

/** `reason` says on the row why it can't be hired; `off` greys it out where the line above the list has said so. */
function Row({ option, go, label, queued, reason, off = !!reason && !queued, onClick }: { option: HireOption; go: string; label: string; queued?: boolean; reason?: string | null; off?: boolean; onClick: () => void }) {
  const name = soldierName(option.unit), item: ProductionItem = { kind: 'Unit', unit: option.unit };
  const vs = pieceComparison('Celts', item), beats = classSentence(option.unit);
  return <div className={`production-choice no-secondary hire-row${queued ? ' picked' : ''}${off ? ' unavailable' : ''}`} data-hire={option.unit}>
    <Tip as="div" placement="right" info={`Details of ${name}`} rich={!!historyOf(item, 'Celts') || undefined}
      content={<><RowDetails lines={[itemDescription(item, 'Celts', true)]}>{beats && <p className="class-sentence">{beats}</p>}{vs && <p><PieceVsLine comparison={vs} /></p>}</RowDetails><HistoryLink article={historyOf(item, 'Celts')} /></>}>
    <button className="prod" aria-label={label} aria-pressed={queued} aria-description={reason ?? undefined} disabled={off} onClick={onClick}>
      <span className="prod-icons"><ItemArt item={item} faction="Celts" size={42} /></span>
      <span className="prod-text">
        <span className="prod-head"><span className="prod-name">{name}</span> {price(option)}</span>
        <span className="prod-unit-facts"><ClassLabel kind={option.unit} /><span className="hire-facts" data-testid="hire-facts">{facts(option)}</span></span>
      </span>
      <span className="prod-go">{queued && <><Icon name="ui-check" size={11} className="ui-mark" /> </>}{go}</span>
    </button>
    </Tip>
    {reason && !queued && <div className="production-blocker prod-unavailable"><Amounts text={reason} /></div>}
  </div>;
}

/** What another soldier of any kind costs each turn. */
const Upkeep = ({ view }: { view: PlayerView }) => {
  const upkeep = view.hire?.upkeep;
  return upkeep ? <span className={`hire-upkeep prod-upkeep ${upkeep.free ? 'free' : 'paid'}`} data-testid="hire-upkeep"><Amounts text={upkeepText(upkeep)} /></span> : null;
};

/** The soldiers `site` hires out this turn. */
function HireList({ view, site }: { view: PlayerView; site: HireSite }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]);
  const { rows, queued, refused } = hireChoices(view, site, orders, errors);
  const edit = useGame.getState().editOrders;
  const saving = savingWarning(view, orders);
  const undo = () => { edit((os) => withoutHire(os, site.at)); feel.select(); };
  return <>
    <p className="hire-status" role="status" data-testid="hire-status">{refused ? <><Icon name="ui-alert" size={12} className="ui-mark" /> Not hired. <Amounts text={refusalLine(refused)} /> <button className="link" onClick={undo}>Undo</button></>
      : queued ? <><Icon name="ui-check" size={12} className="ui-mark" /> {soldierName(queued)} hired. It appears when the turn ends. <button className="link" onClick={undo}>Undo</button></>
      : site.capital && site.soldier_at ? 'No camp can stand in your land, so your capital hires one soldier a turn.'
      : site.soldier_at ? 'Hire one soldier a turn. It appears on the marked tile, if that stays free.'
      : `Move a unit away first: the soldier needs a free tile ${site.capital ? 'in or beside the city' : 'beside the camp'}.`} <Upkeep view={view} /></p>
    {saving && <p className="cp-saving" data-testid="hire-saving">{saving}</p>}
    <div className="prod-list">
      {rows.map(({ option, queued: on, reason }) => <Row key={option.unit} option={option} queued={on} reason={reason} go={on ? 'Hired' : 'Hire'} label={`Hire ${soldierName(option.unit)}`}
        onClick={on ? undo : () => { edit((os) => withHire(os, site.at, option.unit)); feel.select(); }} />)}
    </div>
  </>;
}

/** A selected camp that hires out soldiers. */
export function HirePanel({ view, at }: { view: PlayerView; at: Hex }) {
  const site = hireSiteAt(view, at), { scroll, overflow } = useScrollHint();
  if (!site) return null;
  return <div className="panel unit-panel hire-panel paper-grain" data-testid="hire-panel">
    <div className="hire-head"><Icon name="ui-camp" size={28} /><div><div className="up-kind">Barbarian camp</div><div className="muted">Hires out soldiers to you</div></div></div>
    <div className="unit-panel-body" ref={scroll} tabIndex={overflow ? 0 : undefined} role="region" aria-label="Soldiers for hire"><HireList view={view} site={site} /></div>
  </div>;
}

/** The soldiers a Celtic city can't train, each leading to where it is hired. */
export function CityHire({ view, city }: { view: PlayerView; city: CityView }) {
  if (!view.hire) return null;
  const site = nearestSite(view, city.pos);
  const here = !!site?.capital && hexEq(site.at, city.pos);
  const go = () => {
    if (!site) return;
    const home = site.capital ? view.cities.find((c) => hexEq(c.pos, site.at)) : undefined;
    useGame.getState().select(home ? { kind: 'city', id: home.id } : { kind: 'camp', id: campId(view, site.at) }, true);
    feel.select();
  };
  return <section aria-label="Soldiers for hire" data-testid="city-hire">
    <div className="cp-sub">Soldiers</div>
    {site && here ? <HireList view={view} site={site} /> : <>
      <p className="hint">{site ? `Celtic cities don’t train soldiers. Hire them at ${site.capital ? 'your capital' : 'a barbarian camp'}.` : noCampLine(view)} <Upkeep view={view} /></p>
      <div className="prod-list">{view.hire.soldiers.map((o) => <Row key={o.unit} option={o} go={site ? site.capital ? 'To capital →' : 'To camp →' : 'Not yet'} label={`${soldierName(o.unit)}: ${site ? `go to the ${site.capital ? 'capital' : 'camp'} that hires it out` : 'no camp to hire at'}`}
        off={!site} onClick={go} />)}</div>
    </>}
  </section>;
}
