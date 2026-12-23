// The turn's alarms on a phone (docs/design/phone-native/02-spec.md, section 11, "War and peace"): a war declared on you,
// a treaty broken, a lost city, an Alliance formed or ended, a team nearing victory. Each is the war and peace plate
// (`WarPeacePlate.tsx`'s frame): the rival's painting fading into paper, what happened as the kicker, the headline, what
// it means now as icon rows, each side's army points for a war or a lost city, then the dock: a quiet second answer and
// the one filled primary (`Show on map`, `See the race`, `Declare War`, red). It comes before the turn's story and the
// report, once per seat, exactly as the desktop leader screen (`celebrate/AlarmScreen.tsx`); the queue, the closing and
// the primary are `alarmFlow.ts`, shared with it. The × over the painting closes every alarm this turn, as Escape does.
import { useEffect, useRef, useState } from 'react';
import { alarmDiplomacyTeam, closeAlarm, dismissAllAlarms, useAlarmPrimary, useAlarmQueue } from '../../../alarmFlow';
import { alarmHeadline, alarmKicker, holdSubline, keepWhole, phoneAlarmFacts, RACE_LABELS, threatFrom, type Alarm } from '../../../celebrate/alarms';
import { feel } from '../../../feel';
import { isReadOnlyObserver, useGame } from '../../../store';
import type { PlayerView } from '../../../types';
import { Amounts } from '../../../ui/Amounts';
import { VpTrack } from './parts';
import { Plate, Row } from './WarPeacePlate';
import './race.css';

/** Keys wait this long after the plate appears, so a Return (ending the turn) or an Esc (skipping the fights) already on its way can't act on it. */
const ARM_MS = 600;

/** Whether another full-screen surface is up (a page, a plate, a dialog): an alarm waits for it to close. */
function useOtherOverlay(): boolean {
  const check = () => !!document.querySelector('dialog[open], [data-game-overlay]:not([data-testid="alarm-plate"])');
  const [open, setOpen] = useState(check);
  useEffect(() => {
    const observer = new MutationObserver(() => setOpen(check()));
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    setOpen(check());
    return () => observer.disconnect();
  }, []);
  return open;
}

export function AlarmLayer() {
  const { alarms, pending, view } = useAlarmQueue();
  const readOnly = useGame(isReadOnlyObserver);
  const covered = useOtherOverlay();
  const primary = useAlarmPrimary(view, alarms, pending.length);
  const top = alarms[0];
  if (readOnly || covered || !view || !top || !primary || view.finished) return null;
  return <AlarmPlate key={`${top.kind}:${top.team}:${top.events[0] ?? ''}`} view={view} alarms={alarms} pendingCount={pending.length} primary={primary} />;
}

const FACT_ICON = { bad: 'ui-alert', good: 'ui-check', neutral: 'fortify' } as const;

function AlarmPlate({ view, alarms, pendingCount, primary }: { view: PlayerView; alarms: Alarm[]; pendingCount: number; primary: NonNullable<ReturnType<typeof useAlarmPrimary>> }) {
  const go = useRef<HTMLButtonElement>(null);
  const armed = useRef(false);
  const top = alarms[0]!;
  const lead = [top, ...(top.coalition ?? [])];
  const rest = alarms.filter((a) => !lead.includes(a));
  const hold = top.kind === 'victoryHold' ? top.hold : null;
  const race = top.kind === 'victoryHold' || top.kind === 'victoryNear';
  const war = top.kind === 'war' || top.kind === 'warByYou';
  const fighting = war || top.kind === 'cityLost';
  const diplomacy = alarmDiplomacyTeam(top);
  // What it means now: at most three rows, ranked before the cut (no rules, no line that says the headline again), so
  // the plate fits a 320 px phone whole.
  const facts = phoneAlarmFacts(view, top);
  const threat = fighting ? threatFrom(view, top.team) : null;
  const allies = top.coalition?.map((a) => a.team) ?? [];
  useEffect(() => {
    // The primary takes the focus (after the frame gave it to its ×); keys act on it only once armed.
    go.current?.focus({ preventScroll: true });
    const timer = setTimeout(() => { armed.current = true; }, ARM_MS);
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Enter' && e.key !== 'Escape') return;
      if (e.key === 'Enter' && armed.current && (e.target as HTMLElement | null)?.closest?.('button')) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (e.repeat || e.isComposing) return;
      if (!armed.current) return;
      if (e.key === 'Escape') dismissAllAlarms(pendingCount);
      else primary.act();
    };
    window.addEventListener('keydown', key, true);
    return () => { clearTimeout(timer); window.removeEventListener('keydown', key, true); };
  }, [pendingCount, primary]);
  const later = () => dismissAllAlarms(pendingCount);
  const second = primary.hostile ? { label: 'Continue', act: () => closeAlarm(pendingCount) }
    : diplomacy !== null ? { label: 'Diplomacy', act: () => { closeAlarm(pendingCount); useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: diplomacy, reportOpen: false }); } }
    : null;
  const headline = alarmHeadline(view, lead, RACE_LABELS);
  return <Plate view={view} team={top.team} label={headline} title={headline} testId="alarm-plate" kicker={<span className={war || top.kind === 'cityLost' || top.kind === 'breach' || (race && hold?.held !== 0 && (top.hold ?? top.near)?.stance === 'rival') ? 'm-neg' : 'm-alarm-kick'}>{alarmKicker(top)}</span>}
    className={`m-alarm-plate${race ? ' m-alarm-race' : ''}`} plain={!fighting} armyTeams={allies} onLater={later} laterLabel={rest.length ? 'Close every alarm' : 'Close'}
    dock={<>
      {second && <button type="button" className="m-btn grow" data-testid="alarm-second" onClick={() => { feel.select(); second.act(); }}>{second.label}</button>}
      <button ref={go} type="button" className={`m-btn pri grow${primary.hostile ? ' m-war-go' : ''}`} data-testid="alarm-primary" onClick={() => { feel.select(); primary.act(); }}>{primary.label}</button>
    </>}>
    {hold && hold.held > 0 && <div className="m-alarm-hold" data-testid="alarm-hold">
      <p>{holdSubline(top)}</p>
      <span className="m-alarm-count"><VpTrack vp={hold.held} target={hold.needed} mine={hold.stance === 'self'} ink={hold.stance === 'rival' ? 'var(--bad)' : undefined} />
        <b>{hold.held} of {hold.needed}</b> turns held</span>
    </div>}
    <ul className="m-war-rows" aria-label="What it means now" data-testid="alarm-facts">
      {facts.map((f, i) => <Row key={i} icon={race && f.tone === 'neutral' ? 'vp' : FACT_ICON[f.tone]} bad={f.tone === 'bad'}>{f.strong ? <b><Amounts text={f.text} /></b> : <Amounts text={f.text} />}</Row>)}
      {threat?.summary && <Row icon="unit-spearman" bad={war}>{threat.summary}{threat.nearest ? ` · ${threat.nearest.text}` : ''}</Row>}
    </ul>
    {rest.length > 0 && <p className="m-vr-why" data-testid="alarm-next">Next: {rest.map((a) => keepWhole(a.line.text)).slice(0, 2).join(' · ')}{rest.length > 2 ? ` and ${rest.length - 2} more` : ''}</p>}
  </Plate>;
}
