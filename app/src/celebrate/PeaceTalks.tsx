import { armyRows, warAction, warFacts, warPlateTerms } from '../warPlate';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { incomingOffers, queueDiplomacy, withLocalDiplomacy } from '../diplomacy';
import { empireMembers, empireTitle, headNameIfMet, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { withThe } from '../resources';
import { useGame } from '../store';
import { upperFirst, verbFor } from '../plural';
import { pendingDecisions } from '../turnFlow';
import type { DiplomaticAction, PeaceProposal, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';
import { goldTerm, offerForecast, offerHeadline, respondToOffer } from '../ui/DiplomacyPanel';
import { PortraitFrame } from '../ui/premium';
import { ToneIcon } from '../ui/bits';
import { EmpireCrest } from '../ui/vpParts';
import { closeTips } from '../ui/Tip';
import { peaceScope } from '../peaceScope';
import { useCelebration } from './MomentLane';
import { useMeetingMusic } from './meetingMusic';
import { eraArt } from './eraArt';
import { PEACE_OFFER, WAR_REPLY } from './greetings';
import './peaceTalks.css';
import { DealTable } from './DealTable';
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

export function Plate({ view, team, mode, children, onClose }: { view: PlayerView; team: TeamId; mode: 'offer' | 'deal' | 'war'; children: ReactNode; onClose(): void }) {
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
    aria-label={mode === 'war' ? `Declare War on ${unmet ? UNKNOWN_EMPIRE : withThe(empireTitle(view, team))}?` : mode === 'deal' ? `Deal with ${withThe(empireTitle(view, team))}` : `Peace talks with ${withThe(empireTitle(view, team))}`}
    data-testid={mode === 'war' ? 'war-takeover' : mode === 'deal' ? 'deal-table' : 'peace-talks'} data-game-overlay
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
    <span className="pt-kicker">{kicker ?? (war ? 'A declaration of War' : 'Peace talks')} · Turn {view.turn}</span>
    {facts.length > 0 && <div className="pt-facts">{facts.map((fact) => <span key={fact}>{fact}</span>)}</div>}
  </header>;
}

function OfferPlate({ view, proposal, close }: { view: PlayerView; proposal: PeaceProposal; close(): void }) {
  const defer = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => { defer.current?.focus({ preventScroll: true }); }, [proposal.id]);
  const team = proposal.from;
  const actions = view.diplomacy.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === proposal.id);
  const accept = actions.find((a) => a.order.type === 'RespondToProposal' && a.order.accept);
  const decline = actions.find((a) => a.order.type === 'RespondToProposal' && !a.order.accept);
  const forecast = offerForecast(proposal, view, accept);
  const goldTerms = goldTerm(proposal, view);
  const gains = goldTerms.filter((t) => t.tone === 'gain');
  const costs = goldTerms.filter((t) => t.tone === 'cost');
  const lead = empireMembers(view, team)[0];
  const respond = (action: DiplomaticAction | undefined) => {
    if (!action || action.blocked_reason) return;
    const s = useGame.getState();
    respondToOffer(proposal, action, withLocalDiplomacy(view, s.humans, s.orders));
    close();
  };
  return <Plate view={view} team={team} mode="offer" onClose={close}>
    <Top view={view} team={team} />
    <main className="pt-main"><People view={view} team={team} />
      <div className="pt-content">
        <h1>{offerHeadline(proposal, view)}</h1>
        {lead && <blockquote>“{PEACE_OFFER[lead.faction]}”</blockquote>}
        <div className="pt-ledger">
          <section><h2>{upperFirst(withThe(empireTitle(view, team)))} {verbFor(empireTitle(view, team), 'give')}</h2><p>Peace, guaranteed 10 turns</p>{gains.map((g) => <p key={g.text} className="gain">{g.text}</p>)}</section>
          <section><h2>You give</h2><p>Peace, guaranteed 10 turns</p>{costs.map((c) => <p key={c.text} className="cost">{c.text}</p>)}</section>
        </div>
        {forecast.filter((line) => line.icon !== 'yield-gold' && !line.text.startsWith('Peace guaranteed') && line.text !== 'Costs no Gold').map((line) => <p className="pt-detail" key={line.text}>{line.text}</p>)}
        <div className="pt-actions">
          {accept && !accept.blocked_reason && <button className="btn primary" onClick={() => respond(accept)}>Accept Peace</button>}
          {decline && <button className="btn quiet" onClick={() => respond(decline)}>Refuse, fight on</button>}
          <button ref={defer} className="btn quiet" onClick={close}>Decide later</button>
        </div>
        {accept?.blocked_reason && <p className="pt-blocked">{accept.blocked_reason}</p>}
        <p className="pt-footnote">Answer by turn {proposal.respond_by}. Peace starts next turn. {peaceScope(view, proposal).reason}</p>
      </div>
    </main>
  </Plate>;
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
  const actions = <div className="pt-actions">{action && !action.blocked_reason && <button className="btn primary" onClick={onConfirm}>{confirmLabel}</button>}
    <button ref={keep} className="btn quiet" onClick={onClose}>Keep the Peace</button></div>;
  return <Plate view={view} team={team} mode="war" onClose={onClose}>
    <Top view={view} team={team} war />
    <main className="pt-main"><People view={view} team={team} /><div className="pt-content">
      <h1>Declare War on {cut > 0 ? <>{title.slice(0, cut)}<span className="pt-name-suffix">{title.slice(cut)}</span></> : title}?</h1>
      {lead && <blockquote>“{WAR_REPLY[lead.faction]}”</blockquote>}
      <section className="pt-war-box"><h2>What happens</h2>{lines.map((line) => <p key={line}>{line}</p>)}
        {launch && <p className="pt-war-bad" data-testid="war-coalition-launch"><ToneIcon tone="bad" size={11} /> {launch}</p>}
        {terms.offers.map((l) => <p key={l.text} data-testid="war-alliance-offer">{l.text}{l.cost ? <>: <span className="pt-cost">{l.cost}</span>.</> : '.'}</p>)}
        {terms.offersWaiver && <p data-testid="war-alliance-waiver">{terms.offersWaiver}</p>}
        {terms.pledge && <p data-testid="war-coalition-pledge">{terms.pledge}</p>}
        {armies && <p className="pt-army">{armies}</p>}
      </section>
      {action?.blocked_reason && <p className="pt-blocked">{action.blocked_reason}</p>}
      {!action && <p className="pt-blocked">War is unavailable now.</p>}
      {actions}
    </div></main>
  </Plate>;
}

