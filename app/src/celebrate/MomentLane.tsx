import { useMissionsUi } from '../missions/state';
import { WonderHistory } from '../ui/WonderHistory';
import { useGuide } from '../ui/guideState';
import { MomentFilm } from './MomentFilm';
import { UnitIntro } from './UnitIntro';
import { NamingCeremony, showNamedUnit } from './NamingCeremony';
import { cancelCelebrationFeedback, feel, useCombatFx } from '../feel';
import { contextFromViews, formatEvent } from '../format';
import { createContext, Suspense, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ComponentType, type MouseEvent, type ReactNode } from 'react';
import { pendingAlarms, useGame, type TurnReport } from '../store';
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
import { chooseResearch, momentPrimary, FILM_SETTLE_MS } from './momentActions';
import { DURATION, heldMoment, momentsForTurn, planMoments, treatyUpkeep, type Counter, type Moment } from './moments';
import { UnlockMomentCard, activateUnlock } from './UnlockMoment';
import { EraUpTakeover, activateEraUp } from './EraUpTakeover';
import { ScoreCheck } from './ScoreCheck';
import { ChapterTakeover } from './ChapterTakeover';
import { VpTakeover } from './VpTakeover';
import { MeetingTakeover, showMeetingPlace } from './MeetingTakeover';
import { RaidFilm, raidFilmWanted } from './RaidFilm';
import { useFilmScope } from './filmScope';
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
interface Playback { active: Moment | null; /** An unlock card waits behind an open dialog, then returns. */ deferred: boolean; started: number; /** This card stepped aside for a replay and came back: its amounts were already shown. */ returned: boolean; reduced: boolean; collapsed: number; holding: boolean; /** A raid film just finished: Enter/Escape stay guarded while the next card settles. */ postFilmSettling: boolean; markFilmDone(): void; dismiss(): void; interrupt(): void; more(): void }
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
const idle: Playback = { active: null, deferred: false, started: 0, returned: false, reduced: false, collapsed: 0, holding: false, postFilmSettling: false, markFilmDone() {}, dismiss() {}, interrupt() {}, more() {} };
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
  // Choosing a mission's city on the map holds the cards behind it, as a dialog does.
  const picking = useMissionsUi((s) => !!s.picking);
  const dialogOpen = useDialogOpen() || picking;
  const dialogOpenRef = useRef(dialogOpen);
  dialogOpenRef.current = dialogOpen;
  // Your fights play first (#2097 Part 2): the turn's story waits for the engagement queue, as the Losses card does, so
  // no card covers the map's central frame while a fight plays there. A card reopened from the report is asked for.
  const fightsFirst = useStoryWaits() && !reopened && !reopenedEra;
  // Read once when the turn's report arrives: marking the film seen as it starts must not reshuffle the cards playing.
  const me = view?.me;
  const filmScope = useFilmScope();
  const raidFilmOk = useMemo(() => !reduced && me !== undefined && raidFilmWanted(filmScope, me), [filmScope, report, me, reduced]);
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
  const [postFilmSettling, setPostFilmSettling] = useState(false);
  const postFilmSettlingRef = useRef(false);
  const markFilmDone = useCallback(() => {
    postFilmSettlingRef.current = true;
    setPostFilmSettling(true);
  }, []);
  useEffect(() => {
    if (!postFilmSettling) return;
    const timer = setTimeout(() => {
      postFilmSettlingRef.current = false;
      setPostFilmSettling(false);
    }, FILM_SETTLE_MS);
    return () => clearTimeout(timer);
  }, [postFilmSettling]);
  useEffect(() => {
    if (current) return;
    postFilmSettlingRef.current = false;
    setPostFilmSettling(false);
  }, [current]);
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
    // Timed cards pause while a modal dialog covers the screen, resuming cleanly when it closes.
    if (!active || heldMoment(active) || dialogOpen) return;
    const timer = setTimeout(dismiss, DURATION[active.tier]);
    return () => clearTimeout(timer);
  }, [active, dialogOpen, dismiss]);
  // Derive the initial hold before the playback effect runs, avoiding a one-frame report flash.
  const holding = alarmUp || (current ? !!active && play.index === 0 && !play.released : batch.shown.length > 0);
  useEffect(() => {
    // The report is asked for and opens once the story lets it; the fight or the card on screen stays.
    const ask = (e: Event) => {
      if (!asksForHeldReport(e)) return;
      e.preventDefault();
      e.stopPropagation();
      const { report, seat, set } = useGame.getState();
      if (report) set({ reportOpen: true, heldReportRequest: { report, seat } });
    };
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
        if (e.defaultPrevented || dialogOpenRef.current || document.querySelector('dialog[open]')) return;
        // Film, raid combat-wait, and card guards can mount after this listener when the queue advances.
        // Their ownership must not depend on capture-listener registration order.
        if (document.querySelector('.moment-lane .et-cine')) return;
        if (active.raid || document.querySelector('.moment-lane [data-raid-phase="waiting-combat"]')) {
          if (e.key === 'Enter' && !e.isComposing && !e.metaKey && !e.ctrlKey && !e.altKey) {
            const target = e.target instanceof Element ? e.target : null;
            const typing = !!target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]');
            if (!typing && !target?.closest('button, a[href], summary')) {
              e.preventDefault();
              e.stopImmediatePropagation();
            }
          }
          return;
        }
        if (postFilmSettlingRef.current && (e.key === 'Enter' || e.key === 'Escape')) { e.preventDefault(); e.stopImmediatePropagation(); return; }
        if (e.repeat && (e.key === 'Enter' || e.key === 'Escape')) { e.preventDefault(); e.stopImmediatePropagation(); return; }
        if ((e.key === 'Enter' || e.key === 'Escape') && document.querySelector('.moment-lane [data-settling="true"]')) return;
        const target = e.target instanceof Element ? e.target : null;
        const plain = !e.repeat && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey;
        const typing = !!target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]');
        if (e.key === 'Enter' && target?.closest('[data-unit-intro-guide], [data-wonder-history], a[href], summary')) return;
        // The naming ceremony's rename form owns its keys while open (even if focus leaves the form),
        // and Return on its Rename button opens the form rather than closing the ceremony.
        if (document.querySelector('.moment-lane [data-naming-rename]')) return;
        if (e.key === 'Enter' && target?.closest('[data-naming-rename-open]')) return;
        // Return takes the primary and Esc puts it off; neither reaches End Turn or the map, and neither drops the cards queued behind.
        if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); dismiss(); }
        else if (e.key === 'Enter' && plain && !typing && !(target?.closest('button, a[href], summary') && !target.closest(IN_LANE))) {
          e.preventDefault(); e.stopPropagation(); dismiss(); if (card) activateUnlock(card); else if (eraUp) activateEraUp(eraUp); else if (active.chapter) momentPrimary(active).act(); else if (active.meeting) showMeetingPlace(active.meeting); else if (active.naming) showNamedUnit(active.naming); else if (active.wonder || active.naturalWonder || active.eliminated) momentPrimary(active).act();
        } else if ((e.key === 't' || e.key === 'T') && plain && !e.isComposing && !typing && (card?.chooseNext || eraUp?.primary === 'research')) {
          // Open research before the card releases the requested report to the drawer.
          e.preventDefault(); e.stopPropagation(); dismiss(); chooseResearch();
        }
      };
      window.addEventListener('keydown', held, true);
      window.addEventListener('keydown', ask, true);
      window.addEventListener('click', ask, true);
      return () => { window.removeEventListener('keydown', held, true); window.removeEventListener('keydown', ask, true); window.removeEventListener('click', ask, true); };
    }
    const pointer = (e: Event) => {
      const target = e.target instanceof Element ? e.target : null;
      // While a modal dialog owns input (or a click originates inside a closing dialog), leave the paused timed story intact.
      if (dialogOpenRef.current || document.querySelector('dialog[open]') || target?.closest('dialog')) return;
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
      if (e.defaultPrevented || dialogOpenRef.current || document.querySelector('dialog[open]')) return;
      if (postFilmSettlingRef.current && (e.key === 'Enter' || e.key === 'Escape')) { e.preventDefault(); e.stopImmediatePropagation(); return; }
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
  return <CelebrationContext.Provider value={{ active, deferred: heldMoment(active) && dialogOpen, started: play?.started ?? 0, returned: !!active && asideStart.current === play?.started, reduced, collapsed: active ? batch.collapsed.length : 0, holding, postFilmSettling, markFilmDone, dismiss, interrupt, more }}>{children}</CelebrationContext.Provider>;
}

