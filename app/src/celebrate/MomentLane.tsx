import { WonderHistory } from '../ui/WonderHistory';
import { useGuide } from '../ui/guideState';
import { MomentFilm } from './MomentFilm';
import { UnitIntro } from './UnitIntro';
import { NamingCeremony, showNamedUnit } from './NamingCeremony';
import { cancelCelebrationFeedback, feel, useCombatFx } from '../feel';
import { contextFromViews, formatEvent } from '../format';
import { createContext, Suspense, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ComponentType, type MouseEvent, type ReactNode } from 'react';
import { currentCampaign, pendingAlarms, useGame, type TurnReport } from '../store';
import type { Event as GameEvent } from '../types';
import { CrestMedallion } from '../brand/ornaments';
import { RingMedallion, TreatyEmblem } from '../ui/ringMedallion';
import { playerColor } from '../theme';
import { useReducedMotion } from '../ui/useReducedMotion';
import { motionStill } from '../ui/motion';
import { Icon } from '../ui/bits';
import { Amounts } from '../ui/Amounts';
import { PortraitFrame } from '../ui/premium';
import { EmpireCrest, VpSeal } from '../ui/vpParts';
import { momentPicture, vignetteFor } from './momentArt';
import { RewardEmblem } from './RewardEmblem';
import { momentPrimary } from './momentActions';
import { DURATION, heldMoment, momentsForTurn, planMoments, treatyUpkeep, type Counter, type Moment } from './moments';
import { UnlockMomentCard, activateUnlock } from './UnlockMoment';
import { EraUpTakeover, activateEraUp } from './EraUpTakeover';
import { ScoreCheck } from './ScoreCheck';
import { VpTakeover } from './VpTakeover';
import { MeetingTakeover, showMeetingPlace } from './MeetingTakeover';
import { RaidFilm, raidFilmWanted } from './RaidFilm';
import { settleResearch } from './researchSettled';
import { LossesCard } from './LossesCard';
import { FightStrip, useReplayPlaying, useStoryWaits } from './FightStrip';
import { laneDrop } from './laneDrop';
import { researchChosen as isResearchChosen } from '../orders';
import './celebrate.css';

/** Past the last card: the story is over. */
const END = Number.MAX_SAFE_INTEGER;

/** A moment card's one primary (Return), shared with the phone plates (`momentActions.ts`). */
export { momentPrimary };

/** After a replay ends, Esc is ignored this long by the story card that came back (the arming time of the alarm and free-technology screens). */
const ESC_AFTER_REPLAY_MS = 600;
interface Playback { active: Moment | null; /** An unlock card waits behind an open dialog, then returns. */ deferred: boolean; started: number; /** This card stepped aside for a replay and came back: its amounts were already shown. */ returned: boolean; reduced: boolean; collapsed: number; holding: boolean; dismiss(): void; interrupt(): void; more(): void }
/** A press on Turn report, or a plain L, while no report is on screen: it asks for the report the cards hold back. A plain toggle would cancel it (#2535). */
function asksForHeldReport(e: Event): boolean {
  if (document.querySelector('.report, dialog[open]')) return false;
  const target = e.target instanceof Element ? e.target : null;
  if (e.type === 'click') return !!target?.closest('.last-turn');
  return e instanceof KeyboardEvent && (e.key === 'l' || e.key === 'L') && !e.repeat && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey && !e.isComposing
    && !target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]');
}
/** The lane, and any piece of it portalled out of it (`data-moment-lane`). */
const IN_LANE = '.moment-lane, [data-moment-lane]';
const idle: Playback = { active: null, deferred: false, started: 0, returned: false, reduced: false, collapsed: 0, holding: false, dismiss() {}, interrupt() {}, more() {} };
const CelebrationContext = createContext<Playback>(idle);
export const useCelebration = () => useContext(CelebrationContext);

/** Any dialog open (research, Guide, faction picker, a confirmation): a card held for the player waits for it to close. */
function useDialogOpen() {
  const [open, setOpen] = useState(() => !!document.querySelector('dialog[open]'));
  useEffect(() => {
    const check = () => setOpen(!!document.querySelector('dialog[open]'));
    const observer = new MutationObserver(check);
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
    check();
    return () => observer.disconnect();
  }, []);
  return open;
}

