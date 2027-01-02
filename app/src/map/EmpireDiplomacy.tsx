// The Diplomacy section of the Empire view's side panel (issue 4798): what needs an answer, every empire you have met with what
// runs between you, and the next step. An empire opens its own page, with its terms and actions; deals,
// Peace and War open the negotiating table.
import { useEffect, useRef, type KeyboardEvent } from 'react';
import { shownAiLevel } from '../aiLevel';
import { relationWith } from '../diplomacy';
import { empireMembers, empireTitle, isTeamAlive } from '../empires';
import { buyableResources, proposeAction } from '../quickTrade';
import { spareSupplyOf } from '../deals';
import { MATERIALS, withThe } from '../resources';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import { playerInk } from '../theme';
import type { Order, OrderError, PlayerView, SupplyKind, TeamId } from '../types';
import { Amounts } from '../ui/Amounts';
import { DiplomacyInbox, DiplomacyRules, DiplomaticReplies, EmpireActions, EmpireNotes, Refusals, RelationLines, RelationsView } from '../ui/diplomacyParts';
import { EmpireMark, EmpireWhere } from '../ui/EmpireIdentity';
import { TeamGifts } from '../ui/GiveGold';
import { useTradeRows } from '../ui/dealQuotes';
import { RelationBadge, TreatyEmblem } from '../ui/ringMedallion';
import { SupplyIcon } from '../ui/SupplyChips';
import { VpPips } from '../ui/vpParts';
import { Back, useDesk } from './EmpireTrade';
import { knownPairs, knownTiesOf, metEmpires, nextStep, runningWith, tiesOf, turnsLeft } from './empireDeals';
import { showGood } from './empireOpen';
import { closePanel, useEmpirePanel, useWideFits } from './empirePanelShown';
import { usingTab } from '../lastInput';
import './empireDeals.css';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const pick = (team: TeamId | null) => useGame.getState().set({ diplomacyTeam: team });
const openEmpireFromTab = (team: TeamId) => { useEmpirePanel.setState({ relations: undefined }); pick(team); };
const backToEmpires = () => { useEmpirePanel.setState({ relations: undefined }); pick(null); };
const selectTab = (relations: true | undefined) => { pick(null); useEmpirePanel.setState({ relations }); };

export default function EmpireDiplomacy({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const god = useGame(isGodView), met = metEmpires(view), unmet = god ? 0 : met.unmet, teams = god ? view.standings.filter((s) => isTeamAlive(view, s.team)).map((s) => s.team) : met.teams;
  const chosen = useGame((s) => s.diplomacyTeam), last = useRef<TeamId | null>(null);
  const team = chosen !== null && teams.includes(chosen) ? chosen : null;
  useEffect(() => { if (team !== null) last.current = team; }, [team]);
  if (view.diplomacy.legacy) return <div className="ed diplomacy-panel"><p>This save uses the original permanent-war rules.</p></div>;
  return <div className="ed diplomacy-panel" data-testid="empire-diplomacy">
    {god ? (team !== null ? <Anyone key={team} view={view} team={team} /> : <Everyone view={view} teams={teams} back={last.current} />)
      : team !== null ? <Empire key={team} view={view} orders={orders} errors={errors} team={team} /> : <Empires view={view} orders={orders} errors={errors} teams={teams} unmet={unmet} back={last.current} />}
  </div>;
}

interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[] }
const levelOf = (view: PlayerView, team: TeamId) => {
  const ai = empireMembers(view, team).filter((p) => !p.is_human && shownAiLevel(p, view.players));
  return ai.map((p) => (ai.length === 1 ? `AI · ${shownAiLevel(p, view.players)}` : `${p.name}: ${shownAiLevel(p, view.players)}`)).join(' · ');
};

