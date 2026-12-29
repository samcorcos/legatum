// War and peace as full-screen moments on the phone (docs/design/phone-native/02-spec.md, section 11; prototype screen
// `war`): the rival's painting fading into paper, where you stand now, the question, what happens as icon rows, each
// side's army points, then the two answers in the dock. Declaring War: `Keep the Peace` first with focus and `Declare
// War` as the one filled button, in red; the words are `warPlate.ts`, shared with the desktop plate. Opened by an
// empire page's Declare War, the race's coalition button and an attack on a city at Peace. Peace talks (an incoming
// Peace offer, opened once by `usePeaceOffer`): `Decline`, `Counter-offer` (the deal page on their terms) and `Accept` filled; the close control over
// the painting is Decide later.
import { useEffect, useRef, type ReactNode } from 'react';
import { largePortraitUrl } from '../../../brand/ornaments';
import { keepWhole } from '../../../celebrate/alarms';
import { queueDiplomacy, relationWith, withLocalDiplomacy } from '../../../diplomacy';
import { offerForecast, offerHeadline, type ForYou } from '../../../diplomacyTerms';
import { empireMembers, empireTitle, UNKNOWN_EMPIRE, unmetTeam } from '../../../empires';
import { feel } from '../../../feel';
import { peaceScope } from '../../../peaceScope';
import { withThe } from '../../../resources';
import { useGame } from '../../../store';
import type { Order, PeaceProposal, PlayerView, TeamId } from '../../../types';
import { armyRows, warFacts, warPlateTerms } from '../../../warPlate';
import { Icon } from '../../../ui/index';
import { UnitsInside, unitsInside } from '../../../ui/UnitsInside';
import { Portrait } from './parts';

/** "At Peace since turn 12", "Allied since turn 40", "At War since turn 8". */
function since(view: PlayerView, team: TeamId): string | null {
  if (unmetTeam(view, team)) return 'Not met yet';
  const r = relationWith(view, team);
  if (!r) return null;
  return `${r.state === 'Alliance' ? 'Allied' : `At ${r.state}`} since turn ${r.effective_turn}`;
}

/** Facts beyond the relation the kicker already states: cities each side holds that were the other's. */
const extraFacts = (view: PlayerView, team: TeamId) => warFacts(view, team).filter((f) => !f.startsWith('At War since'));

/** One consequence as an icon row: a cost on the red disc, a gain or a plain fact on the quiet one. */
export function Row({ icon, bad, children, testId }: { icon: string; bad?: boolean; children: ReactNode; testId?: string }) {
  return <li data-testid={testId}><span className={`m-row-art m-emblem${bad ? ' bad' : ''}`}><Icon name={icon} size={18} /></span><span>{children}</span></li>;
}

/** The war and peace plate's frame, shared with the alarm plate (`AlarmPlate.tsx`, a war declared on you and the turn's
 *  other alarms). */
export function Plate({ view, team, label, title, testId, children, dock, onLater, armyTeams = [], kicker: kickerText, plain, laterLabel = 'Decide later', className }: {
  view: PlayerView; team: TeamId; label: string; title: string; testId: string; children: ReactNode; dock: ReactNode;
  /** Allies whose armies count on the rival's side. */
  armyTeams?: TeamId[];
  /** Peace talks: a close control over the painting (Decide later). The war plate's way out is Keep the Peace. */
  onLater?: () => void;
  /** In place of the relation since when ("At Peace since turn 12"). */
  kicker?: ReactNode;
  /** No army points and no cities-held line (an alarm that is not about fighting). */
  plain?: boolean;
  laterLabel?: string;
  /** A variant of the frame (the alarm plate's shorter painting). */
  className?: string;
}) {
  const later = useRef<HTMLButtonElement>(null);
  useEffect(() => { later.current?.focus({ preventScroll: true }); }, []);
  const lead = empireMembers(view, team)[0];
  // An empire you haven't met (a race alarm, or War on a city of theirs in the fog) is the "?" disc, never its leader.
  const unmet = unmetTeam(view, team);
  const art = lead && !unmet ? largePortraitUrl(lead.faction) : null;
  const rows = plain ? null : armyRows(view, team, armyTeams);
  const kicker = kickerText ?? since(view, team);
  const facts = plain ? [] : extraFacts(view, team);
  return <section className={`m-rpage m-war${className ? ` ${className}` : ''}`} role="dialog" aria-label={label} data-testid={testId} data-game-overlay="">
    {onLater && <button ref={later} type="button" className="m-ep-back" aria-label={laterLabel} data-testid="plate-later" onClick={() => { onLater(); feel.select(); }}>
      <Icon name="ui-cross" size={18} />
    </button>}
    <div className="m-vr-body m-ep-body">
      <header className="m-ep-hero m-war-hero">
        {art ? <img className="m-ep-art" src={art} alt="" draggable={false} /> : <span className="m-ep-art blank"><Portrait faction={lead?.faction} unmet={unmet} size={48} /></span>}
        <div className="m-ep-title">
          {kicker && <p className="m-war-kicker">{kicker}</p>}
          <h1>{keepWhole(title)}</h1>
        </div>
      </header>
      {facts.length > 0 && <p className="m-vr-why">{facts.join(' · ')}</p>}
      {children}
      {rows && <dl className="m-war-army" aria-label="Army points">
        <dt><Icon name="title-strongest-army" size={16} /> Army points</dt>
        {rows.map((r) => <dd key={r.team} className={r.you ? 'you' : undefined}><span>{keepWhole(r.name)}</span><b>{r.points.toLocaleString('en-US')}</b></dd>)}
      </dl>}
    </div>
    <footer className="m-vr-dock"><div className="m-vr-dock-row">{dock}</div></footer>
  </section>;
}