/** One bounded, interruptible story per report and viewer. No timers survive a seat/session change. */
export function CelebrationProvider({ children }: { children: ReactNode }) {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const client = useGame((s) => s.client);
  const view = useGame((s) => s.views?.[s.seat]);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const reduced = motionStill(motionOff, animationsOn);
  // A war declared on you (or another alarm) takes the whole screen after your fights (`alarmFlow.ts`): the story
  // waits for it, and a moment it already announced (a lost city) is not told twice.
  const alarmUp = useGame((s) => pendingAlarms(s).length > 0);
  const reopened = useGame((s) => s.unlockReopen);
  const reopenedEra = useGame((s) => s.eraReopen);
  const reopenSeq = useGame((s) => s.unlockReopenSeq);
  const dialogOpen = useDialogOpen();
  // Your fights play first (#2097 Part 2): the turn's story waits for the engagement queue, as the Losses card does, so
  // no card covers the map's central frame while a fight plays there. A card reopened from the report is asked for.
  const fightsFirst = useStoryWaits() && !reopened && !reopenedEra;
  // Read once when the turn's report arrives: marking the film seen as it starts must not reshuffle the cards playing.
  const me = view?.me;
  const raidFilmOk = useMemo(() => !reduced && me !== undefined && raidFilmWanted(currentCampaign(), me), [report, me, reduced]);
  const batch = useMemo(() => {
    // An era-up takeover or unlock card reopened from its report line plays alone, apart from the turn's own story.
    if (reopenedEra && view && !view.finished) {
      // An Age's line replays the score check, after the opener's own era-up; an era line replays the era-up.
      const { era, first, age } = reopenedEra;
      const events: GameEvent[] = age != null
        ? [...(first ? [{ type: 'EraEntered' as const, player: view.me, era, first: true }] : []), { type: 'AgeBegan' as const, era, first: age }]
        : [{ type: 'EraEntered', player: view.me, era, first }];
      // The view is today's, so a replayed score check shows the score now and says so (UI review, 2026-11-22).
      return planMoments(momentsForTurn(events, view.me, null, view, 'replay'));
    }
    if (reopened && view && !view.finished) {
      const [again] = momentsForTurn([{ type: 'TechResearched', player: view.me, tech: reopened }], view.me, null, view);
      return planMoments(again ? [again] : []);
    }
    const told = new Set(report?.alarms?.[seat]?.flatMap((a) => a.events) ?? []);
    // The raid film plays once per game, and never with motion or animations off (the city's card still follows).
    const film = (m: Moment) => !m.raid || raidFilmOk;
    return planMoments((report && view && !view.finished
      ? report.moments?.[seat] ?? momentsForTurn(report.events[seat] ?? [], view.me, null, view) : []).filter((m) => !told.has(m.eventIndex) && film(m)));
  }, [report, seat, view, reopened, reopenedEra, raidFilmOk]);
  const [play, setPlay] = useState<{ report: TurnReport | null; seat: number; client: typeof client; index: number; started: number; released: boolean } | null>(null);
  useEffect(() => {
    // A reopened card is asked for, so it never holds the report back.
    if (!alarmUp && !fightsFirst) setPlay({ report, seat, client, index: 0, started: performance.now(), released: !!useGame.getState().unlockReopen || !!useGame.getState().eraReopen });
  }, [report, seat, client, alarmUp, reopenSeq, fightsFirst]);
  const playRef = useRef(play);
  playRef.current = play;
  const shownCount = useRef(0);
  shownCount.current = batch.shown.length;
  const current = !alarmUp && !fightsFirst && play?.report === report && play?.seat === seat && play?.client === client;
  // Research picked while a held card waited (behind the research screen) settles the card's "Choose research".
  const researchChosen = useGame((s) => { const v = s.views?.[s.seat]; return !!v && isResearchChosen(s.orders[s.seat] ?? [], v.research); });
  const planned = current ? batch.shown[play.index] ?? null : null;
  const settled = useMemo(() => settleResearch(planned, researchChosen), [planned, researchChosen]);
  // A fight replayed from the Losses card plays where a timed card stands: the card steps aside, then comes back.
  const aside = useReplayPlaying() && !!settled && !heldMoment(settled);
  const active = aside ? null : settled;
  // When the card last came back from a replay: an Esc pressed twice to skip the fight must not also close it.
  const wasAside = useRef(false);
  const backAt = useRef(-Infinity);
  if (wasAside.current && !aside) backAt.current = performance.now();
  wasAside.current = aside;
  // A card's start time names one showing of it: the last card seen, and the last seen card that stepped aside. One
  // first reached while a replay plays has shown nothing yet.
  const seenStart = useRef<number | null>(null);
  const asideStart = useRef<number | null>(null);
  if (active && play) seenStart.current = play.started;
  if (aside && play && seenStart.current === play.started) asideStart.current = play.started;
  const unlockUp = useRef(false);
  const dismiss = useCallback(() => {
    // A reopened card stands alone: closing it ends that story, never replays the turn's.
    if (useGame.getState().unlockReopen || useGame.getState().eraReopen) {
      // A reopened Age plays its era-up and score check in turn, then ends.
      if (playRef.current && playRef.current.index + 1 < shownCount.current) { setPlay((p) => p ? { ...p, index: p.index + 1, started: performance.now(), released: true } : p); return; }
      useGame.getState().set({ unlockReopen: null, eraReopen: null }); setPlay((p) => p ? { ...p, index: END, released: true } : p); return;
    }
    setPlay((p) => p ? { ...p, index: p.index + 1, started: performance.now(), released: true } : p);
  }, []);
  // A card held for the player ignores stray gestures (map pans, taps, an opened report): only its own controls close it
  // (a natural wonder card with nothing to claim also closes on a tap on its backdrop, see `MomentCardFilm`).
  const interrupt = useCallback(() => { if (unlockUp.current) return; cancelCelebrationFeedback(); setPlay((p) => p ? { ...p, index: END } : p); }, []);
  unlockUp.current = heldMoment(active);
  useEffect(() => {
    // An unlock card waits for the player: only its own controls, Return and Esc close it.
    if (!active || heldMoment(active)) return;
    const timer = setTimeout(dismiss, DURATION[active.tier]);
    return () => clearTimeout(timer);
  }, [active, dismiss]);
  // Derive the initial hold before the playback effect runs, avoiding a one-frame report flash.
  const holding = alarmUp || (current ? !!active && play.index === 0 && !play.released : batch.shown.length > 0);
  useEffect(() => {
    // The report is asked for and opens once the story lets it; the fight or the card on screen stays.
    const ask = (e: Event) => { if (asksForHeldReport(e)) { e.preventDefault(); e.stopPropagation(); useGame.getState().set({ reportOpen: true }); } };
    // A card stepped aside for a replay still ends as it would on screen: the map taken or the report opened, not Skip.
    const active = settled;
    if (!active) {
      // Your fights, or an alarm, come first and hold the report too.
      if (!holding) return;
      window.addEventListener('keydown', ask, true);
      window.addEventListener('click', ask, true);
      return () => { window.removeEventListener('keydown', ask, true); window.removeEventListener('click', ask, true); };
    }
    // A card held for the player ignores pointers (a map pan or a click on End Turn leaves it up; a natural wonder card
    // with nothing to claim closes instead, see `MomentCardFilm`);
    // only its own buttons, Return and Esc act, and never while a dialog covers the screen.
    if (heldMoment(active)) {
      const card = active.unlock;
      const eraUp = active.eraUp;
      const held = (e: KeyboardEvent) => {
        if (e.defaultPrevented || document.querySelector('dialog[open]')) return;
        // Film and card guards can mount after this listener when the queue advances.
        // Their ownership must not depend on capture-listener registration order.
        if (document.querySelector('.moment-lane .et-cine')) return;
        if (e.repeat && (e.key === 'Enter' || e.key === 'Escape')) { e.preventDefault(); e.stopImmediatePropagation(); return; }
        if ((e.key === 'Enter' || e.key === 'Escape') && document.querySelector('.moment-lane [data-settling="true"]')) return;
        const target = e.target instanceof Element ? e.target : null;
        const plain = !e.repeat && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey;
        const typing = !!target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]');
        if (e.key === 'Enter' && target?.closest('[data-unit-intro-guide], [data-wonder-history], a[href], summary')) return;
        // The naming ceremony's rename form owns its keys (Return saves, Esc cancels), and Return on
        // its Rename button opens the form rather than closing the ceremony.
        if (target?.closest('[data-naming-rename]')) return;
        if (e.key === 'Enter' && target?.closest('[data-naming-rename-open]')) return;
        // Return takes the primary and Esc puts it off; neither reaches End Turn or the map, and neither drops the cards queued behind.
        if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); dismiss(); }
        else if (e.key === 'Enter' && plain && !typing && !(target?.closest('button, a[href], summary') && !target.closest(IN_LANE))) {
          e.preventDefault(); e.stopPropagation(); dismiss(); if (card) activateUnlock(card); else if (eraUp) activateEraUp(eraUp); else if (active.meeting) showMeetingPlace(active.meeting); else if (active.naming) showNamedUnit(active.naming); else if (active.wonder || active.naturalWonder) momentPrimary(active).act();
        } else if ((e.key === 't' || e.key === 'T') && plain && !typing && (card?.chooseNext || eraUp?.primary === 'research')) dismiss(); // the game opens the tech panel
      };
      window.addEventListener('keydown', held, true);
      window.addEventListener('keydown', ask, true);
      window.addEventListener('click', ask, true);
      return () => { window.removeEventListener('keydown', held, true); window.removeEventListener('keydown', ask, true); window.removeEventListener('click', ask, true); };
    }
    const pointer = (e: Event) => {
      const target = e.target instanceof Element ? e.target : null;
      // A lane piece drawn elsewhere by portal (the phone's timed strip and loss notice, in the shell's notices column) is still the lane.
      // Its own buttons end the card, and that releases the held report. Released on pointerdown, the phone's report sheet
      // opened under the finger and the strip's tap never landed (#2535).
      if (target?.closest(IN_LANE)) return;
      // Let a control's tap finish before collapsing the lane: moving the phone selection
      // dock on pointerdown would move its button away before pointerup can deliver the click.
      if (e.type === 'pointerdown' && target?.closest('button, a, input, select, summary, [role="button"]')) return;
      if (asksForHeldReport(e)) { e.preventDefault(); e.stopPropagation(); useGame.getState().set({ reportOpen: true }); interrupt(); return; }
      // On a phone the due report is a sheet over the map: a press on the map puts it away, as a tapped strip does (#2535).
      if (e.type === 'pointerdown' && target?.closest('.mobile-game [data-game-map]')) useGame.getState().set({ reportOpen: false });
      interrupt();
    };
    // Escape peels one layer: skipping the story must not also cancel the report it was holding.
    const key = (e: KeyboardEvent) => {
      // A deferred moment must leave Escape to the open dialog; it resumes afterward.
      if (e.defaultPrevented || document.querySelector('dialog[open]')) return;
      // Out of sight, it leaves Escape to the fight (Skip) and Return to the game; Return takes the player on (a
      // production picker, the next turn), so the story ends there as it does on a map press. Return on the strip's own
      // Skip is only a skip.
      if (aside && e.key !== 'l' && e.key !== 'L') { if (e.key === 'Enter' && !e.repeat && !(e.target instanceof Element && e.target.closest('.fight-strip'))) interrupt(); return; }
      if (e.key === 'Escape') {
        e.preventDefault();
        // A held key, or the second press of a double Esc that skipped a replay, is not a second decision.
        if (!e.repeat && performance.now() - backAt.current >= ESC_AFTER_REPLAY_MS) interrupt();
        return;
      }
      if (asksForHeldReport(e)) { e.preventDefault(); e.stopPropagation(); useGame.getState().set({ reportOpen: true }); interrupt(); return; }
      // A shown card owns Return (its primary) and L (the turn report it was holding) until it ends.
      if (active.tier === 'minor') return;
      const target = e.target instanceof Element ? e.target : null;
      const plain = !e.repeat && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey && !e.isComposing;
      if (!plain || target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]')) return;
      if (e.key === 'Enter' && !(target?.closest('button, a[href], summary') && !target.closest(IN_LANE))) {
        e.preventDefault(); e.stopPropagation(); feel.select(); momentPrimary(active).act(); dismiss();
      } else if (e.key === 'l' || e.key === 'L') {
        e.preventDefault(); e.stopPropagation(); useGame.getState().set({ reportOpen: true }); interrupt();
      }
    };
    // Observe the gesture; never cancel it or swallow the order/End Turn underneath.
    window.addEventListener('pointerdown', pointer, true);
    window.addEventListener('click', pointer, true);
    window.addEventListener('keydown', key, true);
    return () => { window.removeEventListener('pointerdown', pointer, true); window.removeEventListener('click', pointer, true); window.removeEventListener('keydown', key, true); };
  }, [settled, aside, holding, dismiss, interrupt]);
  const more = () => {
    interrupt();
    const firstCollapsed = batch.collapsed[0];
    const event = firstCollapsed ? report?.events[seat]?.[firstCollapsed.eventIndex] : undefined;
    const category = event && view ? formatEvent(event, contextFromViews(null, view)).category : undefined;
    useGame.getState().set({ reportOpen: true, reportFocus: category });
  };
  return <CelebrationContext.Provider value={{ active, deferred: heldMoment(active) && dialogOpen, started: play?.started ?? 0, returned: !!active && asideStart.current === play?.started, reduced, collapsed: active ? batch.collapsed.length : 0, holding, dismiss, interrupt, more }}>{children}</CelebrationContext.Provider>;
}

