// The phone's floating instruments over the map: treasury, the victory race, research and the menu across the top,
// strategic supplies down the left edge, and one chip, red for a city under attack and amber for an army closing on it (02-spec.md, section 5).
import { useMemo, type ReactNode } from 'react';
import { endTurn } from '../../gameOutcome';
import { pointsAvailable } from '../../pointsAvailable';
import { techName } from '../../data';
import { hoardReadout } from '../../factionReadouts';
import { feel } from '../../feel';
import { effectiveResearchQueue, researchGoal } from '../../orders';
import { freeTechGrant, freeTechTarget, techCount } from '../../goalActions';
import { holdWhen, holdWords } from '../../raceView';
import { isGodView, isReadOnlyObserver, useGame } from '../../store';
import type { PlayerView } from '../../types';
import { unlockEntryArt } from '../../unlockArt';
import { isScoreGame, myScoreRow, ordinal, scoreChip, scoreTurnLimit, teamScores, thousands } from '../../score';
import { buildVpModel, UNMET_NAME } from '../../vpModel';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS } from '../../ui/forecastWarnings';
import { queueSchedule, researchProgress, treatisePause, unpaidTreatise, withOrderedTreatise } from '../../ui/eraResearch';
import { Amounts } from '../../ui/Amounts';
import { BreakdownTable, Icon, Tip, YieldIcon } from '../../ui/index';
import { signed } from '../../ui/bits';
import { pendingSpend } from '../../ui/productionPurchases';
import { TradeAlertPill } from '../shared';
import { chipSupplies, industryChips, supplyChip, SupplyIcon } from '../../ui/SupplyChips';
import { isIndustryMode, showIndustryChips, showMachinesChip, showMunitionsChip, showSteelChip } from '../../industry';
import { techCardUnlocks } from '../../ui/techCardUnlocks';
import { useCityAlarms } from '../../ui/useCityAlarms';
import { compactNumber, tinyNumber } from '../kit/format';

