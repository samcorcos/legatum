// The phone-native shell: everything a phone draws over the full-bleed map. One bottom surface at a time, either the
// command cluster, a tray or a sheet (docs/design/phone-native/02-spec.md, law 2).
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from 'react';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { AircraftView, CityView, UnitView } from '../types';
import { MissionPicker } from '../missions/MissionPicker';
import { useMissionsUi } from '../missions/state';
import { AskBar, useActivePlayClock, useCelebration, useLoadFromFile, useStoryHolds, useStoryWaits } from './shared';
import { NamePlate } from './moments/NamePlate';
import { PayLayer } from './moments/PayPlate';
import { RivalNotice } from './moments/RivalNotice';
import { AccountPage } from './pages/AccountPage';
import { EarlierTurnPage } from './pages/EarlierTurnPage';
import { AlarmLayer } from './pages/race/AlarmPlate';
import { PeaceTalksLayer, RaceLayer, useRaceLayerOpen } from './pages/race/RaceLayer';
import { FreeTechLayer } from './pages/research/FreeTechPage';
import { EmpireListPage } from './pages/EmpireListPage';
import { ResearchPage } from './pages/research/ResearchPage';
import { SettingsPage } from './pages/SettingsPage';
import { UnitPage } from './pages/UnitPage';
import { MenuMedallion, MenuSheet } from './sheets/MenuSheet';
import type { MenuDialog } from './sheets/menuRows';
import { GoalPlate } from './sheets/GoalPlate';
import { AwayPlaque } from './sheets/TurnExtras';
import { ThisTurnSheet } from './sheets/ThisTurnSheet';
import { TurnFailurePlate } from './sheets/TurnFailurePlate';
import { CommandCluster } from './shell/CommandCluster';
import { PlaybackBar } from './shell/PlaybackBar';
import { Hud } from './shell/Hud';
import { LiveFeedbackChip } from './shell/LiveFeedbackChip';
import { MapTools } from './shell/MapTools';
import { Notices } from './shell/Notices';
import { RailReadouts } from './shell/Readouts';
import { useForecastAim, type ForecastAim } from '../map/forecastAim';
import { AirTray } from './trays/AirTray';
import { CitySurface } from './trays/CityTray';
import { CityLookTray } from './trays/CityLookTray';
import { ForecastStrip } from './trays/ForecastStrip';
import { PromotionTray, usePromotionOffer } from './trays/PromotionTray';
import { UnitTray } from './trays/UnitTray';
import { CampaignPlates } from './campaigns/Campaigns';
import './kit/mobile.css';
import './shell/shared.css';

/** Local sheet/card ownership inside MobileShell: mutually exclusive by construction. */
export type MobileSheet =
  | { kind: 'none' }
  | { kind: 'menu' }
  | { kind: 'turn'; focus: 'players' | null }
  | { kind: 'unit-card'; unitId: number };

/** The one bottom surface resolved for the current frame (02-spec.md, law 2). */
export type MobileBottomSurface =
  | { kind: 'race'; under?: 'Menu' | 'Cities' | 'Turn report' | 'This turn' }
  | { kind: 'menu' }
  | { kind: 'list' }
  | { kind: 'turn'; focus: 'players' | null }
  | { kind: 'card'; unit: UnitView }
  | { kind: 'promote'; unit: UnitView; air: false }
  | { kind: 'promote'; unit: AircraftView; air: true }
  | { kind: 'forecast'; aim: ForecastAim }
  | { kind: 'tray'; unit: UnitView }
  | { kind: 'air'; plane: AircraftView }
  | { kind: 'city'; city: CityView }
  | { kind: 'look'; city: CityView }
  | { kind: 'mission' }
  | { kind: 'command' };

export interface MobileSurfaceInput {
  sheet: MobileSheet;
  racing: boolean;
  listOpen: boolean;
  waiting: boolean;
  watching: boolean;
  aiming: boolean;
  /** Choosing a mission's city on the map (missions/MissionPicker.tsx). */
  picking?: boolean;
  unit?: UnitView;
  promotingUnit: boolean;
  aim: ForecastAim | null;
  plane?: AircraftView;
  promotingPlane: boolean;
  ownCity?: CityView;
  city?: CityView;
}