export function WarPeacePlate({ view, team, attackText, confirmLabel = 'Declare War', allies = [], orders, onConfirm, onClose }: {
  view: PlayerView; team: TeamId; attackText?: string; confirmLabel?: string; allies?: TeamId[]; orders: readonly Order[];
  onConfirm: () => void; onClose: () => void;
}) {
  const keep = useRef<HTMLButtonElement>(null);
  useEffect(() => { keep.current?.focus({ preventScroll: true }); feel.sheet(); }, [team]);
  const t = warPlateTerms(view, team, { attackText, allies, orders });
  const name = unmetTeam(view, team) ? UNKNOWN_EMPIRE : withThe(empireTitle(view, team));
  const atWar = relationWith(view, team)?.state === 'War';
  const ok = !!t.action && !t.action.blocked_reason;
  const inside = unitsInside(view, t.action).length > 0;
  const unavailable = atWar ? `You are already at War with ${name}.` : t.action?.blocked_reason ?? 'War is unavailable now.';
  return <Plate view={view} team={team} label={`Declare War on ${name}?`} title={`Declare War on ${name}?`} testId="war-plate" armyTeams={t.armyTeams}
    dock={<>
      <button ref={keep} type="button" className="m-btn grow" data-testid="war-keep" onClick={() => { onClose(); feel.select(); }}>Keep the Peace</button>
      {(ok || inside) && <button type="button" className="m-btn pri grow m-war-go" data-testid="war-declare" disabled={!ok} onClick={() => { onConfirm(); feel.commit(); }}>{confirmLabel}</button>}
    </>}>
    <ul className="m-war-rows" aria-label="What happens">
      {/* The war's start, then what it costs; "Costs no Gold." is a plain fact, not a cost. */}
      {t.lines.map((line, i) => <Row key={line} icon={i === 0 ? 'unit-spearman' : /Gold/.test(line) ? 'yield-gold' : 'ui-alert'} bad={!/no Gold/.test(line)}>{line}</Row>)}
      {t.launch && <Row icon="ui-alert" bad testId="war-coalition-launch">{t.launch}</Row>}
      {t.offers.map((o) => <Row key={o.text} icon="ui-check" testId="war-alliance-offer">{o.text}{o.cost ? <>: <b className="m-neg">{o.cost}</b>.</> : '.'}</Row>)}
      {t.offersWaiver && <Row icon="yield-gold" testId="war-alliance-waiver">{t.offersWaiver}</Row>}
      {t.pledge && <Row icon="ui-check" testId="war-coalition-pledge">{t.pledge}</Row>}
    </ul>
    {!ok && <p className="m-vr-why" data-testid="war-blocked">{unavailable}{inside && '.'}</p>}
    <UnitsInside view={view} action={t.action} />
  </Plate>;
}

const TONE_ICON: Record<ForYou['tone'], string> = { cost: 'ui-alert', gain: 'ui-check', note: 'fortify' };

/** Peace talks: an empire at War with you offers Peace, with or without Gold. Answering queues it quietly. */
export function PeaceTalksPlate({ view, proposal, onClose, onCounter }: { view: PlayerView; proposal: PeaceProposal; onClose: () => void; /** Open the deal page on their terms. */ onCounter: () => void }) {
  const editOrders = useGame((s) => s.editOrders);
  useEffect(() => { feel.sheet(); }, [proposal.id]);
  const team = proposal.from;
  const name = empireTitle(view, team);
  const actions = view.diplomacy.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === proposal.id);
  const accept = actions.find((a) => a.order.type === 'RespondToProposal' && a.order.accept);
  const decline = actions.find((a) => a.order.type === 'RespondToProposal' && !a.order.accept);
  const others = !!peaceScope(view, proposal).reason;
  const answer = (a: typeof accept) => {
    if (!a || a.blocked_reason) return;
    const s = useGame.getState();
    const forecast = withLocalDiplomacy(view, s.humans, s.orders, s.errors);
    editOrders((os) => queueDiplomacy(os, a.order, forecast));
    feel.commit();
    onClose();
  };
  return <Plate view={view} team={team} label={`Peace talks with ${withThe(name)}`} title={offerHeadline(proposal, view)} testId="peace-plate" onLater={onClose}
    dock={<>
      {decline && <button type="button" className="m-btn grow" data-testid="peace-refuse" disabled={!!decline.blocked_reason} onClick={() => answer(decline)}>Decline</button>}
      <button type="button" className="m-btn grow" data-testid="peace-counter" onClick={() => { onCounter(); feel.select(); }}>Counter-offer</button>
      {accept && <button type="button" className="m-btn pri grow" data-testid="peace-accept" disabled={!!accept.blocked_reason} onClick={() => answer(accept)}>Accept</button>}
    </>}>
    <ul className="m-war-rows" aria-label="What Peace means for you">
      <Row icon="fortify">Ends only your war with {withThe(name)}.{others ? ' Your other wars continue.' : ''}</Row>
      {offerForecast(proposal, view, accept).map((l) => <Row key={l.text} icon={l.icon ?? TONE_ICON[l.tone]} bad={l.tone === 'cost'}>{l.text}{/[.!?]$/.test(l.text) ? '' : '.'}</Row>)}
    </ul>
    {accept?.blocked_reason && <p className="m-vr-why" data-testid="peace-blocked">Can’t accept now: {accept.blocked_reason}</p>}
    <p className="m-mut m-offer-when">Answer by turn {proposal.respond_by}; Peace starts next turn. Sending a counter-offer ends their offer.</p>
  </Plate>;
}