function Treasury({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const e = view.economy;
  const gold = pendingSpend(view, orders, errors).gold;
  const queued = e.gold - gold;
  const bankruptcy = readOnly ? null : bankruptcyWarning(view);
  const warn = !!bankruptcy && !!e.bankruptcy;
  // The Inca keep no treasury: their plaque shows Science instead.
  const inca = view.players.find((p) => p.id === view.me)?.faction === 'Inca';
  if (inca) return (
    <Tip className="m-fl m-plq m-treasury" content={<BreakdownTable b={e.science_per_turn} title="Science per turn" />} summary={`Science per turn: ${e.science_per_turn.total}`}>
      <YieldIcon k="science" size={18} /><b className="m-pos" data-celebration-counter="science">{signed(e.science_per_turn.total)}</b>
    </Tip>
  );
  // Switzerland's Reserve is this same Gold: the plaque adds its target after the figure and the share as a hairline,
  // ringed green once held, rather than a second plaque repeating the coin and the figure.
  const hoard = hoardReadout(view, gold);
  const share = hoard ? Math.min(100, Math.round(100 * hoard.value / Math.max(1, hoard.target))) : 0;
  return (
    <Tip className={`m-fl m-plq m-treasury${warn ? ' warn' : ''}${hoard ? ' hoard' : ''}${hoard?.held ? ' held' : ''}`}
      summary={`Gold ${gold}, ${signed(e.gold_per_turn.total)} a turn${hoard ? `. ${hoard.label}${hoard.held ? ', held' : ''}` : ''}`}
      content={<>
        {warn && <><div><Amounts text={bankruptcy!} /></div><BreakdownTable b={e.bankruptcy!.gold} title="Next turn Gold before bankruptcy" /><div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}
        {hoard && <div className="bd" data-testid="reserve-note">
          <div className="bd-title">The Reserve{hoard.vp > 0 && ` · +${hoard.vp} VP`}</div>
          <p className="m-reserve-rule">{hoard.rule}.</p>
          <div className="bd-row"><span>{hoard.held ? 'Held' : 'In your treasury'}</span><span>{hoard.value.toLocaleString('en-US')} / {hoard.target.toLocaleString('en-US')}</span></div>
        </div>}
        <BreakdownTable b={e.gold_per_turn} title="Gold per turn" />
        {queued > 0 && <div className="bd-note" data-testid="queued-gold-note">Treasury {e.gold} · queued this turn −{queued} · left to spend {gold}</div>}
        <div className="bd-note"><Amounts text={`Science ${signed(e.science_per_turn.total)} a turn.`} /></div>
        <div className="bd-note" data-testid="desert-note">If your treasury cannot pay your upkeep, a unit deserts.</div>
      </>}>
      {warn && <Icon name="ui-alert" size={14} label="Treasury warning" />}
      <YieldIcon k="gold" size={18} />
      <b data-celebration-counter="gold"><span className="m-full">{compactNumber(gold)}</span><span className="m-tiny">{tinyNumber(gold)}</span></b>
      {hoard && <span className="m-of" data-testid="gold-hoard-readout">/{tinyNumber(hoard.target)}</span>}
      {hoard && <i className="m-hoard-line" aria-hidden="true" style={{ ['--m-done' as string]: `${share}%` }} />}
      <span className={`m-inc ${e.gold_per_turn.total < 0 ? 'm-neg' : 'm-pos'}`}>{signed(e.gold_per_turn.total)}</span>
    </Tip>
  );
}

function Race({ view }: { view: PlayerView }) {
  // Someone watching AI empires, or on after their own fell, has no side: the pill is the leader's alone.
  const watching = useGame((s) => s.observer.active || s.spectator.unlocked);
  const model = useMemo(() => buildVpModel(view, { neutral: watching }), [view, watching]);
  const mine = model.rows.find((row) => row.isMine);
  const leader = model.rows[0];
  const holder = !view.finished && !view.continued_after_victory ? model.holds[0] : undefined;
  const rival = holder ?? (mine?.rank !== 1 ? leader : undefined);
  const member = rival && !rival.unmet ? rival.members[0] : undefined;
  const seal = rival && !rival.isMine ? <span className="m-seal">{member ? <Icon name={`faction-${member.faction.toLowerCase()}`} size={15} /> : '?'}</span> : null;
  const score = mine ? `you ${mine.vp} of ${mine.target} VP; ` : '';
  // An Age card the top bar's chip would count (it scores this turn, and paying is not risky now): an accent dot on the pill
  // (the Race page's row says what and has Pay).
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const card = !readOnly && !view.finished && !view.continued_after_victory && pointsAvailable(view, orders, errors).sources.some((s) => s.kind === 'age');
  // Blitz: the chip is the race for the highest score, so it shows my score and rank, not my VP.
  const scoring = isScoreGame(view) && !holder;
  const rows = useMemo(() => (scoring ? teamScores(view, { neutral: watching }) : []), [scoring, view, watching]);
  const me = myScoreRow(rows);
  const top = watching ? rows[0] : undefined;
  // A watcher's pill has only the leader's crest, so its spoken label says who that is (an unmet one stays unknown).
  const rowOf = (team: number) => model.rows.find((r) => r.team === team);
  const nameOf = (team: number) => { const r = rowOf(team); return !r || r.unmet ? UNMET_NAME : r.label; };
  const living = rows.filter((r) => r.alive);
  const status = holder ? holdWords(holder)
    : `leader ${watching && leader ? `${nameOf(leader.team)}, ` : ''}${leader?.vp ?? 0} of ${leader?.target ?? 0} VP`;
  // The chip shows a rival's seal, not its name, so it always says "wins": "win in 4 turns" would read as your own.
  return (
    <button type="button" className={`m-fl m-plq m-race${holder ? ' hold' : ''}`} data-advisor-target="race" data-overlay-slot="victory-race"
      aria-label={top ? `Score: leader ${nameOf(top.team)}, ${thousands(top.score)}` : scoring && me ? `Score: ${thousands(me.score)}, ${ordinal(me.rank)} of ${living.length}. Leader ${thousands(rows[0]!.score)}.${card ? ' An Age card is ready to pay.' : ''}` : `Victory race: ${score}${status}${card ? '; an Age card is ready to pay' : ''}`} aria-haspopup="dialog" onClick={() => { useGame.getState().set({ vpExpanded: true }); feel.select(); }}>
      {top ? <><span className="m-seal">{rowOf(top.team)?.unmet ? '?' : <Icon name={`faction-${top.members[0]!.faction.toLowerCase()}`} size={15} />}</span><b aria-hidden="true" data-testid="score-chip">{thousands(top.score)}</b></> : scoring && me ? <><Icon name="vp" size={16} /><b aria-hidden="true" data-testid="score-chip">{scoreChip(me)}</b></> : holder ? <>{seal ?? <Icon name="vp" size={16} />}<span aria-hidden="true">{holder.isMine ? 'You win' : 'wins'} {holdWhen(holder.hold!.left)}</span></> : <>
        <Icon name="vp" size={16} />
        {mine && <span aria-hidden="true" data-celebration-counter="vp"><b>{mine.vp}</b><span className="m-of">/{mine.target}</span></span>}
        {rival && <>{mine && <span className="m-sep" aria-hidden="true" />}{seal}<b aria-hidden="true">{rival.vp}</b></>}
      </>}
      {card && <i className="m-dot" data-testid="race-pill-card" aria-hidden="true" />}
    </button>
  );
}

/** Blitz: "12/40", the turn out of the limit. The last five turns wear the plaque's warning ring. */
function TurnCounter({ view }: { view: PlayerView }) {
  const limit = view.turn_limit ?? scoreTurnLimit();
  const shown = endTurn(view);
  const last = shown > limit - 5;
  return <span className={`m-fl m-plq m-limit${last ? ' warn' : ''}`} role="img" aria-label={`Turn ${shown} of ${limit}`} data-testid="turn-counter">
    <b aria-hidden="true">{shown}<span className="m-of">/{limit}</span></b>
  </span>;
}

function Research({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const queue = effectiveResearchQueue(orders, view.research);
  const tech = queue[0];
  // With nothing queued, a goal fills the queue when the turn ends: nothing to choose.
  const goal = researchGoal(orders, view.research);
  const forecastView = withOrderedTreatise(view, orders, errors);
  const turns = tech ? queueSchedule(forecastView.research, queue, view.economy.science_per_turn.total, view.turn, unpaidTreatise(forecastView))[0]?.turns : undefined;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const art = useMemo(() => {
    if (!tech || !faction) return null;
    for (const entry of techCardUnlocks(view.research, tech, faction)) {
      const url = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 64);
      if (url) return url;
    }
    return null;
  }, [view.research, tech, faction]);
  const r = view.research;
  const done = tech && tech === r.current && r.cost ? Math.min(1, Math.max(0, researchProgress(forecastView) / r.cost)) : 0;
  const C = 2 * Math.PI * 18;
  // A Treatise being written takes all Science: the ring greys and the badge counts the turns until research resumes.
  const pause = tech ? treatisePause(forecastView) : null;
  // Free technologies to choose (a decision the turn waits for): the badge becomes a gilt Free and the tap opens the choice.
  const grant = freeTechGrant(view, orders);
  const free = !readOnly && !view.finished && !!grant.free && !grant.ordered;
  const industry = isIndustryMode(view);
  const label = free ? `Research: choose ${techCount(freeTechTarget(view))}, free` : pause ? `Research paused for your Treatise${pause.resumes ? `, resumes turn ${pause.resumes}` : ''}: ${techName(tech!, industry)}`
    : tech ? `Research: ${techName(tech, industry)}${turns == null ? '' : `, ${turns} ${turns === 1 ? 'turn' : 'turns'}`}` : goal ? `Research: heading for ${techName(goal, industry)}` : readOnly ? 'Research: idle' : 'Research: choose a technology';
  return (
    <button type="button" className="m-fl m-med m-research" data-advisor-target="research" aria-label={label} aria-haspopup="dialog"
      onClick={() => { useGame.getState().set(free ? { freeTechsOpen: true } : { techOpen: true }); feel.select(); }}>
      {art ? <img src={art} alt="" width={28} height={28} draggable={false} /> : <Icon name="milestone-six-techs" size={20} />}
      {tech && <svg className="m-ring" viewBox="0 0 40 40" aria-hidden="true">
        <circle cx="20" cy="20" r="18" fill="none" stroke="var(--panel-3)" strokeWidth="3" />
        <circle cx="20" cy="20" r="18" fill="none" stroke={pause ? 'var(--muted)' : 'var(--y-science)'} strokeWidth="3" strokeDasharray={`${done * C} ${C}`} />
      </svg>}
      {free ? <i className="m-badge free" aria-hidden="true" data-testid="research-free-badge">Free</i>
        : pause ? <i className="m-badge" aria-hidden="true"><svg width="7" height="9" viewBox="0 0 7 9" style={{ marginRight: pause.turns != null ? 2 : 0 }}><path d="M1 0v9M6 0v9" stroke="currentColor" strokeWidth="2" /></svg>{pause.turns ?? ''}</i>
        : tech ? turns != null && <i className="m-badge" aria-hidden="true">{turns}</i> : !readOnly && !goal && <i className="m-badge alert" aria-hidden="true">!</i>}
    </button>
  );
}

function SupplyRail({ view, chips, ind, extras }: { view: PlayerView; chips: ReturnType<typeof chipSupplies>; ind: ReturnType<typeof industryChips> | null; extras?: ReactNode }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const hasCoins = chips.length > 0 || Boolean(ind);
  return (
    <div className="m-rail">
      {extras && <div className="m-extras">{extras}</div>}
      {hasCoins && <div className={`m-coins${ind ? ' has-ind' : ''}`}>
        {chips.map((s) => {
          const { name, short, missing, tip, summary, spare, supplied } = supplyChip(view, s, orders, errors);
          return <Tip key={s.resource} rich content={tip} summary={summary} className={`m-fl m-coin${short || missing ? ' short' : ''}`}>
            <span style={{ display: 'contents' }} role="img" aria-label={`${name}: ${spare} spare of ${supplied}`}>
              <SupplyIcon resource={s.resource} size={24} />
              <i className="m-badge" data-testid={`supply-${s.resource}`} data-spare={spare}>{spare}</i>
            </span>
          </Tip>;
        })}
        {ind && <>
          {showSteelChip(view) && <Tip key="Steel" rich content={ind.steel.tip} summary={ind.steel.summary} className={`m-fl m-coin${ind.steel.short ? ' short' : ''}`}>
            <span style={{ display: 'contents' }} role="img" aria-label={`Steel: ${ind.steel.spare} spare of ${ind.steel.supply} supplied`}>
              <SupplyIcon resource="Steel" size={24} />
              <i className="m-badge" data-testid="supply-Steel" data-spare={ind.steel.spare}>{ind.steel.spare}/{ind.steel.supply}</i>
            </span>
          </Tip>}
          {showMunitionsChip(view) && <Tip key="Munitions" rich content={ind.munitions.tip} summary={ind.munitions.summary} className={`m-fl m-coin${ind.munitions.short ? ' short' : ''}`}>
            <span style={{ display: 'contents' }} role="img" aria-label={`Munitions: ${ind.munitions.spare} spare of ${ind.munitions.supply} supplied`}>
              <SupplyIcon resource="Munitions" size={24} />
              <i className="m-badge" data-testid="supply-Munitions" data-spare={ind.munitions.spare}>{ind.munitions.spare}/{ind.munitions.supply}</i>
            </span>
          </Tip>}
          {showMachinesChip(view) && <Tip key="Machines" rich content={ind.machines.tip} summary={ind.machines.summary} className={`m-fl m-coin${ind.machines.short ? ' short' : ''}`}>
            <span style={{ display: 'contents' }} role="img" aria-label={`Machines: ${ind.machines.spare} spare of ${ind.machines.supply} supplied`}>
              <SupplyIcon resource="Machines" size={24} />
              <i className="m-badge" data-testid="supply-Machines" data-spare={ind.machines.spare}>{ind.machines.spare}/{ind.machines.supply}</i>
            </span>
          </Tip>}
        </>}
      </div>}
    </div>
  );
}

function Alarm() {
  const alarms = useCityAlarms();
  const first = alarms[0];
  if (!first) return null;
  const more = alarms.length - 1;
  return (
    <button type="button" className={`m-fl m-alarm${first.kind === 'approach' ? ' approach' : ''}`} data-testid="mobile-alarm" onClick={() => { useGame.getState().select({ kind: 'city', id: first.cityId }, true); feel.select(); }}>
      <Icon name="ui-alert" size={15} />
      <span className="m-alarm-text">{first.kind === 'attack' ? `${first.name} under attack` : `Army closing on ${first.name}`}</span>{' '}
      {more > 0 && <span className="m-alarm-more">· +{more}</span>}
    </button>
  );
}

/** `menu` is the menu medallion's content and `extras` any faction readouts for the supply rail (both still the game's own until rebuilt). */
export function Hud({ menu, extras }: { menu: ReactNode; extras?: ReactNode }) {
  const view = useGame((s) => s.views?.[s.seat]);
  const godView = useGame(isGodView);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  if (!view) return null;
  // God view is nobody's: no one empire's Gold, Research or supplies (as on the desktop bar). Research is in the menu.
  const chips = godView ? [] : chipSupplies(view);
  const ind = !godView && showIndustryChips(view) ? industryChips(view, orders, errors) : null;
  return <>
    <header className="m-top" data-overlay-slot="top-bar">
      {!godView && <Treasury view={view} />}
      <Race view={view} />
      <span className="m-grow" />
      {isScoreGame(view) && <TurnCounter view={view} />}
      {!godView && <Research view={view} />}
      <span className="m-menu-slot">{menu}</span>
    </header>
    <SupplyRail view={view} chips={chips} ind={ind} extras={extras} />
    <span style={(chips.length || ind) ? undefined : { ['--m-alarm-left' as string]: '8px' }}><Alarm />{!godView && <TradeAlertPill view={view} />}</span>
  </>;
}