export function CounterDelta({ counter }: { counter: Counter }) {
  const { active, returned, reduced } = useCelebration();
  const amount = active?.deltas.filter((d) => d.counter === counter).reduce((n, d) => n + d.amount, 0) ?? 0;
  if (!amount || returned) return null;
  return <span key={active!.id} className={`celebrate-delta ${amount < 0 ? 'cost' : ''} ${reduced ? 'reduced' : ''}`} data-celebrate-delta={counter}>{amount > 0 ? '+' : '−'}{Math.abs(amount)}</span>;
}

/** The phone shell's plates (mobile/moments/): which held cards it draws, and the plate that draws them. With the phone
 * shell on, the Losses card is a short notice in the shell's notices column. */
export interface PhoneMoments { draws(card: Moment): boolean; Plate: ComponentType<{ card: Moment; dismiss(): void; reduced: boolean; more?: { count: number; open(): void } }> }

export function MomentLane({ phone }: { phone?: PhoneMoments }) {
  const { active, deferred, reduced, collapsed, dismiss, more } = useCelebration();
  const lane = useRef<HTMLDivElement>(null);
  const card = active && active.tier !== 'minor' ? active : null;
  // On the phone shell a plate draws this card in place of its desktop takeover; the lane keeps its keys and timing.
  const plate = !!phone && !!card && phone.draws(card);
  const Plate = phone?.Plate;
  const picture = card ? momentPicture(card) : null;
  const vignette = card && !heldMoment(card) ? vignetteFor(card) : null;
  // Global layout owns the reservations; publish the actual card + overflow-chip height so
  // reports and phone selection panels can share the screen without guessing text/font sizes.
  useLayoutEffect(() => {
    const el = lane.current, game = el?.closest<HTMLElement>('.game');
    if (!el || !game) return;
    // A wide leader ribbon (8 empires at 1000 px) reaches over the lane: the card then sits under it (#2167).
    const ribbon = game.querySelector<HTMLElement>('.leader-ribbon');
    let drop = 0;
    const measure = () => {
      const plain = el.querySelector<HTMLElement>(':scope > .moment-card:not(.unlock)');
      // Layout boxes, not the card's own rectangle: that one moves while the card's entrance plays.
      const at = el.getBoundingClientRect(), left = at.left + (plain?.offsetLeft ?? 0);
      drop = plain && ribbon ? laneDrop({ left, right: left + plain.offsetWidth, top: at.top, bottom: at.bottom }, ribbon.getBoundingClientRect(), drop) : 0;
      game.style.setProperty('--moment-lane-drop', `${drop}px`);
      game.style.setProperty('--moment-lane-height', `${el.offsetHeight + drop}px`);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    if (ribbon) observer.observe(ribbon);
    return () => { observer.disconnect(); game.style.removeProperty('--moment-lane-height'); game.style.removeProperty('--moment-lane-drop'); };
  }, [card, collapsed]);
  return <>
    <div ref={lane} className={`moment-lane ${reduced ? 'reduced' : ''} ${card?.tier === 'legendary' ? 'legendary-lane' : ''}`} data-overlay-slot="story" data-testid="moment-lane">
      {card?.unlock && !plate && !deferred && <UnlockMomentCard moment={card} dismiss={dismiss} />}
      {card?.eraUp && !plate && !deferred && <EraUpTakeover moment={card} dismiss={dismiss} />}
      {card?.vp && !card.wonder && !plate && !deferred && <VpTakeover moment={card} dismiss={dismiss} />}
      {card?.scoreCheck && !plate && !deferred && <ScoreCheck moment={card} dismiss={dismiss} />}
      {card?.unitIntro && !plate && !deferred && <UnitIntro key={card.id} card={card.unitIntro} dismiss={dismiss} />}
      {card?.naming && !plate && !deferred && <NamingCeremony key={card.id} card={card.naming} dismiss={dismiss} />}
      {card?.raid && !plate && !deferred && <RaidFilm moment={card} campaign={currentCampaign()} dismiss={dismiss} />}
      {plate && Plate && !deferred && <Suspense fallback={null}><Plate key={card.id} card={card} dismiss={dismiss} reduced={reduced} more={collapsed > 0 ? { count: collapsed, open: more } : undefined} /></Suspense>}
      {card?.meeting && !plate && !deferred && <MomentFilm key={card.id} moment={card}><MeetingTakeover moment={card} dismiss={dismiss} /></MomentFilm>}
      {card && !plate && (!heldMoment(card) || ((card.wonder || card.naturalWonder) && !deferred)) && <MomentCardFilm key={card.id} card={card} dismiss={dismiss}><article key={card.id} className={`moment-card ${card.tier} ${card.partner ? 'partner' : ''} ${card.loss ? 'loss' : ''} ${card.wonder || card.naturalWonder ? 'moment-world-wonder' : ''}`} role={card.wonder || card.naturalWonder ? 'dialog' : undefined} aria-modal={card.wonder || card.naturalWonder ? true : undefined} data-tier={card.tier} data-game-overlay={card.wonder || card.naturalWonder ? 'wonder' : undefined} aria-label={card.title} onClick={(e) => { if (!card.wonder && !card.naturalWonder && !(e.target as Element).closest('button, a, summary')) dismiss(); }}>
        <button className="moment-dismiss" aria-label="Dismiss celebration" onClick={dismiss}><Icon name="ui-cross" size={14} /></button>
        {(card.kicker ?? (card.partner ? 'From your ally' : null)) && <div className="moment-kicker">{card.kicker ?? 'From your ally'}</div>}
        <div className="moment-body">
        <div className="moment-heading">
          {vignette && <img className="moment-vignette" src={vignette} alt="" />}
          {card.treaty ? <span className="moment-treaty" data-testid="moment-treaty">
              <CrestMedallion faction={card.treaty.ours.faction} color={playerColor(card.treaty.ours.id)} size={40} />
              <span className="moment-treaty-emblem"><TreatyEmblem kind={card.treaty.kind} size={44} /></span>
              <CrestMedallion faction={card.treaty.theirs.faction} color={playerColor(card.treaty.theirs.id)} size={40} />
            </span>
            : card.frame ? <span className="moment-frame"><PortraitFrame faction={card.frame} fallen crestSize={30} style={{ ['--pw' as string]: '84px', ['--ph' as string]: '104px' }} />{card.seal ? <VpSeal vp={card.seal} /> : null}</span>
            : picture ? <img className="moment-wonder-art" src={picture} alt="" /> :
            <span className="moment-crest"><span className="moment-rays" aria-hidden="true" />
              {card.goalMark ? <RingMedallion icon={card.goalMark} tone={card.loss ? 'hollow' : 'gilt'} size={card.tier === 'legendary' ? 72 : 56}
                  badge={(card.unknown ? <EmpireCrest e={{ faction: card.faction, ink: playerColor(card.owner), unmet: true }} size={card.tier === 'legendary' ? 30 : 24} /> : <CrestMedallion faction={card.faction} color={playerColor(card.owner)} size={card.tier === 'legendary' ? 30 : 24} />)} />
                : card.emblem ? <RewardEmblem kind={card.emblem} color={playerColor(card.owner)} size={card.tier === 'legendary' ? 88 : 68} />
                : (card.unknown ? <EmpireCrest e={{ faction: card.faction, ink: playerColor(card.owner), unmet: true }} size={card.tier === 'legendary' ? 64 : 40} /> : <CrestMedallion faction={card.faction} color={playerColor(card.owner)} size={card.tier === 'legendary' ? 64 : 40} />)}</span>}
          <h2>{card.title}</h2>
          {card.place && <p className="moment-place">{card.place}</p>}
        </div>
        {card.gains?.length ? <ul className="moment-effect moment-gains" aria-label="You gained">
          {card.gains.map((g) => <li key={g.text}>{!g.icon.startsWith('yield-') && <Icon name={g.icon} size={24} />}<b><Amounts text={g.text} /></b></li>)}
        </ul> : <p className="moment-effect plain"><span><Amounts text={card.effect} /></span></p>}
        {(card.treaty?.gold || card.treaty?.upkeep !== undefined) && <div className="moment-treaty-terms">
        {card.treaty?.gold && <p className={`moment-treaty-gold ${card.treaty.gold.received ? 'gain' : 'cost'}`} data-testid="moment-treaty-gold"><b><Amounts text={card.treaty.gold.text} /></b></p>}
        {card.treaty?.upkeep !== undefined && <p className={`moment-treaty-gold ${card.treaty.upkeep ? 'cost' : ''}`} data-testid="moment-treaty-upkeep"><b><Amounts text={treatyUpkeep(card.treaty)!} /></b></p>}
        </div>}
        {card.lore && !card.wonder && <p className="moment-lore">“{card.lore}”</p>}
        {card.details.length > 0 && <div className="moment-details">{card.details.map((text) => <p key={text}><Amounts text={text} /></p>)}</div>}
        {card.wonder && <WonderHistory kind={card.wonder} heading={false} />}
        </div>
        <footer>
          {card.wonder && <button className="btn quiet" data-wonder-history onClick={() => useGuide.getState().show('victory')}>History in How to Play</button>}
          <button className="btn primary moment-primary" data-primary-action onClick={() => { feel.select(); momentPrimary(card).act(); dismiss(); }}>
            {momentPrimary(card).label} <span className="kbd">Return</span></button>
        </footer>
      </article></MomentCardFilm>}
      <FightStrip phone={!!phone} />
      <LossesCard phone={!!phone} />
      {collapsed > 0 && !plate && <button className="moment-more" onClick={more}>+{collapsed} more <span>in the turn report</span></button>}
      <span className="sr-only" role="status" aria-live="polite" aria-atomic="true">{active ? active.vp ? `VP scored. ${active.vp.how} ${active.vp.total} of ${active.vp.target}.` : `${active.title}. ${active.effect}` : ''}</span>
    </div>
  </>;
}

function MomentCardFilm({ card, dismiss, children }: { card: Moment; dismiss: () => void; children: ReactNode }) {
  // The backdrop still catches every tap (a stray tap must never end the turn), but a card with nothing to claim
  // closes on a tap beside it, so a tap aimed at End turn closes the card and the next one works.
  const outside = (e: MouseEvent<HTMLDivElement>) => {
    if (!card.noReward || e.target !== e.currentTarget || e.currentTarget.closest('[data-settling="true"]')) return;
    e.stopPropagation(); dismiss();
  };
  if (card.wonder || card.naturalWonder) return <MomentFilm moment={card}><div className="world-wonder-backdrop" data-game-overlay="wonder" onClick={outside}>{children}</div></MomentFilm>;
  return children;
}
