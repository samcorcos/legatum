import { pactLaunchLine, pactLaunchTeams, pledgesWithWar } from '../rivalWin';
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { incomingOffers, queueDiplomacy, relationWith, withLocalDiplomacy } from '../diplomacy';
import { empireMembers, empireTitle, headNameIfMet } from '../empires';
import { allianceCost } from '../rivalWin';
import { useGame } from '../store';
import { pendingDecisions } from '../turnFlow';
import type { DiplomaticAction, PeaceProposal, PlayerView, TeamId } from '../types';
import { goldTerm, offerForecast, offerHeadline, respondToOffer, warLines } from '../ui/DiplomacyPanel';
import { PortraitFrame } from '../ui/premium';
import { ToneIcon } from '../ui/bits';
import { closeTips } from '../ui/Tip';
import { peaceScope } from '../peaceScope';
import { allianceTerms } from '../treaties';
import { useCelebration } from './MomentLane';
import { eraArt } from './eraArt';
import { PEACE_OFFER, WAR_REPLY } from './greetings';
import './peaceTalks.css';
import { DealTable } from './DealTable';
import { keepNameTogether } from '../ui/nameWrap';
import { usePhoneLayout } from '../ui/usePhoneLayout';

function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(
    'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  )].filter((el) => !el.hasAttribute('disabled') && el.getAttribute('aria-hidden') !== 'true');
}

/** Everything on the plate comes from the current seat's public view. */
export function warFacts(view: PlayerView, team: TeamId): string[] {
  const relation = relationWith(view, team);
  const owns = (id: number, t: number) => view.players.find((p) => p.id === id)?.team === t;
  const held = view.cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, view.team) && owns(c.founder, team));
  const lost = view.cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, team) && owns(c.founder, view.team));
  return [
    ...(relation?.state === 'War' ? [`At War since turn ${relation.effective_turn}`] : []),
    ...held.map((c) => `You hold ${c.name}, once theirs`),
    ...lost.map((c) => `${empireTitle(view, team)} holds ${c.name}, once yours`),
  ];
}

/** Each side's army points, you first: the rows a phone shows in place of `armyLine`'s sentence. */
export function armyRows(view: PlayerView, team: TeamId, extras: TeamId[] = []): { name: string; points: number; you: boolean }[] | null {
  const army = (t: TeamId) => {
    const members = view.players.filter((p) => p.team === t && p.alive);
    return members.length && members.every((p) => p.army !== undefined)
      ? members.reduce((n, p) => n + p.army!, 0) : null;
  };
  if (!view.standings.some((s) => s.team === view.team) || !view.standings.some((s) => s.team === team)) return null;
  const ours = army(view.team), theirs = army(team);
  if (ours === null || theirs === null) return null;
  const more = [...new Set(extras)].filter((t) => t !== view.team && t !== team).flatMap((t) => {
    const points = army(t);
    return points !== null && view.standings.some((s) => s.team === t) ? [{ name: empireTitle(view, t), points, you: false }] : [];
  });
  return [{ name: 'You', points: ours, you: true }, { name: empireTitle(view, team), points: theirs, you: false }, ...more];
}

export function armyLine(view: PlayerView, team: TeamId, extras: TeamId[] = []): string | null {
  const rows = armyRows(view, team, extras);
  if (!rows) return null;
  const [ours, theirs, ...more] = rows;
  return `Army points: you ${ours!.points}, ${theirs!.name} ${theirs!.points}${more.length ? `, ${more.map((r) => `${r.name} ${r.points}`).join(', ')}` : ''}`;
}

