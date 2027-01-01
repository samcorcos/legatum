import { useEffect, useRef } from 'react';
import { endTurn } from '../gameOutcome';
import { useGame } from '../store';
import { incomingCalls, incomingOffers, relationWith } from '../diplomacy';
import { bordersOpen, dealsOn, goldTerm } from '../deals';
import type { ResourceTerm, TeamId, TreatyKind } from '../types';
import './DiplomacyPanel.css';
import { actionLines, offerForecast, offerHeadline, peaceBorders, respondToOffer, scrollToTopWithin, warLines, type ForYou } from '../diplomacyTerms';
import { Tip } from './Tip';
import { useModalDialog } from './useModalDialog';
import { Kbd } from './bits';
import { empireMembers, empireTitle, isTeamAlive } from '../empires';
import { playerColor, playerInk } from '../theme';
import { EmpireMark, EmpireWhere } from './EmpireIdentity';
import { treatyDefinition } from '../treaties';
import { FACTION_INFO, isNoGoldPlayer } from '../data';
import { PortraitFrame, PortraitRoundel, StarDivider } from './premium';
import { RelationBadge, TreatyEmblem } from './ringMedallion';
import { TeamGifts } from './GiveGold';
import { shownAiLevel } from '../aiLevel';
import { hiddenEmpire } from '../offerStatus';
import { WorldMarket } from './WorldMarket';
import { QuickTradeView } from './QuickTradeView';
import { VpPips } from './vpParts';
import { diplomacyDesk, DiplomacyInbox, DiplomacyRules, DiplomaticReplies, EmpireActions, EmpireNotes, RelationLines, RelationsView } from './diplomacyParts';

export { Terms } from './diplomacyParts';
export { actionLines, goldTerm, offerForecast, offerHeadline, peaceBorders, respondToOffer, warLines, type ForYou };

export type DiplomacyTab = import('../store').State['diplomacyTab'];