function Empires({ view, orders, errors, teams, unmet, back }: Turn & { teams: TeamId[]; unmet: number; back: TeamId | null }) {
  const desk = useDesk(view, orders, errors), rows = useTradeRows(view, orders), list = useRef<HTMLUListElement>(null), watching = useGame(isReadOnlyObserver), readOnly = watching || !!view.finished;
  const showRelations = useEmpirePanel((s) => !!s.relations);
  const empTab = useRef<HTMLButtonElement>(null), relTab = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (!showRelations && back !== null && usingTab()) list.current?.querySelector<HTMLElement>(`[data-team="${back}"]`)?.focus(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const onTabKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) return;
    e.preventDefault();
    const next = e.key === 'Home' ? false : e.key === 'End' ? true : !showRelations;
    selectTab(next ? true : undefined);
    (next ? relTab : empTab).current?.focus();
  };
  const carded = new Set([...desk.open, ...desk.sent].flatMap((p) => ('ally' in p ? [p.ally] : [p.from, p.to])));
  const hasAbove = (!readOnly && (desk.open.length > 0 || desk.ended.length > 0 || desk.sent.length > 0 || desk.teammates.length > 0)) || desk.errors.length > 0;
  return <>
    <div className="ed-subtabs" role="tablist" aria-label="Diplomacy views" onKeyDown={onTabKey}>
      <button ref={empTab} id="ed-tab-empires" type="button" role="tab" aria-selected={!showRelations} aria-controls={!showRelations ? 'ed-panel-empires' : undefined} tabIndex={showRelations ? -1 : 0} onClick={() => selectTab(undefined)}>Empires</button>
      <button ref={relTab} id="ed-tab-relations" type="button" role="tab" aria-selected={showRelations} aria-controls={showRelations ? 'ed-panel-relations' : undefined} tabIndex={showRelations ? 0 : -1} onClick={() => selectTab(true)}>Relations</button>
    </div>
    {showRelations ? <RelationsTab view={view} watching={watching} teams={teams} unmet={unmet} /> : <div id="ed-panel-empires" className="ed-empires" role="tabpanel" aria-labelledby="ed-tab-empires">
      {!readOnly && <DiplomacyInbox view={view} orders={orders} desk={desk} />}
      <Refusals errors={desk.errors} />
      <section aria-label="Empires">{hasAbove && <h3>Empires</h3>}
        {teams.length === 0 && <p className="muted">No empires met yet.{!readOnly && ' Explore the map to meet them.'}</p>}
        <ul ref={list} className="ed-list ed-met">{teams.map((team) => {
          const relation = relationWith(view, team), state = relation?.state ?? 'War', s = view.standings.find((x) => x.team === team)!;
          const runs = runningWith(view, team), step = readOnly ? null : nextStep(view, orders, team, desk.pending, rows, carded.has(team), errors);
          const truce = state !== 'War' && relation && relation.guarantee_until > view.turn ? `truce through turn ${relation.guarantee_until - 1}` : null;
          const ties = knownTiesOf(view, team), wars = ties.filter((t) => t.state === 'War'), allies = ties.filter((t) => t.state === 'Alliance');
          return <li key={team}><button type="button" className="ed-row" data-team={team} data-testid="met-empire" onClick={() => pick(team)}>
            <EmpireMark view={view} team={team} size={24} />
            <span><span className="ed-who"><b>{empireTitle(view, team)}</b><RelationBadge kind={state} size={13} /><span className="ed-vp">{s.vp} VP</span></span>
              {(wars.length > 0 || allies.length > 0) && <small className="ed-ties-inline" data-testid="empire-third-party-ties">
                {wars.length > 0 && <span className="bad">At War with {wars.map((t) => withThe(empireTitle(view, t.team))).join(', ')}</span>}
                {allies.length > 0 && <span>Allied with {allies.map((t) => withThe(empireTitle(view, t.team))).join(', ')}</span>}
              </small>}
              {(runs.length > 0 || truce) && <small>{[...runs.map((r) => `${r.text}${r.turns ? `, ${turnsLeft(r.turns)}` : ''}`), ...(truce ? [truce] : [])].join(' · ').replace(/^t/, 'T')}</small>}
              {step && <small className={step.due ? 'strong' : undefined}><Amounts text={step.text} /></small>}</span><i aria-hidden="true">›</i>
          </button></li>;
        })}</ul>
        {unmet > 0 && teams.length > 0 && <p className="muted" data-testid="unmet-empires">{unmet === 1 ? '1 empire' : `${unmet} empires`} not met yet.</p>}
      </section>
      {!readOnly && <TeamGifts view={view} />}
      {!watching && <><DiplomaticReplies view={view} /><DiplomacyRules view={view} /></>}
    </div>}
  </>;
}

