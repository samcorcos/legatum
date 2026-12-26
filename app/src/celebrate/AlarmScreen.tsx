import { useEffect, useId, useRef, useState } from 'react';
import { Crest } from '../brand/ornaments';
import { FACTION_INFO, factionName } from '../data';
import { empireMembers, empireTitle, unmetTeam } from '../empires';
import { EmpireCrest } from '../ui/vpParts';
import { useGame } from '../store';
import { playerColor, playerInk } from '../theme';
import type { Hex, PlayerView, TeamId } from '../types';
import { Kbd } from '../ui/bits';
import { Amounts } from '../ui/Amounts';
import { PortraitFrame } from '../ui/premium';
import { Ribbon } from '../ui/premium';
import { eraArt, worldEra } from './eraArt';
import { PlayerBadge } from '../ui/PlayerBadge';
import { closeTips } from '../ui/Tip';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { useReducedMotion } from '../ui/useReducedMotion';
import { useCombatFx } from '../feel';
import { alarmFacts, alarmFocus, alarmHeadline, alarmKicker, holdSubline, keepWhole, threatFrom, type Alarm } from './alarms';
import { alarmDiplomacyTeam, closeAlarm, dismissAllAlarms, useAlarmPrimary, useAlarmQueue } from '../alarmFlow';
import { AlarmToneMark, HoldDetail, NearDetail } from './HoldDetail';
import './alarm.css';
import './hold.css';

/** Keys wait this long after the screen appears, so a Return (ending the turn) or an Esc (skipping the fights) already on its way can't close it. */
const ALARM_ARM_MS = 600;

export type AlarmPhase = 'idle' | 'arming' | 'armed';

/**
 * Civ 6's leader screen for the moments a player must never miss (playtest 6): a war declared on
 * your team, and lighter versions for a treaty broken against you, a lost city and an ally's war.
 * It comes after your fights have played (`alarmFlow.ts::useAlarmQueue`) and before the celebrations, once per local seat. One primary action
 * (Return) closes it and centres the map on the threat; Esc closes it where it is.
 */
