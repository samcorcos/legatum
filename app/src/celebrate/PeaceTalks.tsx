import { armyRows, warAction, warFacts, warPlateTerms } from '../warPlate';
import { useEffect, useLayoutEffect, useRef, type ReactNode } from 'react';
import { queueDiplomacy } from '../diplomacy';
import { empireMembers, empireTitle, headNameIfMet, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { withThe } from '../resources';
import { useGame } from '../store';
import type { PlayerView, TeamId } from '../types';
import { PortraitFrame } from '../ui/premium';
import { ToneIcon } from '../ui/bits';
import { UnitsInside, unitsInside } from '../ui/UnitsInside';
import { EmpireCrest } from '../ui/vpParts';
import { closeTips } from '../ui/Tip';
import { usePeaceOffer, type PeaceTalksScreen } from '../usePeaceOffer';
import { useCelebration } from './MomentLane';
import { useMeetingMusic } from './meetingMusic';
import { eraArt } from './eraArt';
import { WAR_REPLY } from './greetings';
import './peaceTalks.css';
import { DealTable } from './DealTable';
import { AnswerTable, CallTable } from './AnswerTable';
import { SettlementTable } from './SettlementTable';
import { settlementFront, warFront } from '../limitedWars';
import { keepNameTogether } from '../ui/nameWrap';

function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(
    'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  )].filter((el) => !el.hasAttribute('disabled') && el.getAttribute('aria-hidden') !== 'true');
}

/** Moved to `warPlate.ts` (shared with the phone's war plate). */
export { armyRows, warFacts };

export function armyLine(view: PlayerView, team: TeamId, extras: TeamId[] = []): string | null {
  const rows = armyRows(view, team, extras);
  if (!rows) return null;
  const [ours, ...others] = rows;
  // The figure comes first: "Switzerland · AI 2 20" would read as one number.
  return `Army points: ${[`${ours!.points} for you`, ...others.map((r) => `${r.points} for ${headNameIfMet(view, r.team)}`)].join(', ')}`;
}

export function Plate({ view, team, mode, label, children, onClose }: { view: PlayerView; team: TeamId; mode: 'deal' | 'war'; /** The dialog's name when it answers their offer or call, not a deal you opened. */ label?: string; children: ReactNode; onClose(): void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const unmet = unmetTeam(view, team);
  // An empire not met yet stays hidden: its people's music would name it too.
  const lead = unmet ? undefined : empireMembers(view, team)[0];
  const mine = view.players.find((p) => p.id === view.me);
  const art = eraArt((mine?.era ?? 1) - 1);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    if (!el.open) {
      if (typeof el.showModal === 'function') el.showModal();
      else el.setAttribute('open', '');
    }
    return () => {
      if (typeof el.close === 'function' && el.open) el.close();
      else el.removeAttribute('open');
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);
  useMeetingMusic(lead?.faction);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (e.key === 'Escape') {
        e.preventDefault(); e.stopPropagation(); onClose();
        return;
      }
      if (e.key === 'Tab') {
        const el = dialog.current;
        if (!el) return;
        const items = focusables(el);
        const first = items[0], last = items[items.length - 1];
        if (!first || !last) { e.preventDefault(); return; }
        const active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        if (!active || !el.contains(active)) {
          e.preventDefault();
          (e.shiftKey ? last : first).focus({ preventScroll: true });
        } else if (e.shiftKey && active === first) {
          e.preventDefault();
          last.focus({ preventScroll: true });
        } else if (!e.shiftKey && active === last) {
          e.preventDefault();
          first.focus({ preventScroll: true });
        }
      }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [onClose]);
  return <dialog ref={dialog} className={`era-takeover peace-talks ${mode}`}
    aria-label={label ?? (mode === 'war' ? `Declare War on ${unmet ? UNKNOWN_EMPIRE : withThe(empireTitle(view, team))}?` : `Deal with ${withThe(empireTitle(view, team))}`)}
    data-testid={mode === 'war' ? 'war-takeover' : label ? 'peace-talks' : 'deal-table'} data-game-overlay
    onCancel={(e) => { e.preventDefault(); onClose(); }}>
    <div className="et-art" aria-hidden="true">{art && <img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" />}</div>
    <div className="pt-wash" aria-hidden="true" />
    <div className="pt-layout">{children}</div>
  </dialog>;
}

export function People({ view, team, own = false }: { view: PlayerView; team: TeamId; own?: boolean }) {
  const members = own ? view.players.filter((p) => p.id === view.me) : empireMembers(view, team).slice(0, 2);
  if (!members.length) return null;
  if (!own && unmetTeam(view, team)) return <div className="pt-people">
    <span className="pt-unknown"><EmpireCrest e={{ faction: members[0]!.faction, ink: '', unmet: true }} size={120} /></span>
    <span className="pt-banner">Unknown empire</span>
  </div>;
  return <div className="pt-people">
    <div className="pt-portraits">{members.map((member) => <PortraitFrame key={member.id} faction={member.faction} className="pt-portrait" crestSize={36} />)}</div>
    <span className="pt-banner">{empireTitle(view, team)}{own ? ' · You' : ''}</span>
  </div>;
}

export function Top({ view, team, war = false, kicker, extraFacts = [] }: { view: PlayerView; team: TeamId; war?: boolean; kicker?: string; extraFacts?: string[] }) {
  const facts = [...warFacts(view, team), ...extraFacts];
  return <header className="pt-top">
    <span className="pt-kicker">{[kicker ?? (war ? 'A declaration of War' : 'Peace talks'), `Turn ${view.turn}`].filter(Boolean).join(' · ')}</span>
    {facts.length > 0 && <div className="pt-facts">{facts.map((fact) => <span key={fact}>{fact}</span>)}</div>}
  </header>;
}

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
  const unmet = unmetTeam(view, team);
  const lead = unmet ? undefined : empireMembers(view, team)[0];
  const armies = armyLine(view, team, armyTeams);
  const title = unmet ? UNKNOWN_EMPIRE : keepNameTogether(withThe(empireTitle(view, team)));
  const cut = title.search(/\s·\s/);
  const inside = unitsInside(view, action).length > 0;
  const actions = <div className="pt-actions">{action && (!action.blocked_reason || inside) && <button className="btn primary" disabled={inside} onClick={onConfirm}>{confirmLabel}</button>}
    <button ref={keep} className="btn quiet" onClick={onClose}>Keep the Peace</button></div>;
  return <Plate view={view} team={team} mode="war" onClose={onClose}>
    <Top view={view} team={team} war />
    <main className="pt-main"><People view={view} team={team} /><div className="pt-content">
      <h1>Declare War on {cut > 0 ? <>{title.slice(0, cut)}<span className="pt-name-suffix">{title.slice(cut)}</span></> : title}?</h1>
      {lead && <blockquote>“{WAR_REPLY[lead.faction]}”</blockquote>}
      {inside ? <section className="pt-war-box"><p>{action!.blocked_reason}.</p><UnitsInside view={view} action={action} /></section> : <section className="pt-war-box"><h2>What happens</h2>{lines.map((line) => <p key={line}>{line}</p>)}
        {launch && <p className="pt-war-bad" data-testid="war-coalition-launch"><ToneIcon tone="bad" size={11} /> {launch}</p>}
        {terms.offers.map((l) => <p key={l.text} data-testid="war-alliance-offer">{l.text}{l.cost ? <>: <span className="pt-cost">{l.cost}</span>.</> : '.'}</p>)}
        {terms.offersWaiver && <p data-testid="war-alliance-waiver">{terms.offersWaiver}</p>}
        {terms.pledge && <p data-testid="war-coalition-pledge">{terms.pledge}</p>}
        {armies && <p className="pt-army">{armies}</p>}
      </section>}
      {action?.blocked_reason && !inside && <p className="pt-blocked">{action.blocked_reason}</p>}
      {!action && <p className="pt-blocked">War is unavailable now.</p>}
      {actions}
    </div></main>
  </Plate>;
}

/** Explicit arbitration between manual `diplomacyTakeover` requests and automatic incoming Peace offers (shared with phone via `usePeaceOffer.ts`). */
export type { PeaceTalksScreen };

/** The turn story owns the screen first; each pending Peace offer then opens once for this seat via shared `usePeaceOffer`.
 * The phone shell has its own plates (mobile/pages/race/), so this mounts only on the desktop layouts. */
export function PeaceTalks() {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const story = useCelebration();
  const { screen, closeManual, closeAutomatic } = usePeaceOffer(story.holding || !!story.active);

  if (!view || screen.kind === 'idle') return null;
  if (screen.kind === 'deal') {
    const { team, offer, initialKind: kind, initialGold: gold, initialGpt: gpt, initialFood: food, initialResources: resources } = screen;
    const key = `${seat}:${team}:${offer?.id ?? ''}:${kind ?? ''}:${gold ?? 0}:${gpt ?? 0}:${food ?? 0}:${JSON.stringify(resources ?? [])}`;
    // Limited wars: while a city is occupied, or when you ask for one, Peace is about cities.
    const front = settlementFront(view, team, offer) ?? (screen.cities ? warFront(view, team) : undefined);
    // An offer that arrives while you ask for a city keeps your draft: sending it answers that offer.
    if (front) return <SettlementTable key={screen.cities ? `${seat}:${team}:cities` : key} view={view} front={front} offer={offer} asking={screen.cities} close={closeManual} />;
    // With an offer of theirs open, a deal is an answer to it: any other terms replace it.
    return offer ? <AnswerTable key={key} view={view} offer={offer} asked={gold !== undefined ? { kind, gold, gpt, food, resources } : undefined} chain={false} close={closeManual} />
      : <DealTable key={key} view={view} team={team} initialKind={kind} initialGold={gold} initialGpt={gpt} initialFood={food} initialResources={resources} close={closeManual} />;
  }
  if (screen.kind === 'call') return <CallTable key={`${seat}:${screen.call.id}`} view={view} call={screen.call} close={closeManual} />;
  if (screen.kind === 'war') {
    return <WarPlate view={view} team={screen.team} onClose={closeManual} onConfirm={() => {
      const action = warAction(view, screen.team);
      if (!action || action.blocked_reason) return;
      useGame.getState().editOrders((current) => queueDiplomacy(current, action.order, view));
      closeManual();
    }} />;
  }
  const manual = screen.source === 'manual';
  return <AnswerTable key={`${seat}:${screen.proposal.id}`} view={view} offer={screen.proposal} chain={manual} close={manual ? closeManual : closeAutomatic} />;
}