/** Public Wars and Alliances between all known empires: scannable pair lists plus the full matrix (expandable to show full empire names). */
function RelationsTab({ view, watching, teams, unmet }: { view: PlayerView; watching: boolean; teams: TeamId[]; unmet: number }) {
  const wide = useEmpirePanel((s) => s.wide), fits = useWideFits();
  const pairs = knownPairs(view, watching), wars = pairs.filter((p) => p.state === 'War'), allies = pairs.filter((p) => p.state === 'Alliance');
  const empty = teams.length === 0 ? 'No other empires met yet.' : pairs.length === 0 ? 'All met empires are at Peace.' : null;
  const side = (team: TeamId) => {
    const mine = !watching && team === view.team;
    const label = mine ? 'Your empire' : empireTitle(view, team);
    return <span className="ed-pair-side">
      <EmpireMark view={view} team={team} size={18} />
      {mine || !teams.includes(team) ? <b>{label}</b>
        : <button type="button" className="link" onClick={() => openEmpireFromTab(team)}>{label}</button>}
    </span>;
  };
  const toggle = fits ? <button type="button" className="link" onClick={() => useEmpirePanel.setState({ wide: !wide })}>{wide ? 'Hide names' : 'Show names'}</button> : undefined;
  return <div id="ed-panel-relations" role="tabpanel" aria-labelledby="ed-tab-relations" className={wide && fits ? 'ed-rel-wide' : undefined} data-testid="empire-relations">
    {empty && <p className="muted">{empty}</p>}
    {wars.length > 0 && <section aria-label="Active Wars"><h4>Active Wars</h4>
      <ul className="ed-list ed-pairs">{wars.map((p) => <li key={`war-${p.a}-${p.b}`}>
        <span className="ed-pair-who">{side(p.a)}<TreatyEmblem kind="War" size={14} />{side(p.b)}</span>
        <small className="ed-pair-turn">since turn {p.since}</small>
      </li>)}</ul>
    </section>}
    {allies.length > 0 && <section aria-label="Alliances"><h4>Alliances</h4>
      <ul className="ed-list ed-pairs">{allies.map((p) => <li key={`ally-${p.a}-${p.b}`}>
        <span className="ed-pair-who">{side(p.a)}<TreatyEmblem kind="Alliance" size={14} />{side(p.b)}</span>
        <small className="ed-pair-turn">since turn {p.since}</small>
      </li>)}</ul>
    </section>}
    {unmet > 0 && teams.length > 0 && <p className="muted">{unmet === 1 ? '1 empire' : `${unmet} empires`} not met yet.</p>}
    <RelationsView view={view} watching={watching} action={toggle} />
  </div>;
}

/** What an empire has free to sell, as everybody can see. */
const freeOf = (view: PlayerView, team: TeamId): [SupplyKind, number][] => {
  const sold = new Set(buyableResources(view));
  return MATERIALS.filter((k) => sold.has(k)).map((k): [SupplyKind, number] => [k, Math.max(0, ...empireMembers(view, team).map((p) => spareSupplyOf(view, p.id, k) ?? 0))]).filter(([, n]) => n > 0);
};

function Empire({ view, orders, errors, team }: Turn & { team: TeamId }) {
  const desk = useDesk(view, orders, errors, team), watching = useGame(isReadOnlyObserver), readOnly = watching || !!view.finished, name = empireTitle(view, team), lead = empireMembers(view, team)[0], trade = proposeAction(view, team, 'Trade');
  const relation = relationWith(view, team), s = view.standings.find((x) => x.team === team)!, free = !readOnly && trade && !trade.blocked_reason ? freeOf(view, team) : [], level = levelOf(view, team);
  const otherTies = knownTiesOf(view, team);
  // Only what concerns this empire is asked here; the list has the rest.
  const about = (p: { from?: TeamId; to?: TeamId; ally?: TeamId }) => p.from === team || p.to === team || p.ally === team;
  const mine = { ...desk, open: desk.open.filter(about), ended: desk.ended.filter(about), sent: desk.sent.filter(about), teammates: [] };
  const asked = mine.open.some(({ id }) => id === desk.current);
  return <>
    <Back onClick={backToEmpires}>All empires</Back>
    <header className="ed-title"><EmpireMark view={view} team={team} size={30} /><div><h3>{name}</h3>{level && <small>{level}</small>}</div>
      <RelationBadge kind={relation?.state ?? 'War'} size={15} /></header>
    <p className="ed-standing"><VpPips vp={s.vp} target={s.target} perRow={10} ink={playerInk(lead?.id ?? 0)} /> <span>{s.vp} of {s.target} VP</span></p>
    {!readOnly && <DiplomacyInbox view={{ ...view, diplomacy: { ...view.diplomacy, superseded: [] } }} orders={orders} desk={mine} />}
    {watching ? <Watched view={view} team={team} />
      : <section className="ed-stands" aria-label={`Between you and ${name}`}><RelationLines view={view} team={team} /><EmpireNotes view={view} team={team} /></section>}
    {otherTies.length > 0 && <section className="ed-stands ed-other-ties" aria-label={`Other Wars and Alliances of ${name}`} data-testid="empire-other-ties">
      <h4>Other Wars and Alliances</h4>
      {otherTies.map((t) => <p key={`${t.state}-${t.team}`} className={t.state === 'War' ? 'bad' : undefined}>
        <TreatyEmblem kind={t.state} size={13} />{' '}
        {t.state === 'War' ? 'At War' : 'Allied'} with{' '}
        <button type="button" className="link" onClick={() => pick(t.team)}>{withThe(empireTitle(view, t.team))}</button>{' '}
        since turn {t.since}.
      </p>)}
    </section>}
    {!readOnly && <section className="ed-do" data-team={team} aria-label={`What you can do with ${name}`}><EmpireActions view={view} team={team} orders={orders} desk={{ ...desk, current: asked ? desk.current! : undefined! }} /></section>}
    <Refusals errors={desk.errors.filter((e) => e.team === team)} />
    {free.length > 0 && <section aria-label={`What ${name} has free to sell`}><h4>Free to sell</h4>
      <p className="ed-free">{free.map(([k, n]) => <button type="button" key={k} className="link" aria-label={`${n} ${k}. Buy ${k}`} onClick={() => showGood(k, 'buy')}><SupplyIcon resource={k} size={14} />{thousands(n)} {k}</button>)}</p></section>}
    <p className="ed-where"><EmpireWhere view={view} team={team} /></p>
  </>;
}