export function CounterDelta({ counter }: { counter: Counter }) {
  const { active, returned, reduced } = useCelebration();
  const amount = active?.deltas.filter((d) => d.counter === counter).reduce((n, d) => n + d.amount, 0) ?? 0;
  if (!amount || returned) return null;
  return <span key={active!.id} className={`celebrate-delta ${amount < 0 ? 'cost' : ''} ${reduced ? 'reduced' : ''}`} data-celebrate-delta={counter}>{amount > 0 ? '+' : '−'}{Math.abs(amount)}</span>;
}

/** The phone shell's plates (mobile/moments/): which held cards it draws, and the plate that draws them. With the phone
 * shell on, the Losses card is a short notice in the shell's notices column. */
export interface PhoneMoments { draws(card: Moment): boolean; Plate: ComponentType<{ card: Moment; dismiss(): void; onFilmDone?(): void; reduced: boolean; more?: { count: number; open(): void } }> }

/** Mutually exclusive presentation variant for the active moment, preventing multi-takeover render collisions. */
export type MomentPresentation =
  | { kind: 'none' }
  | { kind: 'deferred'; card: Moment }
  | { kind: 'plate'; card: Moment }
  | { kind: 'unlock'; card: Moment }
  | { kind: 'eraUp'; card: Moment }
  | { kind: 'scoreCheck'; card: Moment }
  | { kind: 'chapter'; card: Moment }
  | { kind: 'unitIntro'; card: Moment }
  | { kind: 'naming'; card: Moment }
  | { kind: 'raid'; card: Moment }
  | { kind: 'meeting'; card: Moment }
  | { kind: 'wonder'; card: Moment }
  | { kind: 'vp'; card: Moment }
  | { kind: 'card'; card: Moment };