export function DiplomacyPanel() {
  const view = useGame((s) => s.views?.[s.seat]);
  const open = useGame((s) => s.diplomacyOpen);
  const selected = useGame((s) => s.diplomacyTeam);
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const errors = useGame((s) => s.errors[s.seat] ?? []);
  const localOrders = useGame((s) => s.orders);
  const localErrors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const closeButton = useRef<HTMLButtonElement>(null);
  const relationRef = useRef<HTMLHeadingElement>(null);
  const openRowRef = useRef<HTMLLIElement>(null);
  const awaitingReply = useGame((s) => { const v = s.views?.[s.seat]; return !!v && (incomingOffers(v).length > 0 || incomingCalls(v).length > 0); });
  const tab = useGame((s) => s.diplomacyTab);
  const setTab = (diplomacyTab: DiplomacyTab) => useGame.getState().set({ diplomacyTab, dealsTab: 'treaties', dealsResource: null, marketDraft: null });
  // A selected empire stays selected across tabs. Reset while closed so reopening
  // that same empire never mounts Quick deals or requests prices for a stale tab.
  useEffect(() => {
    if (!open && selected !== null && tab !== 'inbox') useGame.getState().set({ diplomacyTab: 'inbox', dealsResource: null });
  }, [open, selected, tab]);
  const visible = open && !!view;
  const close = () => useGame.getState().set({ diplomacyOpen: false, dealsResource: null, marketDraft: null });
  const { dialogProps } = useModalDialog({ open: visible, onClose: close, initialFocus: closeButton, restoreFocus: true, backdrop: 'pointerdown', windowEscape: true, trapKeys: true });
  // Opened for one empire (its VP-track row or a city card): keep that empire's row visible in the list.
  // An offer awaiting a reply keeps the inbox at top of the main stage; it is the decision.
  useEffect(() => {
    if (visible && selected !== null && !awaitingReply) scrollToTopWithin(openRowRef.current ?? relationRef.current);
  }, [visible, selected, awaitingReply]);
  if (!visible || !view) return null;
  const d = view.diplomacy;
  // An empire not met yet is hidden, as in the rivals table: one line counts them.
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const teams = living.filter((s) => !hiddenEmpire(view, s.team));
  const unmetCount = living.length - teams.length;
  const team = selected !== null && teams.some((s) => s.team === selected) ? selected : teams[0]?.team;
  const selectedStanding = team === undefined ? undefined : teams.find((s) => s.team === team);
  const relation = team === undefined ? undefined : relationWith(view, team);
  const selectedMembers = team === undefined ? [] : empireMembers(view, team);
  const selectedLeader = selectedMembers[0];
  const selectedAiMembers = selectedMembers.filter((p) => !p.is_human);
  const desk = diplomacyDesk(view, orders, errors, { humans, orders: localOrders, errors: localErrors }, team);
  const showTrade = !d.legacy && dealsOn(view);
  const showMarket = !!view.market?.length && !isNoGoldPlayer(view);
  const activeTab = (tab === 'trade' && !showTrade) || (tab === 'market' && !showMarket) ? 'inbox' : tab;
  const openDeal = (targetTeam: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[], food?: number) =>
    useGame.getState().set({
      diplomacyTakeover: {
        mode: 'deal',
        team: targetTeam,
        kind,
        ...(gold !== null ? { gold } : {}),
        ...(gpt ? { gpt } : {}),
        ...(resources?.length ? { resources } : {}),
        ...(food ? { food } : {}),
      },
    });
  return <dialog {...dialogProps} className="diplomacy-panel diplomacy-takeover paper-grain" aria-label="Diplomacy" data-game-overlay data-dismissible="diplomacy" data-testid="diplomacy-takeover">
    <header className="diplo-head">
      <div className="diplo-head-title">
        <h2>Diplomacy</h2>
      </div>
      <div className="diplomacy-tabs" role="tablist" aria-label={`Team diplomacy, turn ${endTurn(view)}`}>
        <button role="tab" aria-selected={activeTab === 'inbox'} onClick={() => setTab('inbox')}>Empires</button>
        {showTrade && <button role="tab" aria-selected={activeTab === 'trade'} onClick={() => setTab('trade')}>Quick deals</button>}
        {showMarket && <button role="tab" aria-selected={activeTab === 'market'} onClick={() => setTab('market')}>World market</button>}
        <button role="tab" aria-selected={activeTab === 'relations'} onClick={() => setTab('relations')}>Relations</button>
      </div>
      <button ref={closeButton} className="btn quiet diplo-close" aria-label="Close diplomacy" onClick={close}>Close <Kbd>Esc</Kbd></button>
    </header>
    <div className="report-body diplo-body">
      {activeTab === 'relations' ? <div className="diplo-relations-wrap"><RelationsView view={view} /></div> : activeTab === 'market' ? <div className="diplo-market-wrap"><WorldMarket view={view} orders={orders} errors={errors} /></div> : activeTab === 'trade' ? <div className="diplo-trade-wrap"><QuickTradeView view={view} orders={orders} unmetCount={unmetCount} onOpenDeal={openDeal} /></div> : d.legacy ? <div className="diplo-legacy"><p>This save uses the original permanent-war rules.</p></div> : <div className="diplo-grid">
        <aside className="diplo-sidebar" aria-label="Living empires">
          <h4 ref={relationRef} className="diplomacy-section">Empires</h4>
          <ul className="empire-list" aria-label="Empires">
            {teams.map((s) => {
              const rowRelation = relationWith(view, s.team);
              const state = rowRelation?.state ?? 'War';
              const isOpen = s.team === team;
              const aiMembers = empireMembers(view, s.team).filter((p) => !p.is_human);
              return <li key={s.team} ref={isOpen ? openRowRef : undefined} className={`empire-row${isOpen ? ' open' : ''}`} style={{ ['--empire' as string]: playerColor(empireMembers(view, s.team)[0]?.id) }}>
                <button className="empire-pick" aria-expanded={isOpen} aria-controls={isOpen ? 'empire-detail' : undefined}
                  onClick={() => useGame.getState().set({ diplomacyTeam: s.team })}>
                  <EmpireMark view={view} team={s.team} size={26} />
                  <span className="empire-pick-identity">
                    <span className="empire-pick-name">{empireTitle(view, s.team)}</span>
                    {aiMembers.some((p) => shownAiLevel(p, view.players)) && <small className="empire-pick-level">{aiMembers.map((p) => aiMembers.length === 1 ? `AI · ${shownAiLevel(p, view.players)}` : `${p.name}: ${shownAiLevel(p, view.players)}`).join(' · ')}</small>}
                    {bordersOpen(view, s.team) && <span className="empire-relation open-borders" title={treatyDefinition('OpenBorders') ?? undefined}><TreatyEmblem kind="OpenBorders" size={16} />Open Borders</span>}
                  </span>
                  <RelationBadge kind={state} title={treatyDefinition(state) ?? undefined}>{state !== 'War' && rowRelation && rowRelation.guarantee_until > view.turn && <> · truce through turn {rowRelation.guarantee_until - 1}</>}</RelationBadge>
                  <Tip hoverOnly className="empire-vp" content={`${s.vp} of ${s.target} VP`}><VpPips className="empire-vp-pips" vp={s.vp} target={s.target} perRow={s.target > 10 ? 10 : undefined} ink={playerInk(empireMembers(view, s.team)[0]?.id ?? 0)} /></Tip>
                </button>
                {/* Where it is (nearest city, Show on map) sits on its own page, not on every row of the list. */}
                <EmpireNotes view={view} team={s.team} />
              </li>;
            })}
            {unmetCount > 0 && <li className="empire-row unmet-summary" data-testid="unmet-empires">
              <span className="relations-unknown" aria-hidden="true">?</span>
              <span><strong>{unmetCount === 1 ? '1 empire' : `${unmetCount} empires`} not met yet.</strong> <span className="muted">Explore to meet them: offers need contact first.</span></span>
            </li>}
          </ul>
          <TeamGifts view={view} />
          <DiplomacyRules view={view} />
        </aside>
        <div className="diplo-stage">
          <DiplomacyInbox view={view} orders={orders} desk={desk} />
          {team !== undefined && relation && selectedStanding ? <section className="empire-detail" id="empire-detail" style={{ ['--empire' as string]: playerColor(selectedLeader?.id) }} aria-label={`${empireTitle(view, team)} diplomacy`}>
            <div className="diplo-empire-hero">
              {selectedLeader && (selectedMembers.length === 1
                ? <PortraitFrame faction={selectedLeader.faction} crest={false} className="diplo-hero-portrait" />
                : <PortraitRoundel faction={selectedLeader.faction} size={56} />)}
              <div className="diplo-hero-text">
                <div className="diplo-hero-top">
                  <EmpireMark view={view} team={team} size={30} />
                  <div>
                    <h3 className="diplo-hero-name">{empireTitle(view, team)}</h3>
                    {selectedAiMembers.some((p) => shownAiLevel(p, view.players)) && <small className="empire-pick-level">{selectedAiMembers.map((p) => selectedAiMembers.length === 1 ? `AI · ${shownAiLevel(p, view.players)}` : `${p.name}: ${shownAiLevel(p, view.players)}`).join(' · ')}</small>}
                  </div>
                </div>
                {selectedLeader && selectedMembers.length === 1 && <p className="offer-quote">“{FACTION_INFO[selectedLeader.faction].motto}”</p>}
                <EmpireWhere view={view} team={team} />
              </div>
              <div className="diplo-hero-meta">
                <span className="relation-emblems"><TreatyEmblem kind={relation.state} size={42} />{bordersOpen(view, team) && <TreatyEmblem kind="OpenBorders" size={42} />}</span>
                <span className={`empire-relation ${relation.state.toLowerCase()}`} title={treatyDefinition(relation.state) ?? undefined}>{relation.state}{relation.state !== 'War' && relation.guarantee_until > view.turn && <> · truce through turn {relation.guarantee_until - 1}</>}</span>
                <Tip hoverOnly className="empire-vp" content={`${selectedStanding.vp} of ${selectedStanding.target} VP`}><VpPips key={team} className="empire-vp-pips" vp={selectedStanding.vp} target={selectedStanding.target} perRow={selectedStanding.target > 10 ? 10 : undefined} ink={playerInk(empireMembers(view, team)[0]?.id ?? 0)} /></Tip>
              </div>
            </div>
            <div className="diplo-relation-summary">
              <RelationLines view={view} team={team} />
            </div>
            <div className="diplo-actions-ledger">
              <EmpireActions view={view} team={team} orders={orders} desk={desk} />
            </div>
          </section> : teams.length === 0 && <div className="diplo-empty-stage">
            <div className="diplo-empty-card">
              <span className="diplo-empty-emblem" aria-hidden="true">
                <TreatyEmblem kind="Peace" size={44} />
              </span>
              <h3 className="diplo-empty-title">No empires met yet</h3>
              <StarDivider className="diplo-empty-divider" />
              <p className="muted">Explore the map to meet other empires.</p>
            </div>
          </div>}
          <DiplomaticReplies view={view} />
          {desk.errors.map((e, i) => <p className="order-error" key={i}>{e.text}</p>)}
        </div>
      </div>}
    </div>
  </dialog>;
}