/** Pure bottom-surface arbitration: celebration/story holds yield Turn cleanly, and stale selections fall back to command. */
export function resolveMobileSurface(i: MobileSurfaceInput): MobileBottomSurface {
  const turnActive = i.sheet.kind === 'turn' && !i.waiting;
  if (i.racing) {
    const under = i.sheet.kind === 'menu' ? 'Menu'
      : i.listOpen ? 'Cities'
      : turnActive ? (i.watching ? 'Turn report' : 'This turn')
      : undefined;
    return { kind: 'race', under };
  }
  if (i.sheet.kind === 'menu') return { kind: 'menu' };
  if (i.listOpen) return { kind: 'list' };
  if (i.sheet.kind === 'turn' && !i.waiting) return { kind: 'turn', focus: i.sheet.focus };
  if (i.picking) return { kind: 'mission' };
  if (i.unit) {
    if (i.sheet.kind === 'unit-card' && i.sheet.unitId === i.unit.id && !i.aiming) return { kind: 'card', unit: i.unit };
    if (i.promotingUnit) return { kind: 'promote', unit: i.unit, air: false };
    if (i.aim) return { kind: 'forecast', aim: i.aim };
    return { kind: 'tray', unit: i.unit };
  }
  if (i.plane) {
    if (i.promotingPlane) return { kind: 'promote', unit: i.plane, air: true };
    return { kind: 'air', plane: i.plane };
  }
  if (i.ownCity) return { kind: 'city', city: i.ownCity };
  if (i.city) return { kind: 'look', city: i.city };
  return { kind: 'command' };
}