export function AlarmScreen() {
  const { alarms, pending, view } = useAlarmQueue();
  const reducedMotion = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const motionOff = reducedMotion || !animationsOn;
  const touch = useCoarsePointer();
  const primary = useRef<HTMLButtonElement>(null);
  const focusBefore = useRef<HTMLElement | null>(null);
  const [phase, setPhaseState] = useState<AlarmPhase>('idle');
  // The key handler reads the ref synchronously so a Return pressed between the timer firing
  // and React committing never meets a stale disarmed handler.
  const phaseRef = useRef<AlarmPhase>('idle');
  const setPhase = (next: AlarmPhase) => { phaseRef.current = next; setPhaseState(next); };
  const armed = phase === 'armed';
  const [actionOpen, setActionOpen] = useState(false);
  const title = useId();
  // A turn may resolve while a player is still using a dialog or another decision screen.
  // Wait for that action to finish before presenting the next turn's story or taking focus.
  useEffect(() => {
    const check = () => setActionOpen(!!document.querySelector('dialog[open], [data-game-overlay]:not([data-testid="alarm-screen"])'));
    const observer = new MutationObserver(check);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    check();
    return () => observer.disconnect();
  }, []);
  const up = alarms.length > 0 && !!view && !actionOpen;
  // Re-arm only when the set of alarms really changes, not when the view object is replaced.
  const alarmKey = alarms[0] ? `${alarms[0].kind}:${alarms[0].team}:${alarms[0].events[0]}` : '';

  // Stepping a pending alarm advances only `alarmStep`/`alarmSeen`, preserving any queued `holdReopen`.
  const close = (to?: Hex | null) => {
    if (pending.length) {
      const game = useGame.getState();
      const seat = game.seat;
      const step = (game.alarmStep[seat] ?? 0) + 1;
      const total = game.report?.alarms?.[seat]?.length ?? 0;
      const alarmSeen = step >= total && !game.alarmSeen.includes(seat) ? [...game.alarmSeen, seat] : game.alarmSeen;
      game.set({ alarmStep: { ...game.alarmStep, [seat]: step }, alarmSeen });
      if (to) { game.set({ reportOpen: false }); game.jumpTo(to); }
    } else {
      closeAlarm(0, to);
    }
  };
  // One Escape always returns the player to the turn, even if several stories queued up.
  const dismissAll = () => dismissAllAlarms(pending.length);
  // Jumping from an upcoming ("Coming next") alarm dismisses the pending queue so the target hex or race isn't immediately covered by the next alarm.
  const dismissPendingAndJump = (to?: Hex | null) => {
    if (pending.length) {
      const game = useGame.getState();
      const seat = game.seat;
      const total = game.report?.alarms?.[seat]?.length ?? 0;
      const alarmSeen = game.alarmSeen.includes(seat) ? game.alarmSeen : [...game.alarmSeen, seat];
      game.set({ alarmStep: { ...game.alarmStep, [seat]: total }, alarmSeen });
      if (to) { game.set({ reportOpen: false }); game.jumpTo(to); }
    } else {
      closeAlarm(0, to);
    }
  };
  const seeRace = () => { dismissPendingAndJump(); useGame.getState().set({ vpExpanded: true }); };
  const primaryAction = useAlarmPrimary(view, alarms, pending.length);
  const canDeclare = !!primaryAction?.hostile;
  const toArms = () => {
    if (!primaryAction) return;
    const savedReopen = pending.length > 0 ? useGame.getState().holdReopen : null;
    primaryAction.act();
    if (savedReopen && useGame.getState().holdReopen === null) {
      useGame.getState().set({ holdReopen: savedReopen });
    }
  };
  const actionsRef = useRef({ dismissAll, toArms });
  actionsRef.current = { dismissAll, toArms };

  useEffect(() => {
    // Disarmed while nothing is up, so a card shown again starts disarmed rather than inheriting `armed`.
    if (!up) {
      setPhase('idle');
      const raf = requestAnimationFrame(() => {
        const active = document.activeElement;
        if (focusBefore.current?.isConnected && (active === document.body || !active?.isConnected)) focusBefore.current.focus({ preventScroll: true });
        focusBefore.current = null;
      });
      return () => cancelAnimationFrame(raf);
    }
    if (!focusBefore.current) focusBefore.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    setPhase('arming');
    primary.current?.focus({ preventScroll: true });
    const timer = setTimeout(() => setPhase('armed'), ALARM_ARM_MS);
    return () => clearTimeout(timer);
  }, [up, alarmKey]);

  useEffect(() => {
    if (!up) return;
    // Capture phase, ahead of the game's own keys: nothing under this screen may act on them.
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' && e.key !== 'Escape') return;
      const onControl = e.key === 'Enter' && (e.target as HTMLElement | null)?.closest?.('button, a[href]');
      const isArmed = phaseRef.current === 'armed';
      if (onControl && isArmed) return; // A focused control takes its own Return.
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat || e.isComposing) return;
      // Escape waits too: the fight strip before it offers Skip Esc, so a second Esc must not close it unseen.
      if (!isArmed) return;
      if (e.key === 'Escape') { actionsRef.current.dismissAll(); return; }
      if (e.key === 'Enter') actionsRef.current.toArms();
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [up]);

  const top = alarms[0];
  if (!up || !view || !top) return null;
  // Wars, and teams starting their win countdown, each lead as a group; anything else leads alone.
  const lead = [top, ...(top.coalition ?? [])];
  const rest = alarms.filter((a) => !lead.includes(a));
  const isHold = top.kind === 'victoryHold';
  const isNear = top.kind === 'victoryNear';
  const isRace = isHold || isNear;
  const stance = (top.hold ?? top.near)?.stance;
  const nearCity = isNear ? view.cities.find((c) => c.visible && empireMembers(view, top.team).some((p) => p.id === c.owner)) : undefined;
  // A hold that has ended is nothing to act on: plain ink and no rays, not the live hold's red or green.
  const ended = top.hold?.held === 0;
  const variant = top.kind === 'war' ? 'war' : isRace ? `hold hold-${ended ? 'ended' : stance}` : ['peace', 'alliance', 'callJoined'].includes(top.kind) ? 'ally' : 'loss';
  const leadTeams = lead.map((a) => a.team);
  const members = leadTeams.flatMap((t) => empireMembers(view, t));
  const crest = members.length > 2 ? 84 : members.length > 1 ? 112 : 164;
  const portraits = members.length <= 2;
  const single = leadTeams.length === 1 && members.length === 1 ? members[0] : null;
  // An empire you haven't met (only a race alarm can be about one): a "?" disc, no portrait, people or motto.
  const hidden = unmetTeam(view, top.team);
  const primaryLabel = primaryAction?.label ?? 'Continue';
  const diplomacyTeam = alarmDiplomacyTeam(top);

  const art = eraArt(worldEra(view, single?.era ?? members[0]?.era ?? 1));
  return <div className={`alarm-screen ${variant}${motionOff ? ' reduced' : ''}`} role="alertdialog" aria-modal="true" aria-labelledby={title}
    data-game-overlay data-testid="alarm-screen" data-armed={armed ? '' : undefined} data-alarm={top.kind}>
    {art && <div className="alarm-art" aria-hidden="true"><img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" /></div>}
    <div className="alarm-sheet">
      {/* Their standard in their map colour: the leader's framed portrait (crest pinned to it), or crests for a big team. */}
      <div className={`alarm-crests${portraits ? ` portraits ${members.length > 1 ? 'pair' : 'solo'}` : ''}`} aria-hidden="true" style={{ ['--pc' as string]: playerInk(members[0]?.id) }}>
        <span className="alarm-banner" />
        {!ended && <span className="alarm-rays" />}
        {hidden ? <span className="alarm-crest alarm-unknown"><EmpireCrest e={{ faction: members[0]?.faction ?? 'Rome', ink: 'var(--muted)', unmet: true }} size={crest} /></span> : members.map((m) => portraits
          ? <span key={m.id} className="alarm-crest alarm-leader" style={{ ['--pc' as string]: playerColor(m.id) }}>
            <PortraitFrame faction={m.faction} crestSize={members.length > 1 ? 36 : 46} crestColor={playerColor(m.id)}>
              <PlayerBadge id={m.id} />
            </PortraitFrame>
          </span>
          : <span key={m.id} className="alarm-crest" style={{ ['--pc' as string]: playerColor(m.id) }}>
            <Crest faction={m.faction} size={crest} color={playerColor(m.id)} />
            <PlayerBadge id={m.id} />
          </span>)}
      </div>
      <div className="alarm-title">
        <Ribbon tone={variant === 'war' || variant === 'loss' ? 'red' : ended ? 'ink' : 'gilt'} className="alarm-ribbon">{alarmKicker(top)}</Ribbon>
        <h1 id={title}>{keepWhole(alarmHeadline(view, lead))}</h1>
        {/* The full empire name only where it adds to the headline (a player's name, a shared faction). */}
        {!hidden && leadTeams.some((t) => empireTitle(view, t) !== empireMembers(view, t).map((p) => factionName(p.faction)).join(' & ')) &&
          <p className="alarm-empire">{leadTeams.map((t) => empireTitle(view, t)).join(' · ')}</p>}
        {isHold && lead.length === 1 && holdSubline(top) && <p className="alarm-hold-sub">{holdSubline(top)}</p>}
        {single && !isRace && <p className="alarm-motto">“{FACTION_INFO[single.faction].motto}”</p>}
      </div>
      <div className="alarm-actions">
        {/* Ink for a routine step; red only when the button itself is hostile (Declare war). */}
        <button ref={primary} className={`btn primary alarm-primary${canDeclare ? ' hostile' : ''}`} onClick={toArms}>
          {primaryLabel}{!touch && <Kbd>Return</Kbd>}
        </button>
        {(canDeclare || ended) && <button className="btn alarm-diplomacy" onClick={() => close()}>Continue</button>}
        {nearCity && !hidden && <button className="btn alarm-diplomacy" onClick={() => close(nearCity.pos)}>Show on map</button>}
        {top.kind === 'warByYou' && <button className="btn alarm-diplomacy" onClick={() => close(alarmFocus(view, [top]))}>Show on map</button>}
        {diplomacyTeam !== null && <button className="btn alarm-diplomacy" onClick={() => {
          close();
          useGame.getState().set({ diplomacyOpen: true, diplomacyTeam, reportOpen: false });
        }}>Open diplomacy</button>}
      </div>
      <div className="alarm-body">
        {isNear ? <NearDetail alarm={top} view={view} />
          : isHold
          ? lead.map((a) => <HoldDetail key={a.team} alarm={a} view={view} named={lead.length > 1} />)
          : lead.map((a, i) => <AlarmDetail key={`${a.kind}:${a.team}`} alarm={a} view={view} named={lead.length > 1} shared={i > 0 && !!top.coalition} onShow={close} />)}
        {rest.length > 0 && <section className="alarm-also" aria-label="Also this turn">
          <h2>Coming next · {rest.length} moment{rest.length === 1 ? '' : 's'}</h2>
          <ul>{rest.map((a) => <li key={`${a.kind}:${a.team}:${a.events[0]}`} className={`alarm-fact ${a.line.tone}`}>
            <AlarmToneMark tone={a.line.tone} />{a.line.text}
            {a.kind === 'victoryHold' || a.kind === 'victoryNear' ? <button className="link alarm-show" onClick={seeRace}>See the race</button>
              : (a.city?.pos ?? a.line.at) && <button className="link alarm-show" onClick={() => dismissPendingAndJump(a.city?.pos ?? a.line.at)}>Show on map</button>}
          </li>)}</ul>
        </section>}
      </div>
    </div>
  </div>;
}

/** What it means now, and where they are. `shared`: a coalition member after the first, whose War facts the first block already states. */
function AlarmDetail({ alarm: a, view, named, shared = false, onShow }: { alarm: Alarm; view: PlayerView; named: boolean; shared?: boolean; onShow: (to: Hex) => void }) {
  const threat = threatFrom(view, a.team);
  const name = (t: TeamId) => empireTitle(view, t);
  const facts = alarmFacts(view, a, shared);
  const showForces = a.kind === 'war' || a.kind === 'warByYou' || a.kind === 'cityLost';
  return <section className="alarm-block" aria-label={named ? name(a.team) : undefined}>
    {named && <h2 className="alarm-block-head" style={{ ['--pc' as string]: playerColor(empireMembers(view, a.team)[0]?.id) }}>{name(a.team)}</h2>}
    <div className={`alarm-cols${showForces && facts.length ? '' : ' single'}`}>
      {facts.length > 0 && <div>
        <h3>What it means now</h3>
        <ul className="alarm-facts">{facts.map((f, i) => <li key={i} className={`alarm-fact ${f.tone}${f.strong ? ' strong' : ''}`}><AlarmToneMark tone={f.tone} /><span className="alarm-fact-text"><Amounts text={f.text} /></span></li>)}</ul>
      </div>}
      {showForces && <div>
        <h3>Where they are</h3>
        <dl className="alarm-where">
          {a.city && <><dt>Your lost city</dt><dd><span>{a.city.name}</span>
            <button className="link alarm-show" onClick={() => onShow(a.city!.pos)}>Show on map</button></dd></>}
          <dt>Forces in sight</dt>
          <dd>{threat.summary ? <span><b>{threat.summary}</b>{threat.nearest && <small>{threat.nearest.text}</small>}</span> : <span>None in sight</span>}
            {threat.nearest && <button className="link alarm-show" onClick={() => onShow(threat.nearest!.at)}>Show on map</button>}</dd>
          <dt>Nearest city</dt>
          <dd>{threat.city ? <span>{threat.city.text}</span> : <span>Not found yet</span>}
            {threat.city && <button className="link alarm-show" onClick={() => onShow(threat.city!.at)}>Show on map</button>}</dd>
        </dl>
      </div>}
    </div>
  </section>;
}