export function momentPresentation(card: Moment | null, plate: boolean, deferred: boolean): MomentPresentation {
  if (!card) return { kind: 'none' };
  if (deferred && heldMoment(card)) return { kind: 'deferred', card };
  if (plate) return { kind: 'plate', card };
  if (card.unlock) return { kind: 'unlock', card };
  if (card.eraUp) return { kind: 'eraUp', card };
  if (card.scoreCheck) return { kind: 'scoreCheck', card };
  if (card.chapter) return { kind: 'chapter', card };
  if (card.unitIntro) return { kind: 'unitIntro', card };
  if (card.naming) return { kind: 'naming', card };
  if (card.raid) return { kind: 'raid', card };
  if (card.meeting) return { kind: 'meeting', card };
  if (card.wonder || card.naturalWonder || card.eliminated) return { kind: 'wonder', card };
  if (card.vp) return { kind: 'vp', card };
  return { kind: 'card', card };
}

export function MomentLane({ phone }: { phone?: PhoneMoments }) {
  const { active, deferred, reduced, collapsed, postFilmSettling, markFilmDone, dismiss, more } = useCelebration();
  const filmScope = useFilmScope();
  const lane = useRef<HTMLDivElement>(null);
  const card = active && active.tier !== 'minor' ? active : null;
  // On the phone shell a plate draws this card in place of its desktop takeover; the lane keeps its keys and timing.
  const plate = !!phone && !!card && phone.draws(card);
  const Plate = phone?.Plate;
  const presentation = momentPresentation(card, plate && !!Plate, deferred);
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
  const renderCard = (c: Moment) => <MomentCardFilm key={c.id} card={c} dismiss={dismiss}><article key={c.id} className={`moment-card ${c.tier} ${c.partner ? 'partner' : ''} ${c.loss ? 'loss' : ''} ${c.keepDetails ? 'keep-details' : ''} ${c.wonder || c.naturalWonder || c.eliminated ? 'moment-world-wonder' : ''}`} role={c.wonder || c.naturalWonder || c.eliminated ? 'dialog' : undefined} aria-modal={c.wonder || c.naturalWonder || c.eliminated ? true : undefined} data-tier={c.tier} data-game-overlay={c.wonder || c.naturalWonder || c.eliminated ? 'wonder' : undefined} aria-label={c.title} onClick={(e) => { if (!c.wonder && !c.naturalWonder && !c.eliminated && !(e.target as Element).closest('button, a, summary')) dismiss(); }}>
        <button className="moment-dismiss" aria-label="Dismiss celebration" onClick={dismiss}><Icon name="ui-cross" size={14} /></button>
        {(c.kicker ?? (c.partner ? 'From your ally' : null)) && <div className="moment-kicker">{c.kicker ?? 'From your ally'}</div>}
        <div className="moment-body">
        <div className="moment-heading">
          {vignette && <img className="moment-vignette" src={vignette} alt="" />}
          {c.treaty ? <span className="moment-treaty" data-testid="moment-treaty">
              <CrestMedallion faction={c.treaty.ours.faction} color={playerColor(c.treaty.ours.id)} size={40} />
              <span className="moment-treaty-emblem"><TreatyEmblem kind={c.treaty.kind} size={44} /></span>
              <CrestMedallion faction={c.treaty.theirs.faction} color={playerColor(c.treaty.theirs.id)} size={40} />
            </span>
            : c.frame ? <span className="moment-frame"><PortraitFrame faction={c.frame} fallen crestSize={30} style={{ ['--pw' as string]: '84px', ['--ph' as string]: '104px' }} />{c.seal ? <VpSeal vp={c.seal} /> : null}</span>
            : picture ? <img className="moment-wonder-art" src={picture} alt="" /> :
            <span className="moment-crest"><span className="moment-rays" aria-hidden="true" />
              {c.goalMark ? <RingMedallion icon={c.goalMark} tone={c.loss ? 'hollow' : 'gilt'} size={c.tier === 'legendary' ? 72 : 56}
                  badge={(c.unknown ? <EmpireCrest e={{ faction: c.faction, ink: playerColor(c.owner), unmet: true }} size={c.tier === 'legendary' ? 30 : 24} /> : <CrestMedallion faction={c.faction} color={playerColor(c.owner)} size={c.tier === 'legendary' ? 30 : 24} />)} />
                : c.emblem ? <RewardEmblem kind={c.emblem} color={playerColor(c.owner)} size={c.tier === 'legendary' ? 88 : 68} />
                : (c.unknown ? <EmpireCrest e={{ faction: c.faction, ink: playerColor(c.owner), unmet: true }} size={c.tier === 'legendary' ? 64 : 40} /> : <CrestMedallion faction={c.faction} color={playerColor(c.owner)} size={c.tier === 'legendary' ? 64 : 40} />)}</span>}
          <h2>{c.title}</h2>
          {c.place && <p className="moment-place">{c.place}</p>}
        </div>
        {c.gains?.length ? <ul className="moment-effect moment-gains" aria-label="You gained">
          {c.gains.map((g) => <li key={g.text}>{!g.icon.startsWith('yield-') && <Icon name={g.icon} size={24} />}<b><Amounts text={g.text} /></b></li>)}
        </ul> : <p className="moment-effect plain"><span><Amounts text={c.effect} /></span></p>}
        {(c.treaty?.gold || c.treaty?.upkeep !== undefined) && <div className="moment-treaty-terms">
        {c.treaty?.gold && <p className={`moment-treaty-gold ${c.treaty.gold.received ? 'gain' : 'cost'}`} data-testid="moment-treaty-gold"><b><Amounts text={c.treaty.gold.text} /></b></p>}
        {c.treaty?.upkeep !== undefined && <p className={`moment-treaty-gold ${c.treaty.upkeep ? 'cost' : ''}`} data-testid="moment-treaty-upkeep"><b><Amounts text={treatyUpkeep(c.treaty)!} /></b></p>}
        </div>}
        {c.lore && !c.wonder && <p className="moment-lore">“{c.lore}”</p>}
        {c.details.length > 0 && <div className="moment-details">{c.details.map((text) => <p key={text}><Amounts text={text} /></p>)}</div>}
        {c.wonder && <WonderHistory kind={c.wonder} heading={false} />}
        </div>
        <footer>
          {c.wonder && <button className="btn quiet" data-wonder-history onClick={() => useGuide.getState().show('victory')}>History in How to Play</button>}
          <button className="btn primary moment-primary" data-primary-action onClick={() => { feel.select(); momentPrimary(c).act(); dismiss(); }}>
            {momentPrimary(c).label} <span className="kbd">Return</span></button>
        </footer>
      </article></MomentCardFilm>;
  return <>
    <div ref={lane} className={`moment-lane ${reduced ? 'reduced' : ''} ${card?.tier === 'legendary' ? 'legendary-lane' : ''}`} data-overlay-slot="story" data-testid="moment-lane" data-settling={postFilmSettling || undefined}>
      {presentation.kind === 'unlock' && <UnlockMomentCard key={presentation.card.id} moment={presentation.card} dismiss={dismiss} />}
      {presentation.kind === 'eraUp' && <EraUpTakeover key={presentation.card.id} moment={presentation.card} dismiss={dismiss} />}
      {presentation.kind === 'vp' && <VpTakeover key={presentation.card.id} moment={presentation.card} dismiss={dismiss} />}
      {presentation.kind === 'chapter' && <ChapterTakeover key={presentation.card.id} moment={presentation.card} dismiss={dismiss} />}
      {presentation.kind === 'scoreCheck' && <ScoreCheck key={presentation.card.id} moment={presentation.card} dismiss={dismiss} />}
      {presentation.kind === 'unitIntro' && <UnitIntro key={presentation.card.id} card={presentation.card.unitIntro!} dismiss={dismiss} />}
      {presentation.kind === 'naming' && <NamingCeremony key={presentation.card.id} card={presentation.card.naming!} dismiss={dismiss} />}
      {presentation.kind === 'raid' && <RaidFilm key={presentation.card.id} moment={presentation.card} campaign={filmScope} dismiss={dismiss} onFilmDone={markFilmDone} />}
      {presentation.kind === 'plate' && Plate && <Suspense fallback={null}><Plate key={presentation.card.id} card={presentation.card} dismiss={dismiss} onFilmDone={markFilmDone} reduced={reduced} more={collapsed > 0 ? { count: collapsed, open: more } : undefined} /></Suspense>}
      {presentation.kind === 'meeting' && <MomentFilm key={presentation.card.id} moment={presentation.card}><MeetingTakeover moment={presentation.card} dismiss={dismiss} /></MomentFilm>}
      {(presentation.kind === 'wonder' || presentation.kind === 'card') && renderCard(presentation.card)}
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
  if (card.wonder || card.naturalWonder || card.eliminated) return <MomentFilm moment={card} dismiss={dismiss}><div className="world-wonder-backdrop" data-game-overlay="wonder" onClick={outside}>{children}</div></MomentFilm>;
  return children;
}