export default function MobileShell() {
  const view = useGame((s) => s.views?.[s.seat]);
  const selection = useGame((s) => s.selection);
  const [sheet, setSheet] = useState<MobileSheet>({ kind: 'none' });
  const loadFile = useLoadFromFile();
  const [menuDialog, setMenuDialog] = useState<MenuDialog | null>(null);
  const aiming = useGame((s) => s.mode !== 'normal');
  // The Victory race and an empire's page cover the map and own the bottom surface (pages/race/RaceLayer.tsx).
  const racing = useRaceLayerOpen();
  const picking = useMissionsUi((s) => !!s.picking) && !!view?.missions;
  useEffect(() => { if (picking) setSheet({ kind: 'none' }); }, [picking]);
  const research = useGame((s) => s.techOpen);
  const readOnly = useGame(isReadOnlyObserver);
  // Watching AI against AI: the playback bar takes the command cluster's place (shell/PlaybackBar.tsx).
  const watching = useGame((s) => s.observer.active);
  const godView = useGame(isGodView);
  // A page over the map (the race, Research) ends any aim, an aircraft's as a land unit's (the map drops that on the tap).
  useEffect(() => { if ((racing || research) && useGame.getState().air.what) useGame.getState().set({ air: { plane: null, what: null, hover: null } }); }, [racing, research]);
  useActivePlayClock();
  const { active, reduced } = useCelebration();
  // `players`: the away plaque opens This turn scrolled to the away seat's row.
  const openTurn = useCallback((focus: 'players' | null = null) => {
    useGame.getState().select(null); useGame.getState().set(focus ? { citiesOpen: false, reportOpen: false } : { citiesOpen: false });
    setSheet({ kind: 'turn', focus });
  }, []);
  // Someone watching AI empires gets the latest report, whichever turn they last stepped back to. Playback pauses, so it
  // holds still while they read (the sheet covers Pause).
  const openReport = useCallback(() => { useGame.getState().observerPause(); useGame.getState().set({ reportOpen: true, reportTurn: null, reportFocus: undefined }); openTurn(); }, [openTurn]);
  const openPlayers = useCallback(() => openTurn('players'), [openTurn]);
  // The menu takes the bottom surface: whatever was selected, This turn and the report are put away first.
  const openMenu = useCallback(() => {
    const s = useGame.getState();
    s.select(null);
    if (s.reportOpen) s.set({ reportOpen: false, reportArrow: null });
    if (s.citiesOpen) s.set({ citiesOpen: false });
    setSheet({ kind: 'menu' });
  }, []);
  const closeMenu = useCallback(() => setSheet((s) => (s.kind === 'menu' ? { kind: 'none' } : s)), []);
  const openMenuDialog = useCallback((which: MenuDialog) => { setSheet((s) => (s.kind === 'menu' ? { kind: 'none' } : s)); setMenuDialog(which); }, []);
  const closeTurn = useCallback(() => setSheet((s) => (s.kind === 'turn' ? { kind: 'none' } : s)), []);
  const closeUnitCard = useCallback(() => setSheet((s) => (s.kind === 'unit-card' ? { kind: 'none' } : s)), []);
  // The menu's Cities row opens the Cities and Army list (pages/EmpireListPage.tsx), never the desktop table.
  const listOpen = useGame((s) => s.citiesOpen);
  const closeList = useCallback(() => useGame.getState().set({ citiesOpen: false }), []);
  // The sheet waits behind the turn's story and any card that asks for a choice: it would cover their buttons.
  const waiting = useStoryHolds();
  // A celebration/story hold puts away an open This turn sheet so it is never left stuck when the hold ends.
  useEffect(() => { if (waiting && sheet.kind === 'turn') setSheet({ kind: 'none' }); }, [waiting, sheet.kind]);
  // Ready that asks first (pending decisions, or a player away: turnReady.ts::requestReady) opens This turn with its
  // end-turn button armed and the reason above it; no review dialog (sheets/ThisTurnSheet.tsx).
  const reviewing = useGame((s) => !!s.endTurnConfirmation);
  useEffect(() => { if (reviewing && !waiting) openTurn(); }, [reviewing, waiting, openTurn]);
  // Opening the turn report from anywhere (a notice's details, the advisor) opens This turn on its report. One that is
  // due waits until the turn's story ends, as in a short desktop window: the sheet would cover the place a strip shows (#2535).
  const reportShown = useGame((s) => s.reportOpen && !!s.report);
  const stripOn = !!active && active.tier !== 'minor';
  const storyOn = waiting || stripOn;
  useEffect(() => { if (reportShown && !storyOn) openTurn(); }, [reportShown, storyOn, openTurn]);
  // A control pressed while a strip plays ends the story; what it does wins over a due report, whose sheet would open
  // first and take the button away before the tap lands (#2535). The turn medallion opens that report.
  const pressed = (e: PointerEvent<HTMLElement>) => {
    const control = stripOn && reportShown && e.target instanceof Element ? e.target.closest('button, a, [role="button"]') : null;
    if (control && !control.closest('[data-moment-lane], .moment-lane, .m-turn')) useGame.getState().set({ reportOpen: false });
  };
  // While your fights play, a This turn that has to wait (an alarm or the story comes first) leaves the dock in place;
  // the medallion then skips to what it waits for (#2241).
  const fightsHoldTurn = useStoryWaits() && waiting;
  // Selecting anything puts away This turn, Menu, and a unit's full card: the selection owns the bottom surface.
  useEffect(() => {
    if (!selection) {
      setSheet((s) => (s.kind === 'unit-card' ? { kind: 'none' } : s));
      return;
    }
    setSheet({ kind: 'none' });
    if (useGame.getState().reportOpen) useGame.getState().set({ reportOpen: false, reportArrow: null });
  }, [selection?.kind, selection?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  // An order from the full card that waits for a tile (Move, Ranged attack) hands the foot back to the tray's one aiming line.
  useEffect(() => { if (aiming) setSheet((s) => (s.kind === 'unit-card' ? { kind: 'none' } : s)); }, [aiming]);
  // What floats just above the foot (the advisor's line, the map tools) needs the bottom surface's height, and what
  // makes room for the advisor's line (the map tools above it, a unit's tray around it) needs the line's height.
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const game = root.current?.closest<HTMLElement>('.game');
    if (!game) return;
    // When each notice (by its words) first showed, so the newest can be told from the DOM order (#2131).
    const seen = new WeakMap<Element, { text: string; at: number }>();
    let clock = 0;
    const publish = () => {
      const hint = game.querySelector<HTMLElement>('.advisor-card:not(.welcome, .in-dialog, .in-placement)')?.getBoundingClientRect().height ?? 0;
      game.style.setProperty('--m-hint', `${Math.ceil(hint)}px`);
      const tops = [...game.querySelectorAll<HTMLElement>('.m-tray, .m-next, .m-unit-page, .m-city-page, .m-vr-dock, .map-touch-card:not(.at-top)')]
        .map((el) => el.getBoundingClientRect()).filter((r) => r.height).map((r) => r.top);
      const foot = parseFloat(getComputedStyle(game).getPropertyValue('--m-foot-px')) || 10;
      const h = tops.length ? Math.max(0, window.innerHeight - Math.min(...tops) - foot) : 54;
      game.style.setProperty('--m-surface', `${Math.round(h)}px`);
      // A notice (shell/Notices.tsx) stands just above whatever is at the foot (a tray, a sheet, the world map, the open
      // Lens, the tile card, the advisor's line): never under a surface,
      // and never climbs over the top row or the city alarm under it: when a tall sheet leaves no room, it sits just
      // under them, over the sheet's top edge.
      const under = [...game.querySelectorAll<HTMLElement>('.m-tray, .m-next, .m-sheet, .m-city-page, .m-vr-dock, .m-plate-acts, .m-rp-dock, .map-touch-card:not(.at-top), .map-lenses[data-open="true"], .advisor-card:not(.welcome, .in-dialog, .in-placement)')]
        .map((el) => el.getBoundingClientRect()).filter((r) => r.height).map((r) => r.top);
      const roof = Math.max(52, ...[...game.querySelectorAll<HTMLElement>('.m-top, .m-alarm, .m-lf-chip')].map((el) => el.getBoundingClientRect()).filter((r) => r.height).map((r) => r.bottom));
      const surface = under.length ? Math.min(...under) : window.innerHeight - foot;
      // When the stack is taller than the room between the top row and the surface (two long notices over a tall Why
      // sheet at 320), only the newest notice shows (#2131); of two that came together, the refusal (role alert). The
      // attribute is outside the watched list, so setting it does not measure again.
      const notes = game.querySelector<HTMLElement>('.m-notes');
      notes?.removeAttribute('data-newest-only');
      const shown = notes ? [...notes.children].filter((el) => el.getBoundingClientRect().height) : [];
      clock++;
      for (const el of shown) {
        el.removeAttribute('data-newest');
        const text = el.textContent ?? '';
        if (seen.get(el)?.text !== text) seen.set(el, { text, at: clock });
      }
      if (notes && shown.length > 1 && notes.getBoundingClientRect().height > surface - 8 - (roof + 6)) {
        const rank = (el: Element) => seen.get(el)!.at * 2 + (el.getAttribute('role') === 'alert' ? 1 : 0);
        shown.reduce((a, b) => (rank(b) >= rank(a) ? b : a)).setAttribute('data-newest', '');
        notes.setAttribute('data-newest-only', '');
      }
      const ceiling = roof + 6 + (notes?.getBoundingClientRect().height ?? 0);
      const note = Math.min(window.innerHeight - surface + 8, window.innerHeight - ceiling);
      game.style.setProperty('--m-note-bottom', `${Math.round(Math.max(foot, note))}px`);
    };
    publish();
    const watch = new MutationObserver(publish);
    watch.observe(game, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['class', 'data-bottom', 'data-tall', 'data-peek', 'data-open'] });
    window.addEventListener('resize', publish);
    // A sheet or tray slides in by transform, which no mutation reports: measure again where it comes to rest.
    game.addEventListener('transitionend', publish);
    game.addEventListener('animationend', publish);
    return () => { watch.disconnect(); window.removeEventListener('resize', publish); game.removeEventListener('transitionend', publish); game.removeEventListener('animationend', publish); game.style.removeProperty('--m-surface'); game.style.removeProperty('--m-hint'); game.style.removeProperty('--m-note-bottom'); };
  }, []);
  const unit = view && selection?.kind === 'unit' ? view.units.find((u) => u.id === selection.id) : undefined;
  // A selected unit with a perk to choose shows the choice on its tray (trays/PromotionTray.tsx), never a dialog.
  const promoting = usePromotionOffer(unit, view);
  // An attack aimed by a tap on a tagged target shows its forecast strip in the tray's place (trays/ForecastStrip.tsx).
  const aimed = useForecastAim((s) => s.aim);
  const aim = unit && aimed?.unit.id === unit.id ? aimed : null;
  // A selected aircraft has the air tray (trays/AirTray.tsx), and its promotion the same tray as a land unit's.
  const plane = view && selection?.kind === 'air' ? view.aircraft?.find((a) => a.id === selection.id) : undefined;
  const promotingPlane = usePromotionOffer(plane, view);
  // Your own city has its tray (trays/CityTray.tsx); any other city, a short tray of its own (trays/CityLookTray.tsx).
  const city = view && selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : undefined;
  const ownCity = city && city.owner === view?.me && city.detail && !readOnly ? city : undefined;
  if (!view) return null;
  const surface = resolveMobileSurface({
    sheet,
    racing,
    listOpen,
    waiting,
    watching,
    aiming,
    picking,
    unit,
    promotingUnit: promoting,
    aim,
    plane,
    promotingPlane,
    ownCity,
    city,
  });
  const bottom = surface.kind;
  const menuOpen = sheet.kind === 'menu';
  return (
    <div ref={root} className="m-shell" data-bottom={bottom} onPointerDownCapture={pressed}>
      <Hud menu={<MenuMedallion open={menuOpen} onOpen={menuOpen ? closeMenu : openMenu} />} extras={<>{!godView && <RailReadouts view={view} />}<AwayPlaque onOpen={openPlayers} /></>} />
      {surface.kind === 'command' && (watching ? <PlaybackBar onOpenTurn={openReport} /> : <CommandCluster onOpenTurn={() => {
        if (fightsHoldTurn) { useGame.getState().skipFights(); return; }
        openTurn();
      }} />)}
      {surface.kind === 'tray' && <UnitTray key={surface.unit.id} unit={surface.unit} view={view} onMore={() => setSheet({ kind: 'unit-card', unitId: surface.unit.id })} />}
      {surface.kind === 'promote' && !surface.air && <PromotionTray key={surface.unit.id} unit={surface.unit} view={view} />}
      {surface.kind === 'promote' && surface.air && <PromotionTray key={surface.unit.id} unit={surface.unit} view={view} air />}
      {surface.kind === 'forecast' && <ForecastStrip key={`${surface.aim.target.q},${surface.aim.target.r}`} aim={surface.aim} view={view} />}
      {surface.kind === 'air' && <AirTray key={surface.plane.id} plane={surface.plane} view={view} />}
      {surface.kind === 'card' && <UnitPage key={surface.unit.id} unit={surface.unit} view={view} onClose={closeUnitCard} />}
      {surface.kind === 'city' && <CitySurface key={surface.city.id} city={surface.city} view={view} />}
      {surface.kind === 'look' && <CityLookTray key={surface.city.id} city={surface.city} view={view} />}
      {surface.kind === 'turn' && <ThisTurnSheet onClose={closeTurn} focus={surface.focus} />}
      {surface.kind === 'mission' && <MissionPicker view={view} phone />}
      {surface.kind === 'race' && <RaceLayer view={view} under={surface.under} />}
      {surface.kind === 'menu' && <MenuSheet onClose={closeMenu} onDialog={openMenuDialog} onLoadFile={loadFile.pick} />}
      {surface.kind === 'list' && <EmpireListPage view={view} onClose={closeList} />}
      {/* Research is a page over everything (pages/research/ResearchPage.tsx); the desktop research screen is not mounted. */}
      {research && <ResearchPage />}
      {/* Free technologies to choose, in the Research page's language (pages/research/FreeTechPage.tsx). */}
      <FreeTechLayer view={view} />
      {/* Paying an Age card, from the New Age plate, the Race page or the ledger (moments/PayPlate.tsx). */}
      <PayLayer view={view} reduced={reduced} />
      {loadFile.question}
      {!readOnly && <AskBar />}
      {menuDialog === 'settings' && <SettingsPage onClose={() => setMenuDialog(null)} onAccount={() => setMenuDialog('account')} />}
      {menuDialog === 'account' && <AccountPage onClose={() => setMenuDialog(null)} />}
      {menuDialog === 'earlier' && <EarlierTurnPage current={view.turn} onClose={() => setMenuDialog(null)} />}
      {/* The faction goal's confirm and a turn that will not finish are plates, never the desktop dialogs. */}
      {!readOnly && <GoalPlate />}
      <TurnFailurePlate />
      <PeaceTalksLayer view={view} storyHolds={waiting} />
      {/* The turn's alarms before its story (pages/race/AlarmPlate.tsx); a new game's name. A rival's point or era is a
          line in the notices column (Notices' children). */}
      <AlarmLayer />
      <NamePlate view={view} />
      {/* A campaign offer or dispatch, over the map only (never over a page, a sheet or the turn's story). */}
      {!readOnly && !waiting && !research && !menuDialog && (bottom === 'command' || bottom === 'tray' || bottom === 'air' || bottom === 'city') && <CampaignPlates view={view} />}
      {!watching && !readOnly && <LiveFeedbackChip />}
      <MapTools view={view} />
      <Notices><RivalNotice view={view} /></Notices>
    </div>
  );
}
