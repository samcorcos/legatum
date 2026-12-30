// Two decisions about a War on the negotiating table: an ally's call to arms, and declaring one yourself. Nothing to
// trade, so the tray says what happens and asks.
import { useEffect, useMemo, useRef, type ReactNode } from 'react';
import { WAR_REPLY } from '../celebrate/greetings';
import { withLocalDiplomacy } from '../diplomacy';
import { callHeadline, callLines, callOutlook, respondToCall } from '../diplomacyTerms';
import { empireMembers, empireTitle, unmetTeam } from '../empires';
import { possessiveName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { useGame } from '../store';
import type { PlayerView, TeamId, WarCall } from '../types';
import { Icon } from '../ui/bits';
import { Terms } from '../ui/DiplomacyPanel';
import { keepNameTogether } from '../ui/nameWrap';
import { armyRows, warFacts, warPlateTerms } from '../warPlate';
import { plannedView, replyAction, ReplyActs, sentence } from './offer';
import { Act, Answer, ArmyStat } from './parts';
import { Face, Table, tableName } from './Table';
import { meetingCities } from './tableMap';

/** Every empire this War brings in, with its army points. */
function Muster({ view, team, extras }: { view: PlayerView; team: TeamId; extras: readonly TeamId[] }) {
  const rows = armyRows(view, team, [...extras]);
  if (!rows) return null;
  return <div className="nt-muster" aria-label="Army points" role="group">{rows.map((r, i) => <span key={r.team} className={i ? '' : 'you'}>
    {i > 0 ? <Face view={view} team={r.team} size={34} /> : <Icon name="ui-tally-battle" size={20} />}<span><b>{r.name}</b><small>{thousands(r.points)} army points</small></span></span>)}</div>;
}

const Happens = ({ title, children }: { title: string; children: ReactNode }) => <section className="nt-side nt-happens" aria-label={title}><h3>{title}</h3><div className="nt-lines">{children}</div></section>;

/** An ally's call to arms: join their war, or decline and keep the Alliance. */
export function CallTable({ view, call, close }: { view: PlayerView; call: WarCall; close(): void }) {
  const orders = useGame((s) => s.orders), humans = useGame((s) => s.humans), errors = useGame((s) => s.errors);
  const planned = withLocalDiplomacy(view, humans, orders, errors);
  const join = replyAction(view, call.id, true), decline = replyAction(view, call.id, false);
  const { ended, line } = callOutlook(call, view, planned, false);
  const ally = withThe(empireTitle(view, call.ally));
  const show = useMemo(() => meetingCities(view, call.target, call.ally), [view, call]);
  return <Table view={view} team={call.ally} label={callHeadline(call, view)} testId="peace-talks" tone="war" onClose={close}
    title={callHeadline(call, view)} titleId="answer-headline" facts={<span className="nt-fact">Call to arms</span>}
    scene={{ show }} us={<ArmyStat view={view} team={view.team} />} them={<ArmyStat view={view} team={call.ally} />}
    tray={<div className="nt-cols nt-war-cols" data-testid="answer-call">
      <Happens title={ended ? 'This war' : 'If you join'}>
        {!ended && <Terms items={callLines(call, view, planned)} className="nt-terms-list" />}
        <Muster view={view} team={call.target} extras={[call.ally, ...(join?.new_wars ?? []).map((w) => w.team)]} />
      </Happens>
      <section className="nt-answer-col" aria-label="Your answer">
        <Answer view={view} team={call.ally} head={line ?? `${upperFirst(ally)} declared this war.`}>Answer by turn {call.respond_by}. If you don’t answer, you decline.</Answer>
        {join?.blocked_reason && <p className="nt-blocked" data-testid="answer-blocked">Can’t join now: {sentence(join.blocked_reason)}</p>}
        <ReplyActs key={call.id} id={call.id} accept={ended ? undefined : join} decline={decline} acceptLabel={`Join ${possessiveName(ally)} war`} primary={!line}
          onAnswer={(a) => { close(); respondToCall(call, a, plannedView(view)); }} onLater={close} />
      </section>
    </div>} />;
}

/** Declaring War, the last step before it: what happens, who comes with whom, and a safe way out in focus. */
export function WarPlate({ view, team, attackText, confirmLabel = 'Declare War', allies = [], onConfirm, onClose }: {
  view: PlayerView; team: TeamId; attackText?: string; confirmLabel?: string; allies?: TeamId[]; onConfirm(): void; onClose(): void;
}) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const terms = warPlateTerms(view, team, { attackText, allies, orders });
  const { action, lines, launch, armyTeams } = terms;
  const keep = useRef<HTMLButtonElement>(null);
  useEffect(() => { keep.current?.focus({ preventScroll: true }); }, [team]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
      if (e.key.toLowerCase() === 'd' || (e.key === 'Enter' && !(e.target instanceof Element && e.target.closest('button')))) {
        e.preventDefault(); e.stopPropagation(); onClose();
      }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [onClose]);
  const unmet = unmetTeam(view, team), them = tableName(view, team);
  const lead = unmet ? undefined : empireMembers(view, team)[0];
  const show = useMemo(() => meetingCities(view, team), [view, team]);
  const ok = !!action && !action.blocked_reason;
  return <Table view={view} team={team} label={`Declare War on ${them}?`} testId="war-takeover" tone="war" onClose={onClose}
    title={<>Declare War on {keepNameTogether(them)}?</>} facts={warFacts(view, team).map((f) => <span key={f} className="nt-fact">{f}</span>)}
    scene={{ show }} us={<ArmyStat view={view} team={view.team} />} them={<ArmyStat view={view} team={team} />}
    tray={<div className="nt-cols nt-war-cols">
      <Happens title="What happens">
        {launch && <p className="nt-bad" data-testid="war-coalition-launch"><Icon name="ui-alert" size={14} />{launch}</p>}
        {lines.map((line) => <p key={line}>{line}</p>)}
        {terms.offers.map((l) => <p key={l.text} data-testid="war-alliance-offer">{l.text}{l.cost ? <>: <b className="nt-cost">{l.cost}</b>.</> : '.'}</p>)}
        {terms.offersWaiver && <p data-testid="war-alliance-waiver">{terms.offersWaiver}</p>}
        {terms.pledge && <p data-testid="war-coalition-pledge">{terms.pledge}</p>}
        {armyTeams.length > 0 && <Muster view={view} team={team} extras={armyTeams} />}
      </Happens>
      <section className="nt-answer-col" aria-label="Your answer">
        {lead && <Answer view={view} team={team} head={<q>{WAR_REPLY[lead.faction]}</q>} />}
        {action?.blocked_reason && <p className="nt-blocked">{action.blocked_reason}</p>}
        {!action && <p className="nt-blocked">War is unavailable now.</p>}
        <div className="nt-acts">
          {ok && <Act primary onClick={onConfirm}>{confirmLabel}</Act>}
          <Act ref={keep} onClick={onClose}>Keep the Peace</Act>
        </div>
      </section>
    </div>} />;
}