/** Explicit arbitration between manual `diplomacyTakeover` requests and automatic incoming Peace offers. */
export type PeaceTalksScreen =
  | { kind: 'idle' }
  | { kind: 'deal'; team: TeamId; initialKind?: TreatyKind | null; initialGold?: number; initialGpt?: number; initialResources?: ResourceTerm[] }
  | { kind: 'war'; team: TeamId }
  | { kind: 'offer'; proposal: PeaceProposal; source: 'manual' | 'automatic' };

/** Reactively observe any non-PeaceTalks modal dialog so pending Peace offers open as soon as it closes. */
function useExternalDialogOpen(): boolean {
  const query = () => !!document.querySelector('dialog[open]:not(.peace-talks)');
  const [open, setOpen] = useState(query);
  useEffect(() => {
    const check = () => setOpen(query());
    const observer = new MutationObserver(check);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    check();
    return () => observer.disconnect();
  }, []);
  return open;
}

/** The turn story owns the screen first; each pending Peace offer then opens once for this seat.
 * The phone shell has its own plates (mobile/pages/race/), so this mounts only on the desktop layouts. */
export function PeaceTalks() {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const client = useGame((s) => s.client);
  const warPrompt = useGame((s) => s.warPrompt);
  const diplomacyOpen = useGame((s) => s.diplomacyOpen);
  const request = useGame((s) => s.diplomacyTakeover);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const story = useCelebration();
  const storyHolds = story.holding || !!story.active;
  const externalDialogOpen = useExternalDialogOpen();

  const [automatic, setAutomatic] = useState<number | null>(null);
  const seen = useRef(new Set<string>());
  const prevClient = useRef(client);
  const prevSeat = useRef(seat);
  const lastTurn = useRef(view?.turn);

  useEffect(() => {
    if (prevClient.current === client) return;
    prevClient.current = client;
    seen.current.clear();
    setAutomatic(null);
    if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
  }, [client]);

  useEffect(() => {
    if (prevSeat.current === seat) return;
    prevSeat.current = seat;
    setAutomatic(null);
    if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
  }, [seat]);

  useEffect(() => {
    if (view && lastTurn.current !== undefined && lastTurn.current !== view.turn) {
      setAutomatic(null);
      if (useGame.getState().diplomacyTakeover !== null) useGame.getState().set({ diplomacyTakeover: null });
    }
    lastTurn.current = view?.turn;
  }, [view?.turn]);

  // A manual diplomacy takeover supersedes any automatic offer cleanly instead of leaving a stale offer behind it.
  useEffect(() => {
    if (request && automatic !== null) setAutomatic(null);
  }, [request, automatic]);

  const offers = useMemo(() => {
    if (!view || view.finished) return [];
    const pending = pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors });
    return incomingOffers(view).filter((p) => (p.kind ?? 'Peace') === 'Peace' && pending.some((d) => d.kind === 'diplomacy' && d.id === p.id));
  }, [view, orders, errors, humans, seat]);

  useEffect(() => {
    if (automatic !== null && !offers.some((p) => p.id === automatic)) setAutomatic(null);
    if (request?.mode === 'offer' && !offers.some((p) => p.id === request.id)) {
      useGame.getState().set({ diplomacyTakeover: null });
    }
  }, [automatic, request, offers]);

  useEffect(() => {
    if (!view || view.finished || request || automatic !== null || storyHolds || warPrompt || diplomacyOpen || externalDialogOpen) return;
    const next = offers.find((p) => !seen.current.has(`${seat}:${p.id}`));
    if (next) {
      seen.current.add(`${seat}:${next.id}`);
      setAutomatic(next.id);
    }
  }, [view, request, automatic, storyHolds, seat, offers, warPrompt, diplomacyOpen, externalDialogOpen]);

  const closeManual = useCallback(() => {
    useGame.getState().set({ diplomacyTakeover: null });
  }, []);
  const closeAutomatic = useCallback(() => {
    setAutomatic(null);
  }, []);

  const screen: PeaceTalksScreen = (() => {
    if (!view || view.finished) return { kind: 'idle' };
    if (request?.mode === 'deal') {
      return { kind: 'deal', team: request.team, initialKind: request.kind, initialGold: request.gold, initialGpt: request.gpt, initialResources: request.resources };
    }
    if (request?.mode === 'war') return { kind: 'war', team: request.team };
    if (request?.mode === 'offer') {
      const proposal = offers.find((p) => p.id === request.id);
      return proposal ? { kind: 'offer', proposal, source: 'manual' } : { kind: 'idle' };
    }
    if (automatic !== null) {
      const proposal = offers.find((p) => p.id === automatic);
      return proposal ? { kind: 'offer', proposal, source: 'automatic' } : { kind: 'idle' };
    }
    return { kind: 'idle' };
  })();

  if (!view || screen.kind === 'idle') return null;
  if (screen.kind === 'deal') {
    return <DealTable key={`${seat}:${screen.team}:${screen.initialKind ?? ''}:${screen.initialGold ?? 0}:${screen.initialGpt ?? 0}:${JSON.stringify(screen.initialResources ?? [])}`} view={view} team={screen.team} initialKind={screen.initialKind} initialGold={screen.initialGold} initialGpt={screen.initialGpt} initialResources={screen.initialResources} close={closeManual} />;
  }
  if (screen.kind === 'war') {
    return <WarPlate view={view} team={screen.team} onClose={closeManual} onConfirm={() => {
      const action = warAction(view, screen.team);
      if (!action || action.blocked_reason) return;
      useGame.getState().editOrders((current) => queueDiplomacy(current, action.order, view));
      closeManual();
    }} />;
  }
  return <OfferPlate view={view} proposal={screen.proposal} close={screen.source === 'manual' ? closeManual : closeAutomatic} />;
}