/** What stands between the empire on the screen and another, for somebody who only watches: no "you". */
function Watched({ view, team }: { view: PlayerView; team: TeamId }) {
  const relation = relationWith(view, team), runs = runningWith(view, team), us = empireTitle(view, view.team);
  const lines = [...(relation?.state === 'War' ? [`War since turn ${relation.effective_turn}.`] : []), ...runs.map((r) => `${r.text}${r.turns ? `, ${turnsLeft(r.turns)}` : ''}`)];
  return lines.length > 0 && <section className="ed-stands" aria-label={`Between ${withThe(us)} and ${withThe(empireTitle(view, team))}`}><h4>For {withThe(us)}</h4>{lines.map((l) => <p key={l}><Amounts text={l} /></p>)}</section>;
}

/** Every empire alive, for someone who sees the whole map. What stands between them is in the table, and on the page of each. */
function Everyone({ view, teams, back }: { view: PlayerView; teams: TeamId[]; back: TeamId | null }) {
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => { useEmpirePanel.setState({ relations: undefined }); if (back !== null && usingTab()) list.current?.querySelector<HTMLElement>(`[data-team="${back}"]`)?.focus(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return <>
    <section aria-label="Empires"><h3>Empires</h3>
      <ul ref={list} className="ed-list ed-met">{teams.map((team) => { const level = levelOf(view, team); return <li key={team}><button type="button" className="ed-row" data-team={team} data-testid="met-empire" onClick={() => pick(team)}>
        <EmpireMark view={view} team={team} size={24} />
        <span><span className="ed-who"><b>{empireTitle(view, team)}</b><span className="ed-vp">{view.standings.find((s) => s.team === team)!.vp} VP</span></span>{level && <small>{level}</small>}</span><i aria-hidden="true">›</i>
      </button></li>; })}</ul>
    </section>
    <RelationsView view={view} watching />
  </>;
}

function Anyone({ view, team }: { view: PlayerView; team: TeamId }) {
  const members = empireMembers(view, team), level = levelOf(view, team), s = view.standings.find((x) => x.team === team)!, ties = tiesOf(view, team);
  const cities = view.cities.filter((c) => members.some((p) => p.id === c.owner)), seat = cities.find((c) => c.is_capital) ?? [...cities].sort((a, b) => b.population - a.population)[0];
  return <>
    <Back onClick={() => pick(null)}>All empires</Back>
    <header className="ed-title"><EmpireMark view={view} team={team} size={30} /><div><h3>{empireTitle(view, team)}</h3>{level && <small>{level}</small>}</div></header>
    <p className="ed-standing"><VpPips vp={s.vp} target={s.target} perRow={10} ink={playerInk(members[0]?.id ?? 0)} /> <span>{s.vp} of {s.target} VP</span></p>
    <section className="ed-stands" aria-label="Wars and Alliances"><h4>Wars and Alliances</h4>
      {ties.map((t) => <p key={`${t.state}-${t.team}`}>{t.state === 'War' ? 'At War' : 'Allied'} with {withThe(empireTitle(view, t.team))} since turn {t.since}.</p>)}
      {!ties.length && <p>At Peace with every empire.</p>}</section>
    {seat && <p className="ed-where"><span className="empire-where"><span className="empire-where-text">{seat.is_capital ? 'Capital' : 'Largest city'}: {seat.name}</span>
      <button type="button" className="link empire-show" onClick={() => { useGame.getState().jumpTo(seat.pos); closePanel(); }}>Show on map</button></span></p>}
  </>;
}