export function Plate({ view, team, mode, children, onClose }: { view: PlayerView; team: TeamId; mode: 'offer' | 'deal' | 'war'; children: ReactNode; onClose(): void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const lead = empireMembers(view, team)[0];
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
  useEffect(() => {
    if (!lead) return;
    useGame.setState({ meetingPeople: lead.faction });
    return () => useGame.setState({ meetingPeople: null });
  }, [lead?.faction]);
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
    aria-label={mode === 'war' ? `Declare War on ${empireTitle(view, team)}?` : mode === 'deal' ? `Deal with ${empireTitle(view, team)}` : `Peace talks with ${empireTitle(view, team)}`}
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
          <section><h2>{empireTitle(view, team)} gives</h2><p>Peace, guaranteed 10 turns</p>{gains.map((g) => <p key={g.text} className="gain">{g.text}</p>)}</section>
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

/** "You also offer the Indians an Alliance: 60 Gold now and 1 Gold a turn." One line per ally offered with the declaration. */
function allianceOfferLines(view: PlayerView, allies: TeamId[]): { text: string; cost: string }[] {
  return allies.flatMap((t) => {
    const a = view.diplomacy.actions.find((x) => x.order.type === 'ProposeTreaty' && x.order.kind === 'Alliance' && x.order.to === t && !x.blocked_reason);
    return a ? [{ text: `You also offer ${headNameIfMet(view, t)} an Alliance`, cost: allianceCost(a) }] : [];
  });
}

export function WarPlate({ view, team, attackText, confirmLabel = 'Declare War', allies = [], onConfirm, onClose }: {
  view: PlayerView; team: TeamId; attackText?: string; confirmLabel?: string; allies?: TeamId[]; onConfirm(): void; onClose(): void;
}) {
  const action = view.diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === team && !!a.order.breach === (relationWith(view, team)?.state === 'Alliance'));
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const phone = usePhoneLayout();
  const keep = useRef<HTMLButtonElement>(null);
  useEffect(() => { keep.current?.focus({ preventScroll: true }); }, [team, phone]);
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
  const lead = empireMembers(view, team)[0];
  const lines = action && !action.blocked_reason ? [
    attackText ?? (action.effective_turn === view.turn ? 'War starts now: attacks you order this turn happen this turn.' : `War begins turn ${action.effective_turn}.`),
    ...warLines(action, view).map((line) => line.text),
    ...(action.cost > 0 ? [`Breaking the Alliance costs ${action.cost} Gold.`] : []),
    ...(action.cost === 0 ? [allies.length ? 'The war costs no Gold.' : 'Costs no Gold.'] : []),
    ...(action.betrayal ? [`Betrayal: ${empireTitle(view, team)} will refuse an Alliance for ${allianceTerms(view.cities.filter((c) => c.owner === view.me).length).betrayalTurns} turns.`] : []),
    ...(relationWith(view, team)?.state === 'Alliance' ? ['The Alliance ends: no more shared sight or open borders.'] : []),
  ] : [];
  const launch = action && !action.blocked_reason ? pactLaunchLine(view, team) : null;
  const armyTeams = [...(action?.new_wars ?? []).flatMap((w) => [w.team, w.enemy]), ...(action?.calls ?? []).flatMap((w) => [w.team, w.enemy]), ...pactLaunchTeams(view, team)];
  const armies = armyLine(view, team, armyTeams);
  // Phone: the army points are rows, not one long sentence of names and numbers.
  const rows = phone ? armyRows(view, team, armyTeams) : null;
  const title = keepNameTogether(empireTitle(view, team));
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
        {action && !action.blocked_reason && allianceOfferLines(view, allies).map((l) => <p key={l.text} data-testid="war-alliance-offer">{l.text}{l.cost ? <>: <span className="pt-cost">{l.cost}</span>.</> : '.'}</p>)}
        {action && !action.blocked_reason && pledgesWithWar(view, team, allies, orders) && <p data-testid="war-coalition-pledge">You also join the coalition against {headNameIfMet(view, team)}. It is free.</p>}
        {rows ? <dl className="pt-army-rows"><dt>Army points</dt>{rows.map((r) => <dd key={r.name} className={r.you ? 'you' : ''}><span>{r.name}</span><b>{r.points.toLocaleString('en-US')}</b></dd>)}</dl>
          : armies && <p className="pt-army">{armies}</p>}
      </section>
      {action?.blocked_reason && <p className="pt-blocked">{action.blocked_reason}</p>}
      {!action && <p className="pt-blocked">War is unavailable now.</p>}
      {!phone && actions}
    </div></main>
    {phone && actions}
  </Plate>;
}

/** The turn story owns the screen first; each pending Peace offer then opens once for this seat. */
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
  const [automatic, setAutomatic] = useState<number | null>(null);
  const seen = useRef(new Set<string>());
  const lastTurn = useRef(view?.turn);
  useEffect(() => { seen.current.clear(); setAutomatic(null); }, [client]);
  useEffect(() => { setAutomatic(null); }, [seat]);
  useEffect(() => {
    if (view && lastTurn.current !== undefined && lastTurn.current !== view.turn) {
      setAutomatic(null);
      useGame.getState().set({ diplomacyTakeover: null });
    }
    lastTurn.current = view?.turn;
  }, [view?.turn]);
  const pending = view && !view.finished ? pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors }) : [];
  const offers = view ? incomingOffers(view).filter((p) => (p.kind ?? 'Peace') === 'Peace' && pending.some((d) => d.kind === 'diplomacy' && d.id === p.id)) : [];
  useEffect(() => {
    if (automatic !== null && !offers.some((p) => p.id === automatic)) setAutomatic(null);
    if (request?.mode === 'offer' && !offers.some((p) => p.id === request.id)) useGame.getState().set({ diplomacyTakeover: null });
  }, [automatic, request, offers]);
  useEffect(() => {
    if (!view || request || automatic !== null || story.holding || story.active || warPrompt || diplomacyOpen || document.querySelector('dialog[open]')) return;
    const next = offers.find((p) => !seen.current.has(`${seat}:${p.id}`));
    if (next) { seen.current.add(`${seat}:${next.id}`); setAutomatic(next.id); }
  }, [view, request, automatic, story.holding, story.active, seat, offers, warPrompt, diplomacyOpen]);
  const close = () => { setAutomatic(null); useGame.getState().set({ diplomacyTakeover: null }); };
  if (!view || view.finished) return null;
  if (request?.mode === 'deal') return <DealTable key={`${seat}:${request.team}:${request.kind ?? ''}:${request.gold ?? 0}:${request.gpt ?? 0}:${JSON.stringify(request.resources ?? [])}`} view={view} team={request.team} initialKind={request.kind} initialGold={request.gold} initialGpt={request.gpt} initialResources={request.resources} close={close} />;
  if (request?.mode === 'war') return <WarPlate view={view} team={request.team} onClose={close} onConfirm={() => {
    const action = view.diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === request.team && !!a.order.breach === (relationWith(view, request.team)?.state === 'Alliance'));
    if (!action || action.blocked_reason) return;
    useGame.getState().editOrders((current) => queueDiplomacy(current, action.order, view));
    close();
  }} />;
  const id = request?.mode === 'offer' ? request.id : automatic;
  const offer = id === null ? undefined : offers.find((p) => p.id === id);
  return offer ? <OfferPlate view={view} proposal={offer} close={close} /> : null;
}
