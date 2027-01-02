import { baselineUnitIntros, onlineUnitIntros, unitIntroMoments } from './celebrate/unitIntroModel';
import { playTurnSounds } from './celebrate/feedback';
import { namingMoments } from './celebrate/naming';
import { DAMAGED_SAVE_MESSAGE, loadErrorMessage, olderRulesMessage, saveHasCurrentRules, saveRulesVersion } from './saveErrors';
import { BUILD_ID, buildForSave, buildUrl, fetchVersions, handOffSave, navigate, pageLaunch } from './platform/versions';
import { RULES, showPeoplesRules } from './data';
import { buildLabel } from './buildLabel';
import { momentsForTurn, type Moment } from './celebrate/moments';
import { alarmsForTurn, type Alarm } from './celebrate/alarms';
import { hitsForTurn, type CityHit } from './siege';
import { hostAnswered, hostChecked, hostChecking } from './cancelWar';
import { onlineImposable } from './imposeMemory';
import { lastCitiesOccupied, newlyImposable } from './limitedWars';
// UI state: which seat is commanding, each seat's pending orders and Ready flag, selection,
// the last turn report and the unit-slide animation. The game itself lives in the GameClient.
import { create } from 'zustand';
import type { EndTurnAsyncOptions, GameClient, ClientKind } from './client';
import { createClient } from './client';
import { isWorkerCancelledError } from './wasmWorkerBridge';
import type {
  AirPick,
  BuildingKind,
  Event,
  Faction,
  GameSetup,
  Hex,
  Order,
  OrderError,
  PlayerView,
  TeamId,
  TechId,
  TurnResult,
} from './types';
import { addAutomatedOrders, automatedUnits } from './automation';
import { acceptedOrders, airOrderPlane, extendsQueue, markRefusedMissions, nextUnitNeedingOrders, pendingAirOrder } from './orders';
import { peacefulRangedAt } from './diplomacy';
import type { AskedForges } from './governorAsk';
import { openMissions, resetMissions } from './missions/state';
import { missionDecision, topDecision, needsCloseMap, nextDecision, pendingDecisions, type PendingDecision } from './turnFlow';
import { aircraftNeedingOrders, effectiveRange, holdAfterEdit, isFighter, restedWithout, settleHealing, withAirHealing, spotsIn, type Hold } from './airWing';
import { releasedGarrison, type ReleasedUnit } from './releasedGarrison';
import { movementPaths, turnLines, type HoldCard, type ReportLine, type EventCategory } from './format';
import { crossingsOf, edgeWalks, type EdgeTimes } from './map/edgeOfSight';
import { buildCombatPlan, captureTime, FLAT_PACE, plainMoves, replayPlan, skipQueue, SOLID_PACE, type CombatPlan, type FxBeat } from './map/combatFx';
import { fightLabel } from './celebrate/losses';
import { useMapDisplay } from './platform/mapDisplay';
import { warmAirArt } from './unitArt';
import { buildMomentPlan, movesEnd, type MomentPlan } from './map/momentFx';
import { playedBoard, type PlayedBoard } from './map/playedBoard';
import { occupationSelectionNotice } from './ui/forecastWarnings';
import { buildTracks } from './vp';
import {
  RemoteClient,
  fetchStatus,
  serverBase,
  setServerBase,
  setJoinCode,
  hostGame,
  hostingHere,
  rememberSeat,
  rememberedSeatFor,
  rememberRoom,
  rememberedRoom,
  type ConnState,
  type SeatStatus,
  type ServerStatus,
} from './remote';
import { StagingClient, canTakeSeat, type StagingState } from './staging';
import { rememberPlayerName, savedPlayerName, online, type OnlineInfo } from './platform/online';
import { clearHostedFeedbackConsent, hostedFeedback, hostedGameSave, hostingRecord, keepHostedFeedback, startHosting, stopHosting } from './net/hosting';
import { RelayRefusal } from './net/browserHost';
import { HOST_AWAY, HOST_OFFLINE, connectionFirst, roomBase } from './platform/relayLobby';
import { checkSaveText } from './platform/saveLimits';
import { listAutosaves, newCampaignId, readPendingOrders, writeAutosave as keepAutosave, writePendingOrders, type AutosaveRecord, type KeptOrders } from './platform/autosaveStore';
import { keepOnlineStops, liveStops, onlineStops, readStops, type MissionStop } from './missions/stops';
import { adoptCloudRevision, claimNewCampaignIfSignedIn, getAccountSession, getCampaignOwner, subscribeAccount, getTabLoadedRevision, restoreTabRevisionForRecord, unsentTurn, uploadCloudSave } from './platform/accounts';
import { abandonGameHistory, recordGameHistory } from './platform/archive';
import { ASTRA_PLAYTEST, historyToRecord, isAstraPlaytestPage, isHistoryCheckpoint } from './platform/gameUpload';
import { currentActivePlaySeconds, currentOnlineTurnSeconds, currentPlaySessionId, resetActivePlayTurn, takeOnlineTurnSeconds } from './activePlayTime';
import { continueWorkload, workloadFor } from './turnWorkload';
import { takeTurnFrameTime } from './frameTelemetry';
import { addTurnIoMs, getPerfSummary, markGameReplaced, markGameStart, markGameStartEnded, perfNow, recordEndTurn, recordNewGameMs, recordStartToTurn1Ms, resetGamePerf } from './perfTelemetry';
import { campHex, hireSiteAt } from './hire';
import { mapViewport } from './map/camera';
import { useEmpire } from './map/empire';
import { panelOpened } from './map/empirePanelShown';
import { cancelTurnFeedback, feel } from './feel';
import { MAX_LIVE_FEEDBACK, sanitizeLiveFeedback, liveFeedbackAccess, type LiveFeedbackEntry } from './liveFeedback';
import { TrainingDriver, reportLine as trainingReportLine, trainingCapMs, writeTrainingLog, type TrainingEngine, type TrainingProgress, type TrainingUi } from './training';
import { declaredWarTeams, unmetSeats } from './empires';
import { colorsOf, setSeatFactions } from './theme';
import { prepareTurnView } from './turnPrep';
import { PING_MIN_GAP_MS, pingAvailable, withPing, type TeamPing } from './teamPing';
import {
  createObserverState,
  INACTIVE_OBSERVER,
  isMapMotionDisabled,
  isTimelapseSpeed,
  observerAnimElapsedMs,
  observerAnimRate,
  observerEventsFor,
  observerStepDelayMs,
  readObserverView,
  type ObserverPerspective,
  type ObserverSnapshot,
  type ObserverSpeed,
  type ObserverState,
} from './observer';

function isMissingWasmError(message: string): boolean {
  return message.startsWith('The game engine (WASM) is missing from this build.');
}

type OrderFeedback = 'commit' | 'commitAttack' | 'queue' | 'purchase';

/** Index into this browser's human views (`humans`); not a player id. */
export type Seat = number;
type Selection = { kind: 'unit' | 'air'; id: number } | { kind: 'city'; id: number } | { kind: 'camp'; id: number } | null;
type Screen = 'title' | 'setup' | 'join' | 'staging' | 'game' | 'online';
/** What the setup screen is for: a solo game or hosting an online game. */
type SetupMode = 'solo' | 'host';

/** Online play state, hosting or joined. Null in a solo game. */
export interface NetState {
  status: ServerStatus;
  /** Set once this browser has joined a seat. */
  mySeat: Seat | null;
  seats: SeatStatus[];
  turnSecondsLeft?: number | null;
  /** The name of the player who paused the game, while it is paused (pause.ts). */
  pausedBy?: string | null;
  conn: ConnState;
  /** Why a running game's connection is over (`conn` closed): the banner's reason, apart from any later notice. */
  closedReason?: string | null;
  /** The last join was refused; only an explicit loopback action may replace its token. */
  credentialRejected?: boolean;
  /** A guest: the host wants a join code for a seat (the lobby row said Locked, or the host refused a claim). */
  locked?: boolean;
}

export interface TurnReport {
  moments?: Moment[][];
  /** Per seat: big moments (a war declared on you, ...) shown full screen before the report. */
  alarms?: Alarm[][];
  turn: number;
  /** Lines per seat (each seat sees its own "Your ..." wording). */
  lines: ReportLine[][];
  /** Visible events per local seat; never the complete engine log. */
  events: Event[][];
  /** Per seat: the team's cities hit this turn, with HP before and after (`siege.ts`). */
  hits?: CityHit[][];
  /** Per seat: that seat's units the occupation lock released this turn; each asks for orders once. */
  released?: ReleasedUnit[][];
  hash: string;
}

interface MoveAnim {
  start: number;
  duration: number;
  /** Each unit's own time a hex (`plainMoves`); without it all take the whole duration. */
  stepMs?: number;
  /** Accumulated animation ms before `start` (preserved when playback speed changes mid-animation). */
  offset?: number;
  /** Playback speed multiplier (1 in normal play; scaled in AI-vs-AI observer mode). */
  rate?: number;
  paths: Map<number, Hex[]>;
  /** Without a fight: the units at the edge of sight, and how long the `paths` take where the whole lasts longer for them. */
  edge?: EdgeTimes;
  pathsMs?: number;
  /** The turn's fighting, played back on the map when combat animations are on (`map/combatFx.ts`). */
  plan?: CombatPlan | null;
  /** The turn's payoff moments (founding, building, borders, captures), after the moves and fights (`map/momentFx.ts`). */
  moments?: MomentPlan | null;
  /** The map's board as far as the turn has played (`map/playedBoard.ts`). */
  board?: PlayedBoard | null;
  /** The seat's view before the turn: a unit's panel shows its health from then until its fights are over (`ui/beforeFight.ts`). */
  before?: PlayerView | null;
}

export const AUTOSAVE_KEY = 'legatum.autosave.v1';

/** The map counts as at rest when it shows the same place this long. */
const MAP_AT_REST_MS = 300;

// The opt-in app perf run attributes synchronous turn work without changing normal play.
/** Deciding AI empires ahead of End Turn: the Web Worker starts immediately after yielding for the turn transition, while the synchronous main-thread fallback waits for turn playback to settle before taking idle slices. */
const PLAN_AHEAD_START_MS = 1200;
const PLAN_AHEAD_WORKER_START_MS = 0;
const PLAN_AHEAD_WORKER_GAP_MS = 0;
const PLAN_AHEAD_GAP_MS = 60;
const PLAN_AHEAD_RETRY_MS = 500;
const PLAN_AHEAD_IDLE_TIMEOUT_MS = 1500;

const measureTurn = <T>(name: string, run: () => T): T => {
  if (typeof window === 'undefined' || new URLSearchParams(window.location.search).get('perf') !== '1') return run();
  const start = performance.now();
  try { return run(); }
  finally { performance.measure(`legatum:${name}`, { start, end: performance.now() }); }
};

export interface SaveFile {
  /** Local agent playtests never upload, including when the save is opened on another page. */
  archivePlaytest?: typeof ASTRA_PLAYTEST;
  /** First-unit cards already announced; UI history only, portable across local save imports. */
  unitIntros?: string[];
  format: 'legatum-save';
  version: 1;
  client: ClientKind;
  savedAt: string;
  turn: number;
  names: string[];
  game: string;
  rulesVersion?: number;
  playtest?: string;
  /** The website build that wrote it (platform/versions.ts): an older save opens there. Absent in older saves. */
  build?: string;
  /** Written by an online host's "Save to file": the game has human seats, and can be hosted again. */
  online?: true;
  /** Opt-in live game feedback notes recorded during this game (app-side; never part of engine state). */
  liveFeedback?: LiveFeedbackEntry[];
  /** Whether opt-in live game feedback was enabled for this game. */
  liveFeedbackEnabled?: boolean;
  /** Only the owner can leave consent for a later turn. Older saves require a fresh click. */
  liveFeedbackConsented?: boolean;
  /** Every time the player went back to an earlier turn ("Load an earlier turn"), oldest first. Absent when never. */
  rewinds?: Rewind[];
  /** Orders entered during this turn when saved to file, validated on load. Absent in older saves or when empty. */
  pendingOrders?: Order[][];
  /** Per seat: `State.imposable` on this turn. The engine can't say when a city fell. Absent in older saves or when empty. */
  imposable?: TeamId[][];
  /** What undoes the stopped missions among them (`missions/stops.ts`), by seat. */
  missionStops?: MissionStop[][];
}

/** Old local saves with several human empires must be resumed through an online room. */
export function needsOnlineHost(save: Pick<SaveFile, 'game'>): boolean {
  return (humanPlayers(save) ?? 0) > 1;
}

/**
 * A file of a watched AI vs AI game that opens here. Watched games are not autosaved, so opening one replaces no saved
 * game and asks nothing. One from older rules may open in the build that made it, and that build may still save watched
 * games: that one asks.
 */
export function opensWatched(save: Pick<SaveFile, 'game'>): boolean {
  return humanPlayers(save) === 0 && saveHasCurrentRules(save.game);
}

function humanPlayers(save: Pick<SaveFile, 'game'>): number | null {
  try {
    const game = JSON.parse(save.game) as { players?: { is_human?: boolean }[] };
    return game.players?.length ? game.players.filter((player) => player.is_human).length : null;
  } catch { return null; } // The normal save parser reports malformed files.
}

/**
 * One "Load an earlier turn": the player left turn `from_turn` and played on from the start of `to_turn`. The uploaded
 * record carries the list as the top-level `rewinds` key (gameUpload.ts), so analysis knows the turns in between
 * were played and discarded; the tape itself holds only the line the player kept.
 */
export interface Rewind { at: string; from_turn: number; to_turn: number }
/** The most rewinds a game keeps (and the game server accepts): the oldest go first. */
export const MAX_REWINDS = 1000;

/** The rewinds a save carries, if they read as rewinds. */
export function saveRewinds(save: Pick<SaveFile, 'rewinds'>): Rewind[] {
  const list = Array.isArray(save.rewinds) ? save.rewinds : [];
  return list.filter((r) => !!r && typeof r.at === 'string' && Number.isInteger(r.from_turn) && Number.isInteger(r.to_turn)).slice(-MAX_REWINDS);
}

export interface State {
  screen: Screen;
  setupMode: SetupMode;
  /** The title opens on its Multiplayer menu the next time it shows; `host`: with Host Game as the main button. */
  titleMenu: 'multi' | 'host' | null;
  client: GameClient | null;
  /** Grows each time a game starts or loads, or an online game is left, so a store of its own (`missions/state.ts`) clears with it. */
  sessionResets: number;
  /** Player ids known to the engine. This browser controls one seat. */
  humans: number[];
  /** Per seat (index into `humans`). */
  views: PlayerView[] | null;
  seat: Seat;
  orders: Order[][];
  /** Per seat: what “Keep going” undoes for each mission stopped this turn. Beside the orders, never in them. */
  missionStops: MissionStop[][];
  errors: OrderError[][];
  ready: boolean[];
  endTurnConfirmation: { seat: Seat; view: PlayerView; orders: Order[] } | null;
  /** The turn failed to resolve twice in a row from the same state: the recovery dialog. `cleared` is true once the try without the player's orders failed too. */
  turnFailure: { cleared: boolean } | null;
  /**
   * Open "Declare War?" dialog: a military unit was ordered to attack (by moving, or `ranged`) a unit
   * or city of a team at Peace, or (`unit` null) War was chosen from a foreign city's card.
   */
  /** `allies`: Alliance offers queued with the declaration (joining the coalition against a race leader). */
  warPrompt: { seat: Seat; view: PlayerView; unit: number | null; target: Hex | null; team: number; ranged?: boolean; air?: boolean; allies?: number[] } | null;
  /** `offer`: an offer or a call to arms (they share ids) opened to answer. */
  diplomacyTakeover: { mode: 'offer'; id: number } | { mode: 'deal'; team: number; /** Limited wars: the peace table about cities, though no city is occupied. */ cities?: boolean; /** The one already asked for. */ ask?: number; kind?: import('./types').TreatyKind | null; gold?: number; gpt?: number; food?: number; resources?: import('./types').ResourceTerm[] } | { mode: 'war'; team: number } | null;
  /** The own military unit selected just before a foreign city: its card offers "Attack with" it. */
  attacker: number | null;
  /**
   * G17: the confirmation shown over the map after a decision ("Alliance from Switzerland declined ·
   * Undo"). Undo restores `before` while the seat's orders are still exactly `after`; any other
   * order edit, a seat change or a new turn clears it.
   */
  /** `tone: 'bad'` draws it as a warning. */
  notice: { id: number; text: string; tone?: 'bad'; seat: Seat; before: Order[]; stops: MissionStop[]; after: Order[]; reopenOffer?: number; declaredWarTeam?: TeamId;
    /** The mission it is about: refused at once or later, the notice says that instead (`missions/model.ts::refusedNotice`). */
    mission?: { chapter: number; route: number } } | null;
  selection: Selection;
  mode: 'normal' | 'ranged' | 'move';
  /** A finished technology whose unlock card was reopened from its turn-report line (null: none). */
  unlockReopen: TechId | null;
  /** Per seat: the enemies whose last free city fell this turn, so Peace can now be imposed on them (`limitedWars.ts`). */
  imposable: TeamId[][];
  /** Online: the last list the host judged, and the orders in it that it took (`cancelWar.ts`). */
  hostVerdict: { turn: number; orders: Order[]; taken: Order[] } | null;
  /** Online: the turn a War was cancelled in, until the host has judged the orders without it. Ready waits for that. */
  warCancelled: number | null;
  /** Counts reopen requests, so asking for the same card twice shows it twice. */
  unlockReopenSeq: number;
  /** Your own era-up whose takeover was reopened from its turn-report line (null: none). Shares `unlockReopenSeq`. */
  eraReopen: { era: number; first: boolean } | null;
  /** The latest turn's report (map cues, celebrations and sounds read this one). */
  report: TurnReport | null;
  /** The last `REPORT_HISTORY` reports, oldest first, for this session; the latest is `report`. */
  reportHistory: TurnReport[];
  /** The turn the report view shows; null follows the latest. */
  reportTurn: number | null;
  /** A clicked combat line: the map draws an arrow from the attacker (when seen) to the target. */
  reportArrow: { from: Hex | null; to: Hex; seq: number } | null;
  /** Team map pings (teamPing.ts): this turn's, from the viewer's team and teammates. Never in the game state. */
  pings: TeamPing[];
  /** The next map click pings that tile (the Ping control, or P). */
  pingMode: boolean;
  /** Map clicks pin tiles for future cities, over the Settle shading (mapPins.ts; the Pins button, or N). */
  pinMode: boolean;
  reportOpen: boolean;
  /** A player asked for this report while a story card or fight was holding it back. */
  heldReportRequest?: { report: TurnReport; seat: Seat };
  /** What the report opens at: a category, or one line of the latest report. */
  reportFocus?: EventCategory | { line: ReportLine };
  /** Seats that have dismissed the latest report's alarm screen (each local seat sees its own). */
  alarmSeen: Seat[];
  /** Number of this turn's priority-ordered interstitials already dismissed by each local seat. */
  alarmStep: Record<number, number>;
  /** Per player: the cities under attack the player has opened this turn. An opened alert stays in This Turn but stops being a pending decision. */
  siegeSeen: Record<number, { turn: number; cities: number[] }>;
  /** Per player: the cities whose question about a Forge the player has been shown (`governorAsk.ts`). */
  forgeAsked: AskedForges;
  /** A victory-hold card reopened from its turn-report line (shown over the game until closed). */
  holdReopen: HoldCard | null;
  techOpen: boolean;
  /** A technology for Research to show as it opens; a new object each time, so the same one can be asked for again. */
  techFocus: { tech: TechId } | null;
  /** The material, or Food, whose page is open in the Trade section, and what its form opens on. Null for the list. */
  marketDraft: { kind: import('./types').SupplyKind | 'Food'; side?: 'buy' | 'sell'; amount?: number } | null;
  /**
   * The city territory summary and the tile highlighted when the growth bar is hovered.
   */
  territory: { open: boolean; claimHover: boolean };
  /**
   * Tile improvements on the map: the selected city's eligible tiles are marked while its panel is
   * open; `hover` is the tile whose picker row is hovered or focused, `pick` the one a map click chose.
   */
  improve: { hover: Hex | null; pick: Hex | null; fertilizer?: boolean };
  /**
   * Placing a tile-chosen build (the Yam Relay Station, a Great Work), as Civ places a district: the
   * city panel's Build, Queue or Buy opens it, the map lights every eligible tile, and a click on one
   * sets `pick`, which the panel turns into that order. Escape or a click elsewhere cancels. Buying a tile uses the same
   * mode (`intent: 'tile'`, no building): the map prices every tile the city can buy and a click on an affordable one queues it.
   */
  place: { city: number; building: BuildingKind | null; intent: 'build' | 'queue' | 'buy' | 'tile'; pick: Hex | null; } | null;
  /**
   * The city panel's Air wing on the map: which aircraft has its strike or rebase picker open (its
   * candidates are ringed and a click on one picks it) and the candidate a row or the pointer is on.
   */
  air: { plane: number | null; what: AirPick | null; hover: Hex | null };
  /** Per player: the aircraft kept as they are this turn (a Fighter stays on guard, a Bomber holds), so they stop asking in the Return queue. */
  airHeld: Record<number, Hold>;
  diplomacyTeam: number | null;
  /** Outcome dismissal belongs to the installed save/session, not the mounted game screen. */
  outcomeDismissed: boolean;
  /** The local seats still owed the people's introduction (celebrate/PeopleIntro.tsx): every human seat of a game that has just begun; a loaded game has none. */
  introSeats: Seat[];
  unitIntros: string[];
  /** While a first-contact plate is up (celebrate/MeetingTakeover.tsx), the people whose music plays: theirs, as in Civ's first meeting. */
  meetingPeople: Faction | null;
  /** Which part of the end of a finished game is showing: the staged reveal, then the post-game report. */
  outcomeStage: 'reveal' | 'report';
  /** Player ids whose elimination dialog has been dismissed in this session. */
  defeatDismissed: number[];
  /** Known elimination turns in this session; loaded saves may have no elimination history. */
  eliminationTurns: Record<number, number>;
  /** Recorded standing at the elimination transition; omitted when no transition was observed (loaded saves, delayed joins). */
  eliminationRanks: Record<number, { rank: number; tied: boolean }>;
  /** Eliminated-team spectator role and perspective (distinct from local AI-vs-AI `observer`). */
  spectator: SpectatorState;
  /** Dismiss Defeat and enter Watch mode (unlocks full-map view in SP once the team is eliminated). */
  watchAsSpectator(): void;
  /** Switch perspective for an eliminated-team spectator (`'god'` = full map, `number` = empire fog view). */
  setSpectatorPerspective(perspective: ObserverPerspective): void;
  resolvingToEnd: boolean;
  vpExpanded: boolean;
  /** The goal action being confirmed (the Great Migration or the broadcast): the dialog, and the map's preview of what it does. */
  goalDialog: 'Broadcast' | 'CallTheWild' | 'RetireVeteran' | 'Tomb' | 'TombPause' | null;
  /** The veteran whose retirement the confirm weighs (`goalDialog === 'RetireVeteran'`). */
  goalDialogUnit: number | null;
  /** Per player, the first ready faction-goal decision was opened or deferred. */
  /** Per seat, the VP on offer (`pointsKey`) the end-turn check last flagged: a new chance to score asks once. */
  /** The free-technology picker is open. */
  freeTechsOpen: boolean;
  /** The turn the free-technology prompt last opened for each seat's player: it reopens every turn until the choice is made. */
  freeTechsPrompted: Record<number, number>;
  /** Whether the veteran promotion modal was explicitly reopened this turn after being dismissed. */
  promotionModalOpen: boolean;
  /** The turn the veteran promotion modal was dismissed with Esc for each seat's player. */
  promotionModalDismissed: Record<number, number>;
  anim: MoveAnim | null;
  /** The last turn's engagements of your team (`combatFx.ts` queue), for a replay from the Losses card or the report. */
  fights: { turn: number; beats: FxBeat[] } | null;
  /** Ends the engagement queue now (Esc, a map click or drag, the strip's Skip): what is left plays at once. */
  skipFights(): void;
  /** Replays the last turn's engagement at `at` on its own; false when there is none to replay (or animations are off). */
  replayFight(at: Hex): boolean;
  /** Camera jump requests (the map watches this). `clear` also moves the tile out from under the panels (the report); `shimmer` picks out the city there once (map/cityShimmer.ts). */
  focus: { hex: Hex; seq: number; clear?: boolean; shimmer?: boolean } | null;
  busy: string | null;
  /** Training mode: this turn's battle search, while it runs (`training.ts`). */
  training: TrainingUi | null;
  /** Opt-in live game feedback (#1888): whether continuous voice narration is enabled for this game. */
  liveFeedbackEnabled: boolean;
  /** Whether the player has acknowledged the voice-to-text privacy disclosure for this game. */
  liveFeedbackConsented: boolean;
  /** Finalized spoken feedback entries captured during this game (app-side; uploaded with the archive). */
  liveFeedback: LiveFeedbackEntry[];
  setLiveFeedbackEnabled(enabled: boolean): void;
  setLiveFeedbackConsented(consented: boolean): void;
  addLiveFeedback(entry: LiveFeedbackEntry): void;
  deleteLastLiveFeedback(): void;
  error: string | null;
  lastHash: string | null;
  /** The online game this tab hosts or has joined. */
  net: NetState | null;
  /** A build with online play: the relay and version to match; null otherwise. */
  online: OnlineInfo | null;
  /** Why the game server last refused to list this tab's game (null when it did not); the title menu branches its Host Game button on it. */
  hostRefusal: RelayRefusal | null;
  /** The online staging room: the room as last broadcast, and this browser's seat in it. */
  staging: StagingState | null;
  stagingSeat: number | null;
  /** Room ID confirmed by a server `staging_taken` acknowledgment on the current connection. */
  stagingRoomId: string | null;
  stagingConnected: boolean;
  stagingClaiming: boolean;
  stagingLeaving: boolean;
  booted: boolean;
  /** Bumped when an async forecast arrives so the map re-asks. */
  forecastTick: number;
  /** The browser would not keep the latest autosave: the notice offering Save to file shows (once per game). */
  autosaveNotice: boolean;
  /** This game's rewinds ("Load an earlier turn"), saved with it and sent with its uploaded record. */
  rewinds: Rewind[];

  goto(screen: Screen): void;
  openSetup(mode: SetupMode): void;
  /** Goes to the title's Multiplayer menu. */
  openMultiplayer(menu: 'multi' | 'host'): void;
  boot(): Promise<void>;
  refreshStatus(): Promise<ServerStatus | null>;
  /** Hosting: create the game directly (humans first; the host takes seat 0). */
  hostNewGame(setup: GameSetup): Promise<void>;
  /** The join code a guest has typed for a locked game (kept in memory only). */
  joinCodeText: string;
  /** The join code the host last refused, so the code box can say it is wrong until the player changes it. */
  joinCodeRejected: string | null;
  /** The host's message after too many wrong codes, shown in the code box until the player changes the code. */
  joinCodeLockout: string | null;
  setJoinCodeText(text: string): void;
  /** Open an online game in this tab and go to its game room. `code` (4 to 12 letters or digits) locks the game. Resolves to an error message, or null. */
  hostOnline(name: string, code?: string): Promise<string | null>;
  /** Host a game from a save file in this tab: guests join from the list and take their seats again. Resolves to an error message, or null. */
  hostOnlineFromSave(name: string, save: SaveFile, code?: string): Promise<string | null>;
  joinSeat(seat: Seat, name: string): void;
  /** Online play: join a hosted game from the lobby list as a guest. Resolves to an error message, or null. */
  joinOnline(relay: string, room: string, locked?: boolean): Promise<string | null>;
  releaseOnlineSeat(seat: Seat): void;
  /** Host only: take a remote player out of a seat in the running game; the seat stays closed. */
  removeOnlinePlayer(seat: Seat): void;
  /** Take the seat back after another window took it over. */
  rejoinOnline(): void;
  reclaimOnlineSeat(): void;
  leaveOnline(): void;
  /** Back to the main menu; leaving an online game disconnects from it. */
  exitToTitle(): void;
  /** Reopen a finished game's report after it was closed to look at the map. */
  openGameReport(): void;
  /** Resume a won game after victory ("One more turn"): a local single-human game, or the online host for everyone. */
  continueAfterVictory(): void;
  /** End the game now ("End game") and show its report: a local game, or the online host's for everyone. */
  endGame(): void;
  /** Watch the staging room (host lobby and join screen). */
  enterStaging(host?: boolean): void;
  exitStaging(leaveSeat?: boolean): void;
  takeStagingSeat(seat: number, name: string): boolean;
  releaseStagingSeat(seat: number): void;
  /** Host only: take a remote player out of a room seat; the seat stays closed. */
  removeStagingPlayer(seat: number): void;
  updateStagingSeat(p: { name?: string; faction?: Faction | 'Random' }): void;
  setStagingReady(ready: boolean): void;
  leaveStagingSeat(): void;
  startGame(setup: GameSetup, options?: { liveFeedback?: boolean }): Promise<void>;
  loadSave(save: SaveFile, forkHistory?: boolean): Promise<void>;
  /** Continue from a stored autosave: the same game keeps its slots, and this turn's unsent orders come back. */
  continueAutosave(record: AutosaveRecord, save: SaveFile, baseRevision?: number): Promise<void>;
  /**
   * "Load an earlier turn": open an earlier autosave of a local game, recorded as a rewind. Its later turns are
   * dropped once the earlier turn is saved again.
   */
  rewindTo(campaign: string, save: SaveFile): Promise<void>;
  /** Whether pings can go to a teammate in this game: a human teammate, and (online) a host that relays them. */
  canPing(): boolean;
  setPingMode(on: boolean): void;
  /** Whether this player can pin future cities here: not while watching, or once the game is over. */
  canPin(): boolean;
  setPinMode(on: boolean): void;
  /** Mark a tile for your team. Returns false when pings are unavailable or you pinged a moment ago. */
  sendPing(hex: Hex): boolean;
  /** `toPromote`: a garrison held in a captured city is refused unless it is picked only to choose its promotion. */
  select(sel: Selection, jump?: boolean, toPromote?: boolean): void;
  setMode(mode: 'normal' | 'ranged' | 'move'): void;
  /** `stops` is the seat's own copy of `missionStops`, for a mission's order to change in place. */
  editOrders(fn: (orders: Order[], view: PlayerView, stops: MissionStop[]) => Order[], feedback?: OrderFeedback): void;
  nextUnit(): void;
  /** An aircraft selected from the queue was just answered (an order, Skip, Wait or Heal): move on, as a land unit's order does. */
  airAnswered(plane: number): void;
  nextDecision(first?: boolean): void;
  /** Open one pending decision where it is answered (a unit or city selected, Research, Diplomacy, a goal's dialog). */
  openDecision(decision: PendingDecision): void;
  /** Keep an aircraft as it is this turn: a Fighter stays on guard, a Bomber holds. It leaves the Return queue until next turn. */
  holdAir(plane: number): void;
  /** Keep a Fighter patrolling until damaged or a Bomber waiting until enemies come within reach. */
  sleepAir(plane: number): void;
  /** The same for several aircraft at once, or an end to it. The selection stays. `button`: by the rest button, whose Undo may wake them again. */
  restAir(planes: readonly number[], asleep: boolean, button?: boolean): void;
  /** Heal (H): rest a damaged aircraft in its hangar until full health; again to stop. */
  healAir(plane: number): void;
  toggleReady(seat?: Seat): Promise<void>;
  /** After a repeated failure: resolve the turn with every human's orders emptied (the AI seats plan as usual). */
  endTurnWithoutOrders(): void;
  resolveToEnd(): void;
  stopResolving(): void;
  jumpTo(hex: Hex, clear?: boolean, shimmer?: boolean): void;
  /** Show a finished technology's unlock card again (from the turn report). */
  reopenUnlock(tech: TechId): void;
  /** Show an era-up takeover again (from the turn report). */
  reopenEra(era: number, first: boolean): void;
  /** AI-vs-AI observer mode state (inactive in human games). */
  observer: ObserverState;
  observerPlay(): void;
  observerPause(): void;
  observerTogglePlay(): void;
  observerSetSpeed(speed: ObserverSpeed): void;
  observerStepForward(): void;
  observerStepBack(): void;
  observerSetPerspective(perspective: ObserverPerspective): void;
  observerToggleCleanHud(): void;
  observerSetCleanHud(clean: boolean): void;
  observerFitWorld(): void;
  set(p: Partial<State>): void;
}

let focusSeq = 0;
/** Below zero, apart from `notice.ts`'s own ids. */

function readViews(client: GameClient, humans: number[], firstView?: PlayerView): PlayerView[] {
  return humans.map((p) => p === firstView?.me ? firstView : client.view(p));
}

/** The human players of a game, from any player's view. */
function humanIds(view: PlayerView): number[] {
  const ids = view.players.filter((p) => p.is_human).map((p) => p.id);
  return ids.length ? ids : [0];
}

const emptySeats = (n: number) => ({
  endTurnConfirmation: null,
  turnFailure: null,
  warPrompt: null,
  diplomacyTakeover: null,
  attacker: null,
  notice: null,
  orders: Array.from({ length: n }, (): Order[] => []),
  missionStops: Array.from({ length: n }, (): MissionStop[] => []),
  errors: Array.from({ length: n }, (): OrderError[] => []),
  ready: Array.from({ length: n }, () => false),
});

export type PlaceState = NonNullable<State['place']>;
export type AirState = State['air'];
export type ImproveState = State['improve'];

export const IDLE_AIR: AirState = { plane: null, what: null, hover: null };
export const IDLE_IMPROVE: ImproveState = { hover: null, pick: null };

/** Exclusive active map tool: entering any tool clears all others. */
export type MapTool =
  | { kind: 'idle' }
  | { kind: 'ping' }
  | { kind: 'pin' }
  | { kind: 'ranged' }
  | { kind: 'move' }
  | { kind: 'place'; place: PlaceState }
  | { kind: 'air'; air: AirState & { what: AirPick } }
  | { kind: 'improve'; improve: ImproveState };

/** True when an explicit targeting/placement map tool is currently armed. */
function hasExplicitMapTool(
  s: Pick<State, 'pingMode' | 'pinMode' | 'mode' | 'place' | 'air'>,
): boolean {
  return s.pingMode || s.pinMode || s.place !== null || s.air.what !== null || s.mode === 'ranged' || s.mode === 'move';
}

/** Derives the single active map tool from the backwards-compatible store fields. */
export function activeMapTool(
  s: Pick<State, 'pingMode' | 'pinMode' | 'mode' | 'place' | 'air' | 'improve'>,
): MapTool {
  if (s.pingMode) return { kind: 'ping' };
  if (s.pinMode) return { kind: 'pin' };
  if (s.place) return { kind: 'place', place: s.place };
  if (s.air.what !== null) return { kind: 'air', air: s.air as AirState & { what: AirPick } };
  if (s.mode === 'ranged' || s.mode === 'move') return { kind: s.mode };
  if (s.improve.pick !== null) return { kind: 'improve', improve: s.improve };
  return { kind: 'idle' };
}

/** Projects a `MapTool` onto the six mutually exclusive store fields. */
export function mapToolFields(
  tool: MapTool,
): Pick<State, 'pingMode' | 'pinMode' | 'mode' | 'place' | 'air' | 'improve'> {
  switch (tool.kind) {
    case 'idle':
      return { pingMode: false, pinMode: false, mode: 'normal', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'ping':
      return { pingMode: true, pinMode: false, mode: 'normal', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'pin':
      return { pingMode: false, pinMode: true, mode: 'normal', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'ranged':
      return { pingMode: false, pinMode: false, mode: 'ranged', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'move':
      return { pingMode: false, pinMode: false, mode: 'move', place: null, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'place':
      return { pingMode: false, pinMode: false, mode: 'normal', place: tool.place, air: IDLE_AIR, improve: IDLE_IMPROVE };
    case 'air':
      return { pingMode: false, pinMode: false, mode: 'normal', place: null, air: tool.air, improve: IDLE_IMPROVE };
    case 'improve':
      return { pingMode: false, pinMode: false, mode: 'normal', place: null, air: IDLE_AIR, improve: tool.improve };
  }
}

/**
 * Enforces `MapTool` mutual exclusion on any `store.set(patch)` call: entering any explicit map tool
 * or intentional improvement pick clears all other map tool fields, while passive improvement hover
 * previews are ignored whenever an explicit map tool is already armed.
 */
export function normalizeMapToolPatch(
  patch: Partial<State>,
  current?: Pick<State, 'pingMode' | 'pinMode' | 'mode' | 'place' | 'air' | 'improve'>,
): Partial<State> {
  if (patch.pingMode === true) return { ...patch, ...mapToolFields({ kind: 'ping' }) };
  if (patch.pinMode === true) return { ...patch, ...mapToolFields({ kind: 'pin' }) };
  if (patch.place != null) return { ...patch, ...mapToolFields({ kind: 'place', place: patch.place }) };
  if (patch.air != null && patch.air.what !== null) {
    return { ...patch, ...mapToolFields({ kind: 'air', air: patch.air as AirState & { what: AirPick } }) };
  }
  if (patch.mode === 'ranged' || patch.mode === 'move') return { ...patch, ...mapToolFields({ kind: patch.mode }) };
  if (patch.improve != null) {
    if (patch.improve.pick !== null) {
      return { ...patch, ...mapToolFields({ kind: 'improve', improve: patch.improve }) };
    }
    if (patch.improve.hover !== null && current && hasExplicitMapTool(current)) {
      const { improve: _ignored, ...rest } = patch;
      return rest;
    }
  }
  return patch;
}

/** Closes all transient overlays, dialogs, selection, and active map tools without wiping game-history state. */
export function resetTransientOverlays(): Partial<State> {
  return {
    selection: null,
    attacker: null,
    territory: { open: false, claimHover: false },
    ...mapToolFields({ kind: 'idle' }),
    reportOpen: false,
    reportArrow: null,
    heldReportRequest: undefined,
    reportFocus: undefined,
    techOpen: false,
    techFocus: null,
    marketDraft: null,
    diplomacyTeam: null,
    diplomacyTakeover: null,
    vpExpanded: false,
    goalDialog: null,
    goalDialogUnit: null,
    freeTechsOpen: false,
    promotionModalOpen: false,
    endTurnConfirmation: null,
    turnFailure: null,
    warPrompt: null,
    notice: null,
    unlockReopen: null,
    eraReopen: null,
    holdReopen: null,
  };
}

let sessionResets = 0;
export const PLAN_CHANGED = 'The turn or orders changed. Review them before ending the turn.';
/** `busy` while Ready waits for the host's answer. */
export const CHECKING_ORDERS = 'Checking your orders…';
const HOST_CHECK_MS = 5000;
const NOT_CHECKED = 'The host hasn’t checked your orders yet. Press Ready again.';
/** The second time in a row. The notice then has a Reconnect button. */
export const HOST_SILENT = 'The host isn’t answering.';
/** Resets all game-scoped UI, overlays, map tools, reports, animations, and per-game tracking flags. */
export function resetSessionUi(): Partial<State> {
  return {
    sessionResets: ++sessionResets,
    ...resetTransientOverlays(),
    report: null,
    imposable: [],
    hostVerdict: null,
    warCancelled: null,
    reportHistory: [],
    reportTurn: null,
    fights: null,
    pings: [],
    anim: null,
    lastHash: null,
    meetingPeople: null,
    alarmSeen: [],
    alarmStep: {},
    siegeSeen: {},
    forgeAsked: {},
    airHeld: {},
    freeTechsPrompted: {},
    promotionModalDismissed: {},
    outcomeDismissed: false,
    outcomeStage: 'reveal',
    defeatDismissed: [],
    eliminationTurns: {},
    eliminationRanks: {},
    introSeats: [],
    training: null,
    // Live game feedback belongs to one game: startGame, local autosave resume/rewind and an online host's join restore it after this.
    liveFeedbackEnabled: false,
    liveFeedbackConsented: false,
    liveFeedback: [],
  };
}

/** Eliminated-team spectator state (both multiplayer host-authorized and single-player Watch).
 * Distinct from AI-vs-AI replay `observer` (`observer.active`), so a remote guest is never coupled
 * to the local replay engine. */
export interface SpectatorState {
  /** True once the seat's entire team (human and AI) is eliminated and full-map observation is unlocked. */
  unlocked: boolean;
  /** True after a solo human chose Watch while an AI teammate is still alive; promotes to `unlocked` when the final teammate falls. */
  watching: boolean;
  /** Active perspective: `'god'` (full-map omniscient view) or a specific `PlayerId` (fogged view). */
  perspective: ObserverPerspective;
  /** Authenticated human seat's own PlayerId (preserved even while viewing another empire's perspective). */
  seatPlayer: number | null;
}

export const INACTIVE_SPECTATOR: SpectatorState = {
  unlocked: false,
  watching: false,
  perspective: 'god',
  seatPlayer: null,
};

/** Spectator state applies only to single-local-seat games (solo or online); local hot-seat keeps seats isolated. */
export const seatSpectator = (spectator: SpectatorState | null | undefined, seatIndex: number, seatCount: number): SpectatorState | null =>
  seatCount === 1 && seatIndex === 0 ? (spectator ?? null) : null;

/** The player's own seat id, kept distinct from `view.me` when a spectator inspects another empire. */
export const seatPlayerId = (view: PlayerView, spectator?: SpectatorState | null): number =>
  spectator?.seatPlayer ?? view.me;

/** Every seat whose empire is still alive is Ready (eliminated seats never hold up the turn). */
export function allReady(views: PlayerView[], ready: boolean[]): boolean {
  return views.every((v, i) => ready[i] || isEliminated(v));
}

export const isEliminated = (view: PlayerView): boolean =>
  view.players.find((p) => p.id === view.me)?.alive === false;

/** True when the player's own authenticated seat is eliminated (even while viewing a living empire's perspective). */
export const isSeatEliminated = (view: PlayerView, spectator?: SpectatorState | null): boolean => {
  const id = seatPlayerId(view, spectator);
  return view.players.find((p) => p.id === id)?.alive === false;
};

/** True once every member (human and AI) of the player's own team has been eliminated. */
export const isTeamEliminated = (view: PlayerView, spectator?: SpectatorState | null): boolean => {
  const id = seatPlayerId(view, spectator);
  const me = view.players.find((p) => p.id === id);
  if (!me || me.alive) return false;
  return !view.players.some((p) => p.team === me.team && p.alive);
};

/** True when the HUD should be strictly read-only (AI-vs-AI observer OR eliminated human spectator). */
export const isReadOnlyObserver = (s: Pick<State, 'observer' | 'spectator' | 'views' | 'seat'>): boolean => {
  if (s.observer.active) return true;
  const view = s.views?.[s.seat];
  if (!view) return false;
  return isSeatEliminated(view, seatSpectator(s.spectator, s.seat, s.views?.length ?? 0));
};

/** God view: the whole map, through nobody's eyes (watching AI vs AI, or an eliminated player watching on). */
export const isGodView = (s: Pick<State, 'observer' | 'spectator'>): boolean =>
  (s.observer.active && s.observer.perspective === 'god') || (s.spectator.unlocked && s.spectator.perspective === 'god');

/** One connected online observer controls pacing; the others acknowledge its turns automatically. */
export function observerController(net: NetState): SeatStatus | undefined {
  return net.seats.filter((s) => s.connected).sort((a, b) => a.seat - b.seat)[0];
}

/** Observers may advance the AI game only after every human empire has fallen. */
export function canResolveToEnd(view: PlayerView, net: NetState | null = null, spectator?: SpectatorState | null): boolean {
  if (view.finished || view.continued_after_victory || !isSeatEliminated(view, spectator) || view.players.some((p) => p.is_human && p.alive)) return false;
  const controller = net && observerController(net);
  return !controller || controller.seat === net?.mySeat;
}

const archivePlaytests = new WeakSet<GameClient>();

export function saveFile(client: GameClient, views: PlayerView[], opts?: { includeLiveFeedback?: boolean }): SaveFile {
  const state = useGame.getState();
  const includeLiveFeedback = Boolean(opts?.includeLiveFeedback);
  const pendingOrders = client === state.client && !state.observer.active && state.orders.some((seatOrders) => seatOrders.length > 0)
    ? state.orders
    : undefined;
  return {
    ...(archivePlaytests.has(client) ? { archivePlaytest: ASTRA_PLAYTEST } : {}),
    unitIntros: state.unitIntros,
    format: 'legatum-save',
    version: 1,
    client: client.kind === 'remote' ? 'wasm' : client.kind,
    savedAt: new Date().toISOString(),
    turn: views[0]?.turn ?? 1,
    names: views.map((v) => v.players.find((p) => p.id === v.me)?.name ?? `Player ${v.me + 1}`),
    game: client.save(),
    rulesVersion: RULES.saveVersion,
    playtest: buildLabel,
    ...(BUILD_ID ? { build: BUILD_ID } : {}),
    ...(includeLiveFeedback && state.liveFeedbackEnabled ? {
      liveFeedbackEnabled: true,
      liveFeedbackConsented: state.liveFeedbackConsented && ownsCampaign(campaign),
    } : {}),
    ...(includeLiveFeedback && state.liveFeedback.length ? { liveFeedback: state.liveFeedback } : {}),
    ...(state.rewinds.length ? { rewinds: state.rewinds } : {}),
    ...(pendingOrders ? { pendingOrders } : {}),
    ...(client === state.client && state.imposable.some((teams) => teams.length) ? { imposable: state.imposable } : {}),
    ...(pendingOrders && state.missionStops.some((list) => list.length) ? { missionStops: state.missionStops } : {}),
  };
}

/**
 * The online host's save file: the same envelope and engine save as a solo game, marked `online`.
 * `game` is the host engine's own save, so Host from a save and Load from file both read it.
 */
export function onlineSaveFile(game: string, views: PlayerView[]): SaveFile {
  const view = views[0];
  return {
    unitIntros: useGame.getState().unitIntros,
    format: 'legatum-save',
    version: 1,
    client: 'wasm',
    savedAt: new Date().toISOString(),
    turn: view?.turn ?? 1,
    names: view ? view.players.filter((p) => p.is_human).map((p) => p.name) : [],
    game,
    rulesVersion: RULES.saveVersion,
    playtest: buildLabel,
    ...(BUILD_ID ? { build: BUILD_ID } : {}),
    online: true,
  };
}

/** The host's current game as save-file text, or null when this tab hosts no game. */
export function hostedSaveText(): string | null {
  const { views } = useGame.getState();
  const game = hostedGameSave();
  return game && views?.length ? JSON.stringify(onlineSaveFile(game, views)) : null;
}

export function parseAutosave(raw: string | null): SaveFile | null {
  try {
    if (!raw) return null;
    checkSaveText(raw);
    const s = JSON.parse(raw) as SaveFile;
    return s?.format === 'legatum-save' && s.version === 1 && s.client === 'wasm' &&
      typeof s.game === 'string' && Number.isFinite(Date.parse(s.savedAt)) && Number.isInteger(s.turn) &&
      Array.isArray(s.names) && s.names.every((name) => typeof name === 'string') ? s : null;
  } catch {
    return null;
  }
}

/** The game now on screen: its autosaves share this id (autosaveStore.ts). Changes only when a new game or a file replaces it. */
let campaign = newCampaignId();
/** The id of the game on screen, for "Load an earlier turn". */
export const currentCampaign = () => campaign;
const ownsCampaign = (id: string) => getCampaignOwner(id) === getAccountSession()?.account.id;

/** Whose city pins these are (mapPins.ts): the online game or the local campaign, and the player in this seat. */
export function pinKey(s: Pick<State, 'client' | 'views' | 'seat'>): string | null {
  const view = s.views?.[s.seat];
  if (!view) return null;
  const game = s.client instanceof RemoteClient ? s.client.gameId : campaign;
  return game && `${game}:${view.me}`;
}
let noticedCampaign: string | null = null;
let lastPingAt = 0;
let pingSeq = 0;

/**
 * Open a save made with other rules in a build the site still serves (platform/versions.ts). An autosave is found
 * there by its campaign (the same browser database); a chosen file is handed over through browser storage.
 * True once the other page is opening.
 */
async function openInOwnBuild(save: SaveFile, campaign: string | null, explicitBaseRevision?: number): Promise<boolean> {
  // A page another build sent this save to never sends it on again (no back and forth if the list is wrong).
  const arrived = pageLaunch();
  if (arrived?.kind === 'continue' || arrived?.kind === 'open') return false;
  const target = buildForSave(await fetchVersions(), saveRulesVersion(save.game), save.build);
  if (!target) return false;
  if (
    campaign &&
    (await listAutosaves()).some((r) => r.campaign === campaign && r.turn === save.turn && r.savedAt === save.savedAt)
  ) {
    navigate(buildUrl(target.id, { continue: campaign }));
    return true;
  }
  const baseRev =
    explicitBaseRevision ??
    (campaign ? (getTabLoadedRevision(campaign) ?? restoreTabRevisionForRecord(campaign, save.turn, save.savedAt)) : null);
  if (!(await handOffSave(JSON.stringify(save), campaign ?? undefined, baseRev ?? undefined))) return false;
  navigate(buildUrl(target.id, { open: 'save' }));
  return true;
}

/**
 * Writes the autosave. Returns the engine save it holds (null if it could not be made), so the caller need not ask the
 * engine again. `uploadNow` sends the game record now rather than at the next checkpoint (after a rewind).
 */
function writeAutosave(client: GameClient, views: PlayerView[], uploadNow = false): string | null {
  const game = campaign;
  const failed = () => {
    // The game goes on, but never silently: one calm notice per game offers Save to file.
    if (noticedCampaign === game) return;
    noticedCampaign = game;
    useGame.getState().set({ autosaveNotice: true });
  };
  const first = views[0];
  if (!first) return null;
  let savedGame: string | null = null;
  try {
    const tSave0 = perfNow();
    const save = saveFile(client, views, { includeLiveFeedback: true });
    const contents = JSON.stringify(save);
    const tSave1 = perfNow();
    if (tSave0 !== null && tSave1 !== null && first.turn > 1) {
      addTurnIoMs(first.turn - 1, tSave1 - tSave0);
    }
    checkSaveText(contents);
    const draft = { campaign: game, turn: save.turn, savedAt: save.savedAt, label: save.names.join(' & '), faction: first.players.filter((p) => p.is_human).map((p) => p.faction).join(' & '), text: contents };
    void keepAutosave(draft, unsentTurn)
      .then(() => { if (useGame.getState().autosaveNotice) useGame.getState().set({ autosaveNotice: false }); })
      .catch(failed);
    void uploadCloudSave(draft, { rewind: uploadNow });
    savedGame = save.game;
  } catch {
    failed();
  }
  if (client.archive && !first.continued_after_victory && (uploadNow || first.finished || isHistoryCheckpoint(first.turn - 1))) {
    try {
      const { liveFeedback, rewinds } = useGame.getState();
      const playtest = archivePlaytests.has(client) ? ASTRA_PLAYTEST : undefined;
      void recordGameHistory(historyToRecord(client as { archive(): string }, liveFeedback, rewinds, getPerfSummary(), playtest)).catch((error) => useGame.getState().set({ error: String(error) }));
    } catch (error) { useGame.getState().set({ error: `Could not record game history: ${String(error)}` }); }
  }
  return savedGame;
}

function capitalOrUnit(v: PlayerView): Hex | null {
  const c = v.cities.find((c) => c.owner === v.me && c.is_capital) ?? v.cities.find((c) => c.owner === v.me);
  if (c) return c.pos;
  const u = v.units.find((u) => u.owner === v.me && u.kind === 'Settler') ?? v.units.find((u) => u.owner === v.me);
  // With nothing left but a city an army occupies, that is the place to look at.
  return u?.pos ?? lastCitiesOccupied(v)[0]?.pos ?? null;
}

/**
 * Whether a new game opens with the people's introduction. On for players; automated play-throughs
 * (the e2e fixtures) turn it off with `legatum.intro.v1 = off` so every test does not have to press Begin.
 */
export function introEnabled(): boolean {
  try {
    return globalThis.localStorage?.getItem('legatum.intro.v1') !== 'off';
  } catch {
    return true;
  }
}

/** The store's one place for refused missions: whoever sets orders or errors, each mission order says itself whether it was refused. */
function withRefusedMissions(s: State, next: Partial<State>): Partial<State> {
  if (!next.orders && !next.errors) return next;
  const orders = next.orders ?? s.orders, errors = next.errors ?? s.errors;
  const marked = orders.map((list, seat) => list && markRefusedMissions(list, errors[seat]));
  if (marked.every((list, seat) => list === orders[seat])) return next;
  // The notice's Undo and the end-turn review know their orders by their list.
  const notice = next.notice === undefined ? s.notice : next.notice, seat = notice ? orders.indexOf(notice.after) : -1;
  const review = next.endTurnConfirmation === undefined ? s.endTurnConfirmation : next.endTurnConfirmation;
  return { ...next, orders: marked, ...(notice && seat >= 0 ? { notice: { ...notice, after: marked[seat]! } } : {}),
    ...(review && review.orders === orders[review.seat] ? { endTurnConfirmation: { ...review, orders: marked[review.seat]! } } : {}) };
}

export const useGame = create<State>((put, get, api) => {
  const set: typeof put = (change: State | Partial<State> | ((s: State) => State | Partial<State>), replace?: boolean) =>
    put((s) => withRefusedMissions(s, typeof change === 'function' ? change(s) : change) as State, replace as true);
  api.setState = set;

  /** Online the engine checks an edit a moment later: the edit the turn's counts still wait to hear about. */
  let uncheckedEdit: { orders: Order[]; changed: number[] } | null = null;
  let pendingPurchase: { orders: string; changed: number[] } | null = null;
  /** Open one aircraft from the queue (Return or the move-on after an order): its card, and the strike picker when it has a target. */
  const openAircraft = (id: number) => {
    get().select({ kind: 'air', id }, true);
    const s = get();
    const view = s.views?.[s.seat];
    const plane = view?.aircraft?.find((a) => a.id === id);
    const city = plane && view?.cities.find((c) => c.id === plane.city);
    // The picker opens only with something to pick; otherwise the card alone.
    const targets = view && plane && city ? spotsIn(view, city, effectiveRange(plane.kind), s.orders[s.seat] ?? []).hostile.length : 0;
    set(targets
      ? mapToolFields({ kind: 'air', air: { plane: id, what: 'strike', hover: null } })
      : { air: { plane: id, what: null, hover: null } });
  };
  const orderFeedback = (name: OrderFeedback, errors: OrderError[], changed: number[]) => {
    const error = errors.find((e) => e.index < 0 || changed.includes(e.index));
    if (error) {
      set({ error: error.message }); // Invalid feedback always has a visible reason.
      feel.invalid();
    } else feel[name]();
  };
  const reconcileValidationError = (
    currentError: string | null,
    prevSeatErrors: OrderError[],
    nextSeatErrors: OrderError[],
  ): string | null => {
    if (
      currentError !== null &&
      prevSeatErrors.some((err) => err.message === currentError) &&
      !nextSeatErrors.some((err) => err.message === currentError)
    ) {
      return nextSeatErrors[0]?.message ?? null;
    }
    return currentError;
  };
  const validateSeat = (seat: Seat, orders: Order[]) => {
    const { client, humans } = get();
    const human = humans[seat];
    if (!client || human === undefined) return [];
    try {
      if (client instanceof RemoteClient) {
        const view = get().views?.[seat];
        if (view) orders = withAirHealing(view, orders, get().airHeld[view.me]);
        client.syncOrders(orders);
      }
      return client.validate(human, orders);
    } catch (e) {
      return [{ index: -1, message: String(e) }];
    }
  };

  // Online timers resolve the host's current plan even if the player never presses Ready.
  const syncAirPosture = (view: PlayerView, previous?: Hold) => {
    const { client, seat, orders, airHeld, ready, errors } = get();
    if (!(client instanceof RemoteClient)) return;
    const plan = orders[seat] ?? [];
    // One aircraft changed posture. Only entering/leaving a Fighter Heal changes the payload.
    if (withAirHealing(view, plan, previous).length === withAirHealing(view, plan, airHeld[view.me]).length) return;
    const nextErrors = [...errors];
    nextErrors[seat] = validateSeat(seat, plan);
    const nextReady = [...ready];
    nextReady[seat] = false;
    set({ errors: nextErrors, ready: nextReady });
  };

  /** Validates the orders kept for this turn against the loaded client, silently dropping any the engine now refuses. */
  const parsePendingOrders = (client: GameClient, humans: number[], pending: KeptOrders | null): { orders: Order[][]; missionStops: MissionStop[][]; errors: OrderError[][] } | null => {
    if (pending === null) return null;
    let kept: unknown, stops: unknown = null;
    try { kept = JSON.parse(pending.text); } catch { return null; }
    try { stops = JSON.parse(pending.stops ?? 'null'); } catch { /* the orders still stand */ }
    if (!Array.isArray(kept)) return null;
    const validate = (seat: number, orders: Order[]): OrderError[] => {
      const human = humans[seat];
      if (human === undefined) return [];
      try {
        return client.validate(human, orders);
      } catch (e) {
        return [{ index: -1, message: String(e) }];
      }
    };
    const nextOrders = humans.map((_, seat) => {
      let list: Order[] = Array.isArray(kept[seat]) ? kept[seat] : [];
      for (let pass = 0; pass < 4 && list.length; pass++) {
        const bad = validate(seat, list);
        if (!bad.length) break;
        list = bad.some((e) => e.index < 0) ? [] : list.filter((_, i) => !bad.some((e) => e.index === i));
      }
      return list;
    });
    if (!nextOrders.some((list) => list.length)) return null;
    return { orders: nextOrders, missionStops: nextOrders.map((list, seat) => readStops(Array.isArray(stops) ? stops[seat] : null, list)), errors: humans.map((_, seat) => validate(seat, nextOrders[seat] ?? [])) };
  };

  // The last good save string, to recover after a WASM panic (which leaves the module unusable
  // until the game is recreated). Kept outside the store: it's large and never rendered.
  let lastGood: string | null = null;
  // How many times in a row this same turn, from this same state, failed to resolve.
  let failedTurn: { key: string; count: number } | null = null;
  /** Training mode: the search behind this turn's AI orders, its owning client/turn, and its result for the report. */
  let trainingDriver: TrainingDriver | null = null;
  let trainingOwner: { client: GameClient; turn: number } | null = null;
  let pausedTraining: { client: GameClient; turn: number } | null = null;
  let trainedThisTurn: TrainingProgress | null = null;
  /** Permanently discard the active/paused training search (on game replacement, teardown, or new turn). */
  const stopTraining = () => {
    trainingDriver?.cancel();
    trainingDriver = null;
    trainingOwner = null;
    pausedTraining = null;
    trainedThisTurn = null;
    if (get().training) set({ training: null });
  };
  /**
   * Pause unfinished training when hiding a resumable game or attempting an async replacement that may fail.
   * Preserves an already-settled driver (no timers left, result already applied to the engine) so Resume or
   * a rejected load never loses the applied search or restarts it unnecessarily.
   */
  const pauseTraining = () => {
    if (!trainingDriver) return;
    if (trainingDriver.done) {
      const t = get().training;
      if (t?.waiting) set({ training: { ...t, waiting: false } });
      return;
    }
    const owner = trainingOwner;
    trainingDriver.cancel();
    trainingDriver = null;
    trainingOwner = null;
    pausedTraining = owner;
    trainedThisTurn = null;
    if (get().training) set({ training: null });
  };
  let observerTimer: ReturnType<typeof setTimeout> | null = null;
  const stopResolving = () => {
    if (observerTimer !== null) clearTimeout(observerTimer);
    observerTimer = null;
    set({ resolvingToEnd: false });
  };
  const queueObserverTurn = () => {
    if (!get().resolvingToEnd) return;
    if (observerTimer !== null) clearTimeout(observerTimer);
    // Yield between turns so Stop and the rest of the UI remain usable.
    observerTimer = setTimeout(() => {
      observerTimer = null;
      const s = get();
      const view = s.views?.[s.seat];
      if (!s.resolvingToEnd) return;
      if (!view || !canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, s.spectator) || s.screen !== 'game' || s.error ||
        (s.client?.kind === 'remote' && s.net?.conn !== 'open')) {
        stopResolving();
        return;
      }
      if (!s.busy && !s.ready[s.seat]) s.toggleReady();
    }, 150);
  };
  // The engine save is the biggest thing a turn makes (1.7 MB by turn 220), so a caller that just made one passes it in.
  const remember = (client: GameClient, saved: string | null = null) => {
    try {
      lastGood = saved ?? client.save();
    } catch {
      // keep the previous one
    }
  };

  let turnSeq = 0;
  let observerStepping = false;
  let playbackTimer: ReturnType<typeof setTimeout> | null = null;
  const clearObserverTimer = () => {
    if (playbackTimer !== null) {
      clearTimeout(playbackTimer);
      playbackTimer = null;
    }
  };
  const stopObserverPlayback = () => {
    clearObserverTimer();
    if (get().observer.active) stopPlanningAhead();
    if (get().observer.playing) set({ observer: { ...get().observer, playing: false } });
  };
  const scheduleObserverStep = () => {
    clearObserverTimer();
    const { observer, screen, views, anim } = get();
    if (!observer.active || !observer.playing || screen !== 'game' || views?.[0]?.finished) return;
    playbackTimer = setTimeout(() => {
      playbackTimer = null;
      const cur = get();
      if (!cur.observer.active || !cur.observer.playing || cur.screen !== 'game') return;
      cur.observerStepForward();
      if (!observerStepping && get().observer.playing && !get().views?.[0]?.finished) scheduleObserverStep();
    }, observerStepDelayMs(observer.speed, anim));
  };

  // Pending end-turn commit timing bound to a monotonic game generation so game replacement cannot
  // leak an old turn into the next game, and hiding/flushing before rAF finalizes using synchronous
  // commit time without counting background/hidden intervals.
  let perfGameGeneration = 0;
  let pendingEndTurnPerf: {
    generation: number;
    turn: number;
    wasmMs: number;
    ioMs: number;
    commitStart: number | null;
    syncCommitMs: number;
    frameId: number | null;
  } | null = null;

  const cancelPendingEndTurnPerf = () => {
    if (!pendingEndTurnPerf) return;
    if (pendingEndTurnPerf.frameId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(pendingEndTurnPerf.frameId);
    }
    pendingEndTurnPerf = null;
  };

  const finalizePendingEndTurnPerf = (useSyncCommit = false) => {
    const pending = pendingEndTurnPerf;
    if (!pending) return;
    pendingEndTurnPerf = null;
    if (pending.frameId !== null && typeof cancelAnimationFrame === 'function') {
      cancelAnimationFrame(pending.frameId);
    }
    if (pending.generation !== perfGameGeneration) return;
    const tEnd = useSyncCommit ? null : perfNow();
    const commitMs = !useSyncCommit && pending.commitStart !== null && tEnd !== null
      ? tEnd - pending.commitStart
      : pending.syncCommitMs;
    recordEndTurn(pending.turn, {
      wasm: pending.wasmMs,
      io: pending.ioMs,
      commit: commitMs,
      total: pending.wasmMs + pending.ioMs + commitMs,
    });
  };

  const afterLoad = (client: GameClient, pending: KeptOrders | null = null) => {
    turnSeq++;
    observerStepping = false;
    const previous = get().client;
    let replacingSameGame = false;
    if (previous !== client && previous?.archive) {
      try {
        const playtest = archivePlaytests.has(previous) ? ASTRA_PLAYTEST : undefined;
        const history = historyToRecord(previous as { archive(): string }, get().liveFeedback, get().rewinds, getPerfSummary(), playtest);
        replacingSameGame = Boolean(client.archive && JSON.parse(client.archive()).metadata.game_id === JSON.parse(history).metadata.game_id);
        if (!replacingSameGame && !get().views?.[0]?.continued_after_victory) void abandonGameHistory(history).catch((error) => set({ error: String(error) }));
      }
      catch (error) { set({ error: String(error) }); }
    }
    if (previous && previous !== client) previous.dispose?.();
    if (!previous || (previous !== client && !replacingSameGame)) {
      cancelPendingEndTurnPerf();
      perfGameGeneration++;
      resetGamePerf();
    }
    // Reloading the same game keeps its samples but still swaps the map: draws from here on are the new one's.
    markGameReplaced();
    stopResolving();
    stopTraining();
    clearObserverTimer();
    // A local game replaces any online session: its socket must not reinstall itself later.
    dropRemote();
    remember(client);
    const firstView = client.view(0);
    const isObserver = firstView.players.every((p) => !p.is_human);
    const humans = isObserver ? [] : humanIds(firstView);
    const observer = isObserver
      ? createObserverState(firstView.turn, client.save(), client.hash?.() ?? '')
      : INACTIVE_OBSERVER;
    const views = isObserver ? [readObserverView(client, 'god')] : readViews(client, humans, firstView);
    const primaryView = views[0];
    const hex = primaryView ? capitalOrUnit(primaryView) : null;
    const seats = emptySeats(isObserver ? 1 : humans.length);
    const restored = isObserver ? null : parsePendingOrders(client, humans, pending);
    const initialOrders = restored ? restored.orders : seats.orders;
    set({
      ...resetSessionUi(),
      client,
      humans,
      observer,
      views,
      unitIntros: baselineUnitIntros(views),
      spectator: INACTIVE_SPECTATOR,
      screen: 'game',
      seat: 0,
      ...seats,
      ...(restored ?? {}),
      busy: null,
      error: null,
      focus: hex ? { hex, seq: ++focusSeq } : null,
    });
    if (!isObserver && primaryView) {
      const first = nextUnitNeedingOrders(primaryView, initialOrders[0] ?? [], null);
      if (first) get().select({ kind: first.kind, id: first.id }, true);
      startTraining();
      startPlanningAhead();
    }
  };

  const openSave = async (
    save: SaveFile,
    opts: {
      forkHistory?: boolean;
      resume?: string | null;
      rewind?: {
        from: number;
        prior: Rewind[];
        liveFeedback: LiveFeedbackEntry[];
        liveFeedbackEnabled: boolean;
        liveFeedbackConsented: boolean;
      } | null;
      restoreOrders?: boolean;
      baseRevision?: number;
    } = {},
  ) => {
    const { forkHistory = false, resume = null, rewind = null, restoreOrders = false, baseRevision } = opts;
    const openingSession = getAccountSession();
    const wasWaitingForTraining = Boolean(get().training?.waiting);
    turnSeq++;
    stopPlanningAhead();
    stopResolving();
    pauseTraining();
    set({ busy: 'Loading…', error: null, ...(wasWaitingForTraining ? { ready: get().humans.map(() => false) } : {}) });
    markGameStart();
    try {
      checkSaveText(save.game);
      if (!saveHasCurrentRules(save.game)) {
        // The site may still serve the build that made it: the game continues there, on its own rules.
        if (await openInOwnBuild(save, resume, baseRevision)) {
          stopTraining();
          markGameStartEnded();
          set({ busy: 'Opening the version this game started on…' });
          return;
        }
        throw new Error(olderRulesMessage(save.playtest));
      }
      if (needsOnlineHost(save)) throw new Error('This game has other players. Open Multiplayer and choose Host a saved game, so they can rejoin.');
      if (save.client !== 'wasm') throw new Error('This save used the retired TypeScript engine and cannot be loaded by the Rust engine.');
      const client = await createClient();
      measureTurn('loadClient', () => client.load(save.game));
      if (forkHistory) client.forkArchive?.();
      if (!save.online && save.archivePlaytest === ASTRA_PLAYTEST) archivePlaytests.add(client);
      // Read pending orders before afterLoad enters screen='game': avoids a window where the UI renders
      // empty orders or the 400ms persistence timer overwrites saved orders with null before read finishes.
      const keptOrders = restoreOrders && resume
        ? await readPendingOrders(resume, client.view(0).turn)
        : !rewind && Array.isArray(save.pendingOrders)
          ? { text: JSON.stringify(save.pendingOrders), stops: JSON.stringify(save.missionStops ?? null) }
          : null;
      campaign = resume ?? newCampaignId();
      measureTurn('afterLoad', () => afterLoad(client, keptOrders));
      // A watched game is not saved, as in startGame: an autosave here would replace the player's own saved game.
      const watched = get().observer.active;
      if (!resume && !watched) claimNewCampaignIfSignedIn(campaign);
      // A loaded turn may already have taken work before this session.
      workloadFor(get())?.markPartial();
      set({ unitIntros: baselineUnitIntros(get().views ?? [], save.unitIntros), ...(Array.isArray(save.imposable) && save.imposable.every(Array.isArray) ? { imposable: save.imposable } : {}) });
      // Never auto-enable the mic or import notes from external save files (resume === null).
      // On rewind, preserve the current game's notes and toggle; on autosave resume, restore and sanitize.
      const canRestore = !watched && openingSession === getAccountSession() && liveFeedbackAccess() !== false;
      if (rewind) {
        const enabled = canRestore && rewind.liveFeedbackEnabled;
        set({
          liveFeedbackEnabled: enabled,
          liveFeedbackConsented: enabled && rewind.liveFeedbackConsented,
          liveFeedback: sanitizeLiveFeedback(rewind.liveFeedback),
        });
      } else if (resume !== null && (save.liveFeedbackEnabled || Array.isArray(save.liveFeedback))) {
        const enabled = canRestore && Boolean(save.liveFeedbackEnabled);
        set({
          liveFeedbackEnabled: enabled,
          liveFeedbackConsented: enabled && save.liveFeedbackConsented === true && ownsCampaign(resume),
          liveFeedback: sanitizeLiveFeedback(save.liveFeedback),
        });
      }
      const views = get().views;
      const firstView = views?.[0];
      set({ rewinds: rewind && firstView ? [...rewind.prior, { at: new Date().toISOString(), from_turn: rewind.from, to_turn: firstView.turn }].slice(-MAX_REWINDS) : saveRewinds(save) });
      // Set only from a cloud save (cloudResume), now that it has loaded: the autosave below uploads against it.
      if (resume && baseRevision !== undefined) adoptCloudRevision(resume, baseRevision);
      // After a rewind the record goes up at once, so the stored copy loses the turns the player went back from.
      if (views && !watched) measureTurn('loadAutosave', () => writeAutosave(client, views, !!rewind));
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      const refusal = isMissingWasmError(message) ? message : loadErrorMessage(e, save.playtest);
      markGameStartEnded();
      set({ busy: null, error: get().screen === 'game' ? `${refusal} Your current game is unchanged.` : refusal });
      if (get().screen === 'game') {
        resumeTraining();
        if (!get().observer.active) startPlanningAhead();
      }
    }
  };

  // The AI empires decide while the player plans: one empire per step (off the main thread in the WASM Worker when
  // available, or one per idle moment on the main thread otherwise), so End Turn only has to resolve.
  let planAheadTimer: ReturnType<typeof setTimeout> | null = null;
  let planAheadFrame: number | null = null;
  let planAheadIdle: number | null = null;
  let planAheadSeq = 0;
  const stopPlanningAhead = () => {
    planAheadSeq++;
    if (planAheadTimer !== null) clearTimeout(planAheadTimer);
    if (planAheadFrame !== null && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(planAheadFrame);
    if (planAheadIdle !== null && typeof cancelIdleCallback === 'function') cancelIdleCallback(planAheadIdle);
    planAheadTimer = planAheadFrame = planAheadIdle = null;
  };
  const startPlanningAhead = (immediate = false) => {
    stopPlanningAhead();
    const client = get().client;
    if (!client || client.kind !== 'wasm' || typeof client.planAhead !== 'function') return;
    const mySeq = planAheadSeq;
    const workerReady = () => Boolean(client.usesWorker && typeof client.planAheadAsync === 'function');
    if (immediate && !workerReady()) return;
    const schedule = (delay: number, workerPath: boolean) => {
      planAheadTimer = setTimeout(() => {
        planAheadTimer = null;
        if (mySeq !== planAheadSeq) return;
        // Re-check Worker availability right before running so a Worker lost mid-turn never runs
        // synchronous main-thread planning on the 0 ms Worker schedule.
        const useWorkerNow = workerReady();
        if (workerPath && !useWorkerNow) {
          if (!immediate) schedule(PLAN_AHEAD_START_MS, false);
          return;
        }
        if (!useWorkerNow && typeof requestIdleCallback === 'function') {
          planAheadIdle = requestIdleCallback(() => { planAheadIdle = null; void one(); }, { timeout: PLAN_AHEAD_IDLE_TIMEOUT_MS });
        } else {
          void one();
        }
      }, delay);
    };
    const scheduleAfterPaint = (workerPath: boolean) => {
      if (typeof requestAnimationFrame !== 'function' || typeof document === 'undefined' || document.hidden) {
        schedule(PLAN_AHEAD_WORKER_START_MS, workerPath);
        return;
      }
      planAheadFrame = requestAnimationFrame(() => {
        planAheadFrame = null;
        if (mySeq !== planAheadSeq) return;
        if (workerPath && !workerReady()) {
          if (!immediate) schedule(PLAN_AHEAD_START_MS, false);
          return;
        }
        schedule(PLAN_AHEAD_WORKER_START_MS, workerPath);
      });
    };
    const one = async () => {
      if (mySeq !== planAheadSeq) return;
      const s = get();
      if (s.client !== client) return;
      if (immediate && (s.screen !== 'game' || !s.observer.active || !s.observer.playing)) return;
      const useWorker = workerReady();
      if (immediate && !useWorker) return;
      // Not now (the game is still opening, or a turn is resolving): look again shortly.
      if (s.busy || s.screen !== 'game') { schedule(PLAN_AHEAD_RETRY_MS, useWorker); return; }
      let left: number | null = 0;
      try {
        left = useWorker ? await client.planAheadAsync!() : client.planAhead!();
      } catch (e) {
        if (isWorkerCancelledError(e) || mySeq !== planAheadSeq) return;
        // Worker crashed/disabled mid-call: the main-thread engine is untouched, so switch cleanly
        // to the main-thread idle schedule instead of restoring or blocking at 0 ms.
        if (useWorker && !workerReady()) {
          if (!immediate) schedule(PLAN_AHEAD_START_MS, false);
          return;
        }
        // A failure here would have been End Turn's: restore the engine and let End Turn meet it, where the
        // player is told and offered a way on. Nothing more is decided ahead this turn.
        console.error('legatum: deciding an AI empire ahead of End Turn failed', e);
        if (lastGood) { try { client.load(lastGood); } catch { /* End Turn reports it */ } }
        return;
      }
      const after = get();
      if (mySeq !== planAheadSeq || after.client !== client) return;
      if (immediate && (after.screen !== 'game' || !after.observer.active || !after.observer.playing)) return;
      if (left === null) {
        // Worker became unavailable before/during sync without running synchronous main-thread work.
        if (!immediate) schedule(PLAN_AHEAD_START_MS, false);
        return;
      }
      if (left > 0) {
        const stillWorker = workerReady();
        if (immediate && !stillWorker) return;
        if (useWorker && !stillWorker) {
          schedule(PLAN_AHEAD_START_MS, false);
        } else {
          schedule(stillWorker ? PLAN_AHEAD_WORKER_GAP_MS : PLAN_AHEAD_GAP_MS, stillWorker);
        }
      }
    };
    // With an already-synced Web Worker, start planning AI seats off the main thread immediately after
    // yielding for the turn transition. When the Worker still needs its first save sync (`workerSynced === false`),
    // wait for the next animation frame (like `queueAutosave`) so main-thread `save()` never blocks first paint.
    // Main-thread fallback waits `PLAN_AHEAD_START_MS` so turn playback animations keep the frames to themselves.
    if (workerReady()) {
      if (client.workerSynced === false) scheduleAfterPaint(true);
      else schedule(PLAN_AHEAD_WORKER_START_MS, true);
    } else {
      schedule(PLAN_AHEAD_START_MS, false);
    }
  };

  // The autosave is written in the task after the new turn is drawn, not in End Turn's own: making the save text
  // and storing it was a quarter to a half of that task late in a game. Whatever needs the save to be current
  // (the next End Turn, the page going away) writes it first.
  let autosaveDue: GameClient | null = null;
  let autosaveFrame: number | null = null;
  let autosaveTimer: ReturnType<typeof setTimeout> | null = null;
  const flushAutosave = () => {
    finalizePendingEndTurnPerf(true);
    const client = autosaveDue;
    autosaveDue = null;
    if (autosaveFrame !== null) cancelAnimationFrame(autosaveFrame);
    if (autosaveTimer !== null) clearTimeout(autosaveTimer);
    autosaveFrame = autosaveTimer = null;
    const views = get().views;
    if (!client || get().client !== client || !views) return;
    const saved = measureTurn('writeAutosave', () => writeAutosave(client, views));
    measureTurn('remember', () => remember(client, saved));
  };
  const queueAutosave = (client: GameClient) => {
    autosaveDue = client;
    // A hidden page gets no frames (a game resolving to its end in a background tab): write at once.
    if (typeof requestAnimationFrame !== 'function' || typeof document === 'undefined' || document.hidden) { flushAutosave(); return; }
    autosaveFrame = requestAnimationFrame(() => {
      autosaveFrame = null;
      autosaveTimer = setTimeout(flushAutosave, 0);
    });
  };
  // The first order or forecast of a turn needs the turn loaded into this thread's engine. That is done here once the
  // turn's playback is over and the map is at rest, so it holds up neither. A player who asks sooner loads it then.
  let engineTimer: ReturnType<typeof setTimeout> | null = null;
  const queueEngineLoad = (client: GameClient) => {
    if (engineTimer !== null) clearTimeout(engineTimer);
    const look = (delay: number, before: string | null) => {
      engineTimer = setTimeout(() => {
        engineTimer = null;
        const s = get();
        if (s.client !== client || s.screen !== 'game' || s.busy || s.resolvingToEnd) return;
        const at = JSON.stringify(mapViewport());
        if (at !== before) { look(MAP_AT_REST_MS, at); return; }
        try { measureTurn('loadEngine', () => client.warm?.()); } catch (error) { console.warn('legatum: the turn could not be loaded ahead of the first order', error); }
      }, delay);
    };
    look(observerStepDelayMs(4, get().anim), null);
  };
  if (typeof window !== 'undefined') {
    window.addEventListener('pagehide', flushAutosave);
    document.addEventListener('visibilitychange', () => { if (document.hidden) flushAutosave(); });
  }

  /** Start this turn's battle search while the human plans (games with a Training AI only). */
  const startTraining = (resolvedView?: PlayerView) => {
    stopTraining();
    const client = get().client;
    const engine = client as unknown as Partial<TrainingEngine> | null;
    // Asking the engine reloads the whole save after a worker turn, so a view that names no searching seat settles it first.
    const players = resolvedView?.players;
    const noSearch = players?.length && !players.some((p) => p.search);
    if (noSearch || !client || client.kind !== 'wasm' || typeof engine?.trainingBegin !== 'function') {
      return;
    }
    const capMs = trainingCapMs();
    let progress: TrainingProgress | null;
    try {
      progress = engine.trainingBegin(capMs);
    } catch (e) {
      console.error('legatum: training search could not start; the AI plays without it this turn', e);
      progress = null;
    }
    if (!progress || progress.battles.length === 0) {
      if (get().training) set({ training: null });
      return;
    }
    const driver: TrainingDriver = new TrainingDriver(engine as TrainingEngine, progress, capMs, (p) => {
      const t = get().training;
      if (trainingDriver === driver && t) set({ training: { ...t, progress: p } });
    });
    trainingDriver = driver;
    trainingOwner = { client, turn: get().views?.[0]?.turn ?? progress.turn };
    set({ training: { progress, startedAt: driver.started, capMs, waiting: false } });
  };

  /** Restart a paused unfinished search for the retained client and turn (no-op if already applied or non-training). */
  const resumeTraining = () => {
    const s = get();
    if (s.screen !== 'game' || s.observer.active || !s.client || s.client.kind !== 'wasm') return;
    const view0 = s.views?.[0];
    if (!view0 || view0.finished) return;
    if (trainingDriver && trainingOwner?.client === s.client && trainingOwner.turn === view0.turn) return;
    if (pausedTraining && pausedTraining.client === s.client && pausedTraining.turn === view0.turn) {
      pausedTraining = null;
      startTraining();
    }
  };

  /** Whether a turn missed while disconnected opens the report: no story card replays it. */
  const hasTeamNews = (lines: ReportLine[], seatView: PlayerView) => {
    const team = seatView.players.filter((p) => p.team === seatView.team).map((p) => p.id);
    return lines.some((l) => l.weight > 0 && l.category !== 'movement' && l.players.some((p) => team.includes(p)));
  };

  /** Rebuild a report from already filtered events without replaying a turn or changing orders. */
  const snapshotReport = (
    result: TurnResult,
    events: TurnResult['events'],
    next: PlayerView,
    watching: boolean,
    before: PlayerView | null = null,
  ): TurnReport => {
    const lines = turnLines(events, before, next, watching);
    return {
      turn: result.turn,
      lines: [lines],
      events: [events],
      hash: result.hash,
      moments: [[]],
      alarms: [[]],
      released: [releasedGarrison(before, next)],
      hits: [hitsForTurn(events, before, next)],
    };
  };

  /** Rebuild `report` and `reportHistory` from cached observer snapshots for a given perspective and cursor. */
  const rebuildObserverReports = (
    history: ObserverSnapshot[],
    cursor: number,
    perspective: ObserverPerspective,
    view: PlayerView,
  ): { report: TurnReport | null; reportHistory: TurnReport[] } => {
    let reportHistory: TurnReport[] = [];
    const start = Math.max(1, cursor - REPORT_HISTORY + 1);
    for (let i = start; i <= cursor; i++) {
      const turnResult = history[i]?.turnResult;
      if (!turnResult) continue;
      reportHistory = pushReport(reportHistory, snapshotReport(turnResult, observerEventsFor(turnResult, perspective), view, true));
    }
    const report = cursor > 0 && reportHistory.length > 0 ? (reportHistory[reportHistory.length - 1] ?? null) : null;
    return { report, reportHistory };
  };

  /**
   * Everything a finished turn shows that comes from its two views and its events alone: report, cards and playback.
   * `submitted`: the orders the turn was resolved with, by seat (none on the retry without orders).
   * It changes nothing, so the frames before a turn is published can work it out early (`applyTurn`'s `early`).
   */
  const deriveTurn = (prev: PlayerView[], next: PlayerView[], result: TurnResult, submitted: Order[][] = get().orders) => {
    const { seat, observer: obs, spectator: spec, eliminationTurns: turnsOut, eliminationRanks: ranksOut, unitIntros: introsBefore } = get();
    const specFor = (i: number) => seatSpectator(spec, i, next.length);
    const isRemote = get().client?.kind === 'remote';
    const events = next.map((v, i) => {
      if (isRemote) return result.events;
      if (obs.active) return observerEventsFor(result, obs.perspective);
      const seatSpec = specFor(i);
      if (seatSpec?.unlocked) return observerEventsFor(result, seatSpec.perspective);
      return result.events_by_player?.[v.me] ?? [];
    });
    const seatView = next[seat];
    if (!seatView) return null;
    const readOnly = obs.active || isSeatEliminated(seatView, specFor(seat));
    const alarms = next.map((v, i) => (obs.active || isSeatEliminated(v, specFor(i))) ? [] : alarmsForTurn(events[i] ?? [], prev[i] ?? null, v, (submitted[i] ?? []).flatMap((o) => o.type === 'DeclareWar' ? [o.against] : [])));
    const lines = next.map((v, i) => {
      const trained = trainedThisTurn ? trainingReportLine(trainedThisTurn, v) : null;
      // A team two VP short of its target leads the report: it is the turn's biggest news.
      return [...(alarms[i] ?? []).filter((a) => a.kind === 'victoryNear').map((a) => a.line), ...turnLines(events[i] ?? [], prev[i] ?? null, v, obs.active || v.me !== seatPlayerId(v, specFor(i))), ...(trained ? [trained] : [])];
    });
    const seatEvents = events[seat] ?? [];
    const paths = movementPaths(seatEvents);
    // Who comes into sight or goes out of it walks the part that was seen.
    const crossings = crossingsOf(seatEvents, prev[seat] ?? null, seatView);
    for (const id of crossings.keys()) paths.delete(id);
    const steps = Math.max(0, ...[...paths.values(), ...[...crossings.values()].flatMap((c) => c.runs.map((r) => r.path))].map((p) => p.length - 1));
    // The pace of the map on the screen as the turn resolves. A player who changes maps meanwhile sees this turn out at it.
    const pace = useMapDisplay.getState().solid ? SOLID_PACE : FLAT_PACE;
    // Your team's fights play one engagement at a time (#2097); an observer's playback keeps one clock.
    const plan = buildCombatPlan(seatEvents, prev[seat] ?? null, seatView, { queue: !readOnly, pace });
    for (const b of plan?.queue?.beats ?? []) b.label = fightLabel(b.events, seatView.me, prev[seat] ?? null, seatView);
    const { duration, stepMs } = steps ? plainMoves(steps, pace) : { duration: 0 };
    const edge = !plan && crossings.size ? edgeWalks(crossings, (n) => stepMs ? n * stepMs : plainMoves(n, pace).duration, seatView) : undefined;
    const glide = Math.max(paths.size ? duration : 0, edge?.end ?? 0);
    const moments = readOnly ? null : buildMomentPlan(seatEvents, prev[seat] ?? null, seatView, movesEnd(plan, glide), plan ? (h) => captureTime(plan, h) : undefined, plan?.queue?.end);
    const board = playedBoard(seatEvents, prev[seat] ?? null, seatView, movesEnd(plan, glide), plan, moments);
    const eliminationTurns = { ...turnsOut };
    const eliminationRanks = { ...ranksOut };
    next.forEach((v, i) => {
      const seatSpec = specFor(i);
      const myId = seatPlayerId(v, seatSpec);
      if (isSeatEliminated(v, seatSpec) && !isSeatEliminated(prev[i] ?? v, seatSpec)) {
        eliminationTurns[myId] = result.turn;
        const tracks = buildTracks(v);
        const mine = tracks.find((t) => t.members.some((m) => m.id === myId));
        if (mine) {
          eliminationRanks[myId] = {
            rank: mine.rank,
            tied: tracks.some((t) => t.team !== mine.team && t.rank === mine.rank),
          };
        }
      }
    });
    const unitIntros = [...introsBefore];
    const report: TurnReport = { turn: result.turn, lines, events, hash: result.hash, moments: next.map((v, i) => (obs.active || isSeatEliminated(v, specFor(i))) ? [] : [...momentsForTurn(events[i] ?? [], v.me, prev[i] ?? null, v), ...unitIntroMoments(events[i] ?? [], prev[i] ?? null, v, unitIntros), ...namingMoments(events[i] ?? [], v)]),
      alarms,
      released: next.map((v, i) => releasedGarrison(prev[i] ?? null, v)),
      hits: next.map((v, i) => hitsForTurn(events[i] ?? [], prev[i] ?? null, v)) };
    /** Whether what it read still stands: the same turn for the same seat, player's or observer's eyes and history. */
    const current = (p: PlayerView[], n: PlayerView[]) => {
      const s = get();
      return p === prev && n === next && s.seat === seat && s.observer === obs && s.spectator === spec
        && s.eliminationTurns === turnsOut && s.eliminationRanks === ranksOut && s.unitIntros === introsBefore;
    };
    return { seat, obs, spec, isRemote, seatView, readOnly, seatEvents, paths, edge, plan, glide, duration, stepMs, moments, board, eliminationTurns, eliminationRanks, unitIntros, report, current };
  };

  /** New views after a resolution: report, slide animation, fresh orders. */
  const applyTurn = (prev: PlayerView[], next: PlayerView[], result: TurnResult, early: ReturnType<typeof deriveTurn> = null, submitted?: Order[][]) => {
    pendingPurchase = null;
    const turn = early?.current(prev, next) ? early : deriveTurn(prev, next, result, submitted);
    if (!turn) return;
    trainedThisTurn = null;
    const { seat, obs, spec, isRemote, seatView, readOnly, paths, edge, plan, glide, duration, stepMs, moments, board, eliminationTurns, eliminationRanks, unitIntros, report } = turn;
    const specFor = (i: number) => seatSpectator(spec, i, next.length);
    if (plan) warmAirArt(plan.shots.flatMap((s) => s.kind === 'bombs' ? [s.craft ?? 'Bomber'] : s.kind === 'drone' ? ['drone' as const] : []));
    const imposable = next.map((v, i) => newlyImposable(prev[i] ?? null, v));
    if (isRemote && remote) {
      const player = seatPlayerId(seatView, specFor(seat));
      onlineUnitIntros(remote.gameId, player, unitIntros);
      onlineImposable(remote.gameId, player, seatView.turn, imposable[seat]);
    }
    set({
      imposable,
      views: next,
      airHeld: settleHealing(get().airHeld, next, prev),
      unitIntros,
      unlockReopen: null,
      eraReopen: null,
      alarmSeen: [],
      alarmStep: {},
      holdReopen: null,
      reportFocus: undefined,
      heldReportRequest: undefined,
      eliminationTurns,
      eliminationRanks,
      ...emptySeats(next.length),
      ...mapToolFields({ kind: 'idle' }),
      report,
      reportHistory: pushReport(get().reportHistory, report),
      reportTurn: null,
      reportArrow: null,
      fights: plan?.queue ? { turn: result.turn, beats: plan.queue.beats } : null,
      pings: [],
      // A turn never opens the report (#4132): This Turn names what is urgent. Someone who only watches keeps their drawer as it was.
      reportOpen: readOnly && get().reportOpen,
      anim: !isTimelapseSpeed(obs) && (paths.size || edge || plan || moments)
        ? { start: performance.now(), duration: glide, ...(stepMs ? { stepMs } : {}), ...(edge ? { edge, pathsMs: duration } : {}), rate: obs.active ? observerAnimRate(obs.speed) : 1, paths, plan, moments, board, before: prev[seat] ?? null }
        : null,
      busy: null,
      // Order feedback describes the turn that just resolved; a new turn starts without it.
      error: null,
      lastHash: result.hash,
    });
    const client = get().client;
    if (!isTimelapseSpeed(obs)) {
      playTurnSounds(report, seat, seatView, prev[seat], () => {
        const s = get();
        return s.screen === 'game' && s.client === client && s.seat === seat && s.views === next;
      });
    }
    const sel = get().selection;
    if (sel?.kind === 'city' && !seatView.cities.some((c) => c.id === sel.id)) set({ selection: null });
    if (sel?.kind === 'unit' && !seatView.units.some((u) => u.id === sel.id)) set({ selection: null });
    if (sel?.kind === 'camp' && !hireSiteAt(seatView, campHex(seatView, sel.id))) set({ selection: null });
    if (sel?.kind === 'air' && !seatView.aircraft?.some((a) => a.id === sel.id)) set({ selection: null });
    if (obs.active) return;
    if (seatView.finished) stopResolving();
    else queueObserverTurn();
  };

  let remote: RemoteClient | null = null;
  let hostedIntroHistory: string[] | null = null;

  /** Disconnect the online session; keep its credential available for a manual rejoin. */
  const dropRemote = () => {
    hostedIntroHistory = null;
    if (!remote) return;
    remote.disconnect(true);
    remote = null;
    const net = get().net;
    if (net) set({ net: { ...net, mySeat: null, conn: 'closed', credentialRejected: false } });
  };
  let staging: StagingClient | null = null;
  let stagingAutoSeatArmed = false;
  let stagingAutoSeatInFlight = false;
  const stagingTriedAutoSeats = new Set<number>();
  const disarmAutoStagingSeat = () => {
    stagingAutoSeatArmed = false;
    stagingAutoSeatInFlight = false;
    stagingTriedAutoSeats.clear();
  };
  const tryAutoTakeStagingSeat = (state: StagingState | null) => {
    if (!staging || !state || !stagingAutoSeatArmed || stagingAutoSeatInFlight) return false;
    if (staging.socketPhase !== 'open' || staging.seatPhase !== 'watching') return false;
    if (get().net?.locked) {
      // Locked room: wait for the player to enter the private code and take a seat.
      disarmAutoStagingSeat();
      return false;
    }
    const seat = state.config.seats.findIndex((_, i) => canTakeSeat(state, i) && !stagingTriedAutoSeats.has(i));
    if (seat === -1) return false;
    stagingTriedAutoSeats.add(seat);
    stagingAutoSeatInFlight = true;
    const guestName = savedPlayerName()?.slice(0, 24).trim() || 'Player';
    if (staging.take(seat, guestName)) {
      set({ error: null, stagingSeat: staging.seat, stagingRoomId: staging.confirmedRoomId });
      return true;
    }
    stagingAutoSeatInFlight = false;
    return false;
  };

  /**
   * While a guest is cut off from a relayed game (the socket dropped or never opened), ask the room
   * whether it still exists. 404 means the game has ended: leave it. 503 means the host is away: say
   * so and keep waiting (the sockets reconnect by themselves). Nothing is retried forever on a 404.
   */
  let relayWatch: ReturnType<typeof setInterval> | null = null;
  const stopRelayWatch = () => {
    if (relayWatch) clearInterval(relayWatch);
    relayWatch = null;
  };
  const startRelayWatch = () => {
    stopRelayWatch();
    relayWatch = setInterval(async () => {
      const base = serverBase();
      if (!base) return stopRelayWatch();
      const s = get();
      const connected = s.stagingConnected || s.net?.conn === 'open';
      if (connected) {
        if (s.error === HOST_AWAY) set({ error: null });
        return;
      }
      let code = 0;
      try {
        code = (await fetch(`${base}/api/status`, { cache: 'no-store', signal: AbortSignal.timeout(4000) })).status;
      } catch {
        return; // our own connection is down; the sockets keep retrying
      }
      if (serverBase() !== base) return;
      if (code === 404) {
        endRelaySession();
        set({ client: null, views: null, screen: 'title', busy: null, error: 'This game has ended.' });
      } else if (code === 503) set({ error: HOST_AWAY });
      else if (get().error === HOST_AWAY) set({ error: null });
    }, 4000);
  };

  /** The host learns when guests cannot reach its game, and when a game history could not be kept. */
  const hostingEvents = () => ({
    tunnel: (state: string) => {
      const refusal = get().hostRefusal?.message ?? null;
      if (state === 'reconnecting') set({ error: refusal ?? HOST_OFFLINE });
      else if (state === 'open' && (get().error === HOST_OFFLINE || (refusal !== null && get().error === refusal))) {
        set({ error: null, hostRefusal: null });
      } else if (state === 'open' && refusal !== null) {
        set({ hostRefusal: null });
      } else if (get().error === HOST_OFFLINE) set({ error: null });
    },
    refused: (r: RelayRefusal) => {
      set({ error: r.message, hostRefusal: r });
    },
    /** The view on screen is still the turn that just resolved: the new one reaches the host's own UI after this. */
    turnTime: (turn: number) => {
      const activeSeconds = takeOnlineTurnSeconds();
      const s = get();
      const view = s.views?.[0];
      const workload = workloadFor(s);
      if (s.client?.kind !== 'remote' || view?.turn !== turn || !workload) return null;
      return { turn, endedAt: new Date().toISOString(), activeSeconds, era: view.players.find((p) => p.id === view.me)?.era ?? 1,
        sessionId: currentPlaySessionId(), workloadJson: JSON.stringify(workload.summary(view, s.orders[0] ?? [])) };
    },
    error: (message: string) => set({ error: message }),
  });

  /** The host's Live game feedback for the online game being shown. A guest has none. */
  const hostFeedbackState = () => {
    if (!hostingHere()) return {};
    if (liveFeedbackAccess() === false) clearHostedFeedbackConsent();
    const { on, consented, notes } = hostedFeedback();
    return { liveFeedbackEnabled: on, liveFeedbackConsented: consented, liveFeedback: notes };
  };
  /** Change Live game feedback; an online host's copy is also kept for the game record and a reload. */
  const setFeedback = (change: (s: State) => Partial<State>) => {
    set(change);
    const s = get();
    if (s.client?.kind === 'remote' && hostingHere()) keepHostedFeedback(s.liveFeedbackEnabled && s.liveFeedbackConsented, s.liveFeedback);
  };

  /** This tab hosts a game: close it for everyone and forget it. */
  const endHosting = () => {
    if (!hostingHere()) return;
    staging?.disconnect();
    staging = null;
    dropRemote();
    stopHosting();
    set({ net: null, staging: null, stagingSeat: null, stagingRoomId: null, stagingConnected: false, stagingClaiming: false, stagingLeaving: false });
  };

  /** A guest's room on the relay is over: forget it and go back to the app's own state. */
  const endRelaySession = () => {
    stopRelayWatch();
    if (!serverBase()) return;
    staging?.disconnect();
    staging = null;
    dropRemote();
    setServerBase('');
    rememberRoom(null);
    setJoinCode('');
    set({ net: null, staging: null, stagingSeat: null, stagingRoomId: null, stagingConnected: false, stagingClaiming: false, stagingLeaving: false, joinCodeText: '', joinCodeRejected: null, joinCodeLockout: null });
  };

  const connectRemote = (seat: Seat, name: string, token?: string) => {
    stopResolving();
    pauseTraining();
    clearObserverTimer();
    remote?.disconnect(false);
    const rc = new RemoteClient(seat, name);
    if (token) rc.token = token;
    // An explicit new/load can create unclaimed seats. An old game's saved credential
    // must not prevent their initial claim; reserved seats always keep requiring it.
    else if (get().net?.status.seats.find((s) => s.seat === seat)?.reserved === false) rc.token = null;
    remote = rc;
    const setNet = (p: Partial<NetState>) => {
      const net = get().net;
      if (net) set({ net: { ...net, ...p } });
    };
    setNet({ credentialRejected: false });
    // Once another session replaces this one (a local game, another seat, leaving), a late
    // message or a reconnect from this socket must change nothing.
    const live = () => remote === rc;
    // Its seat-bound state only applies while it's the game on screen.
    const active = () => live() && get().client === rc;
    // The current online protocol still waits for connected seats, including eliminated ones.
    // Keep this observer Ready while living humans (or the first connected observer) set the pace.
    const readyObserver = () => {
      const view = get().views?.[0];
      const spec = get().spectator;
      if (!active() || rc.state !== 'open' || !view || view.finished || !isSeatEliminated(view, spec) ||
        canResolveToEnd(view, get().net, spec) || get().ready[0]) return;
      stopResolving();
      rc.syncOrders([]);
      if (rc.setReady(true)) set({ orders: [[]], errors: [[]], ready: [true] });
    };
    let lastValidatedErrors: OrderError[] = [];
    rc.on({
      connection: (conn) => {
        if (!live()) return;
        if (conn !== 'open') pendingPurchase = null;
        if (conn !== 'open') stopResolving();
        // In a running game the reason moves into the banner that offers Rejoin; the Join screen keeps its notice.
        const over = conn === 'closed' && get().screen === 'game';
        setNet({ conn, closedReason: over ? get().error : null, ...(conn === 'open' ? { credentialRejected: false } : {}) });
        // The banner says it is reconnecting, so an offer to reconnect goes too.
        if (over || (conn !== 'open' && get().error === HOST_SILENT)) set({ error: null });
        if (conn === 'open') readyObserver();
      },
      // In online play this browser has exactly one local seat (index 0).
      seats: (seats, secondsLeft, pausedBy) => {
        if (!live()) return;
        const me = seats.find((x) => x.seat === rc.seat);
        if (me && active()) set({ ready: [me.ready] });
        setNet({ seats, turnSecondsLeft: secondsLeft ?? null, pausedBy: pausedBy ?? null });
        queueMicrotask(readyObserver);
      },
      // A teammate's ping: only this turn's, only from someone on this team.
      ping: (from, hex, turn) => {
        if (!active()) return;
        const view = get().views?.[0];
        if (!view || turn !== view.turn || view.players.find((p) => p.id === from)?.team !== view.team) return;
        // The host is another player's browser: a ping whose tile is not two whole numbers is dropped, not drawn.
        if (!Number.isSafeInteger(hex?.q) || !Number.isSafeInteger(hex?.r)) return;
        set({ pings: withPing(get().pings, { from, team: view.team, hex, turn, seq: ++pingSeq }) });
        if (from !== view.me) feel.teamPing(); // Your own ping is silent: you just clicked it.
      },
      validation: (errs, validatedOrders) => {
        if (!active()) return;
        const s = get();
        const seatOrders = s.orders[0] ?? [];
        const view = s.views?.[0];
        const submitted = view ? withAirHealing(view, seatOrders, s.airHeld[view.me]) : seatOrders;
        if (validatedOrders && JSON.stringify(validatedOrders) !== JSON.stringify(submitted)) return;
        if (uncheckedEdit?.orders === seatOrders && errs.some((e) => uncheckedEdit!.changed.includes(e.index))) workloadFor(s)?.refused();
        uncheckedEdit = null;
        const prevErrors = lastValidatedErrors.length ? lastValidatedErrors : (s.errors[0] ?? []);
        lastValidatedErrors = errs;
        const dropNotice = !!s.notice && s.notice.seat === 0 && s.notice.declaredWarTeam !== undefined
          && s.notice.after === seatOrders
          && !declaredWarTeams(seatOrders, errs).includes(s.notice.declaredWarTeam);
        const warError = dropNotice
          ? errs.find((e) => e.index < 0 || (seatOrders[e.index]?.type === 'DeclareWar' && (seatOrders[e.index] as { against: TeamId }).against === s.notice!.declaredWarTeam))
          : undefined;
        set({
          errors: [errs],
          error: warError ? warError.message : reconcileValidationError(s.error, prevErrors, errs),
          ...(dropNotice ? { notice: null } : {}),
        });
        if (dropNotice && warError) feel.invalid();
        if (get().screen === 'game' && pendingPurchase && validatedOrders && pendingPurchase.orders === JSON.stringify(get().orders[0])) {
          const pending = pendingPurchase;
          pendingPurchase = null;
          orderFeedback('purchase', errs, pending.changed);
        }
      },
      judged: (errors, orders, next, latest) => {
        if (!active()) return;
        hostAnswered(orders, errors, next, latest);
        if (!hostChecking(get()) && [HOST_SILENT, NOT_CHECKED].includes(get().error ?? '')) set({ error: null });
      },
      forecast: () => active() && set({ forecastTick: get().forecastTick + 1 }),
      error: (message, code) => {
        if (!live()) return;
        stopResolving();
        // A guest cannot reclaim a seat the host has taken back: they leave the game, as after a removal.
        const seatLost = code === 'invalid_seat_credential' && !get().net?.status.is_local;
        if (code === 'invalid_seat_credential') {
          setNet({ credentialRejected: true });
          // In the host's game the banner says so, beside Reclaim my seat; a notice would cover it.
          if (!seatLost && active()) { set({ error: null, busy: null }); return; }
          message = 'You no longer hold your seat.'; // Choose your seat says what to do next.
          set({ screen: 'join' });
        }
        if (code === 'join_code_needed' || code === 'wrong_join_code') setNet({ locked: true });
        if (code === 'wrong_join_code' || code === 'too_many_codes' || code === 'join_code_busy') {
          // The code box says so beside the typed code; no second notice above the seats.
          set({ joinCodeRejected: get().joinCodeText, joinCodeLockout: code === 'wrong_join_code' ? null : message, error: null, busy: null });
          return;
        }
        if (code === 'removed' || seatLost) {
          // The host took this player out, or the seat back: leave the game screen, keep the room, show why.
          if (remote === rc) dropRemote();
          set({ client: null, views: null, screen: 'join', error: message, busy: null });
          return;
        }
        set({ error: message, busy: null });
      },
      view: (view, turn, resetOrders, meta) => {
        if (!live()) return;
        lastValidatedErrors = [];
        // Joining or reconnecting (not open yet): the host's copy of the orders has lost whose they are.
        const rejoined = rc.state !== 'open';
        // A Ready that waits for the host ends its own wait.
        set({ ...(get().busy === CHECKING_ORDERS ? {} : { busy: null }), error: null });
        const next = [view];
        // Keep generated AirHeal orders out of the editable list, including on reconnect.
        const submitted = rc.pendingOrders();
        const orders = [submitted.filter((order) => order.type !== 'AirHeal')];
        const healing = submitted.flatMap((order) => order.type === 'AirHeal' ? [order.plane] : []);
        const restoredAir = healing.length ? { [view.me]: { turn: view.turn, planes: [], healing } } : {};
        const prev = get().views;
        const prevSpec = get().spectator;
        const seatPlayer = meta?.perspective == null
          ? view.me
          : (prevSpec.seatPlayer ?? get().net?.seats.find((s) => s.seat === rc.seat)?.player ?? view.me);
        const nextSpectator: SpectatorState = {
          unlocked: meta?.observer === true,
          watching: meta?.observer === true,
          perspective: meta?.observer ? (meta.perspective === null ? 'god' : meta.perspective) : 'god',
          seatPlayer,
        };
        // Run after RemoteClient has installed the view and completed its reconnect handshake.
        queueMicrotask(readyObserver);
        // The host can restore one report even after a reload. Only live turns run applyTurn.
        const restored = rejoined && resetOrders ? rc.lastTurn : null;
        const old = prev?.[0];
        // A fresh tab can recover the same report many times. Only an advance on this
        // seat proves a miss, and only adjacent views describe a single turn's changes.
        const missed = restored && old && get().client === rc && meta?.sameGame
          && get().net?.mySeat === rc.seat && old.me === view.me && old.turn < view.turn
          && !prevSpec.watching && !nextSpectator.watching
          && !isSeatEliminated(old, prevSpec) && !isSeatEliminated(view, nextSpectator);
        const before = missed && old.turn + 1 === view.turn ? old : null;
        const recovered = restored ? snapshotReport(restored, restored.events, view, nextSpectator.watching, before) : null;
        const imposable = [before ? newlyImposable(before, view) : onlineImposable(rc.gameId, seatPlayer, view.turn)];
        const reportState = recovered ? {
          report: recovered,
          reportHistory: [recovered],
          reportOpen: !!missed && hasTeamNews(recovered.lines[0] ?? [], view),
        } : {};
        // The host just ended the game: every seat goes to the report, even one that had put an earlier win away.
        const ended = !!view.ended_early && !prev?.[0]?.ended_early;
        if (!prev || get().client !== rc) {
          // First view after joining.
          const importedIntros = hostedIntroHistory ?? [];
          hostedIntroHistory = null;
          stopTraining();
          clearObserverTimer();
          setNet({ mySeat: rc.seat });
          const hex = capitalOrUnit(view);
          set({
            ...resetSessionUi(),
            ...reportState,
            imposable,
            ...hostFeedbackState(),
            airHeld: restoredAir,
            client: rc,
            humans: [seatPlayer],
            observer: INACTIVE_OBSERVER,
            spectator: nextSpectator,
            views: next,
            unitIntros: baselineUnitIntros(next, [...onlineUnitIntros(rc.gameId, seatPlayer), ...importedIntros]),
            seat: 0,
            screen: 'game',
            // Joining a game on its first turn is a beginning too; a later turn is a return to a game under way.
            introSeats: view.turn === 1 && introEnabled() && !orders[0]?.length ? [0] : [],
            ...emptySeats(1),
            orders,
            missionStops: [onlineStops(rc.gameId, view.me, view.turn, orders[0]!)],
            busy: null,
            error: null,
            focus: hex ? { hex, seq: ++focusSeq } : null,
          });
          onlineUnitIntros(rc.gameId, seatPlayer, get().unitIntros);
          // A reload rejoins in the middle of a turn, and cannot be told from joining a new game.
          workloadFor(get())?.markPartial();
          if (!hostingHere()) takeOnlineTurnSeconds();
          if (!isSeatEliminated(view, nextSpectator)) {
            const first = nextUnitNeedingOrders(view, orders[0] ?? [], null, get().airHeld[view.me]);
            if (first) get().select({ kind: first.kind, id: first.id }, true);
          }
          return;
        }
        if (turn) {
          set({ spectator: nextSpectator });
          applyTurn(prev, next, turn);
          if (!hostingHere()) takeOnlineTurnSeconds();
          if (!view.finished && !isSeatEliminated(view, nextSpectator)) syncAirPosture(view);
        } else if (resetOrders) {
          stopResolving();
          // A reconnect can skip the turn report, or return a different game at the same turn.
          const unitIntros = baselineUnitIntros(next, onlineUnitIntros(rc.gameId, seatPlayer));
          onlineUnitIntros(rc.gameId, seatPlayer, unitIntros);
          set({
            ...resetSessionUi(),
            ...reportState,
            imposable,
            ...hostFeedbackState(),
            airHeld: restoredAir,
            unitIntros,
            spectator: nextSpectator,
            views: next,
            introSeats: view.turn === 1 && introEnabled() && !orders[0]?.length ? [0] : [],
            ...emptySeats(1),
            orders,
            missionStops: [onlineStops(rc.gameId, view.me, view.turn, orders[0]!)],
            busy: null,
            ...(ended ? { reportOpen: false, outcomeStage: 'report' as const } : {}),
          });
          workloadFor(get())?.markPartial();
          if (!hostingHere()) takeOnlineTurnSeconds();
        } else {
          // Before the new view shows, so what listens to the store finds the counts with it.
          if (prev[0]) continueWorkload(prev[0], view);
          // Same game and turn (a teammate's diplomacy or an observer perspective switch): keep
          // the host's last verdict on these orders, and leave Ready to the seats snapshot.
          const switchedEmpire = nextSpectator.unlocked
            && nextSpectator.perspective !== 'god'
            && nextSpectator.perspective !== prevSpec.perspective;
          const hex = switchedEmpire ? capitalOrUnit(view) : null;
          // A same-turn reconnect can replace our Fighter orders. Bomber rests stay local.
          const airHeld = get().airHeld;
          const hold = airHeld[view.me];
          const localRests = hold?.healing?.filter((id) => view.aircraft?.some((a) => a.id === id && !isFighter(a.kind))) ?? [];
          // The same list, when it says the same: an Undo and the move-on after an order look for it.
          const same = !rejoined && JSON.stringify(get().orders) === JSON.stringify(orders);
          set({
            ...(rejoined ? { airHeld: { ...airHeld, [view.me]: {
              ...hold, turn: hold?.turn ?? view.turn,
              planes: (hold?.planes ?? []).filter((id) => !healing.includes(id)),
              asleep: hold?.asleep?.filter((id) => !healing.includes(id)),
              healing: [...new Set([...localRests, ...healing])],
            } } } : {}),
            spectator: nextSpectator,
            // What one seat saw of the turn does not play on in another's view.
            ...((nextSpectator.perspective !== prevSpec.perspective || nextSpectator.watching !== prevSpec.watching) && { anim: null }),
            views: next,
            ...(same ? {} : { orders, missionStops: [liveStops(get().missionStops[0] ?? [], orders[0]!)] }),
            errors: [rc.validate(seatPlayer, submitted)],
            ...(hex ? { focus: { hex, seq: ++focusSeq } } : {}),
            ...(ended ? { ...resetTransientOverlays(), ...emptySeats(1), outcomeDismissed: false, outcomeStage: 'report' as const } : {}),
          });
        }
      },
    });
    rc.connect();
  };

  const resolveTurn = (withoutOrders = false) => {
    const { client, orders, views, humans, busy } = get();
    if (!client || !views || busy) return;
    const endedAt = new Date().toISOString();
    const activeSeconds = currentActivePlaySeconds();
    const workload = workloadFor(get());
    stopPlanningAhead();
    flushAutosave();
    const seq = ++turnSeq;
    set({ busy: 'Resolving turn…' });
    // Training mode: the AI's searched orders must be in before the turn resolves. The search
    // has run while he planned; the progress card covers whatever is left (at most the cap).
    const driver = trainingDriver && trainingOwner?.client === client && trainingOwner.turn === views[0]?.turn
      ? trainingDriver
      : null;
    if (driver && !driver.done) {
      const t = get().training;
      if (t) set({ training: { ...t, waiting: true } });
      void driver.finish().then(() => {
        if (trainingDriver !== driver || seq !== turnSeq || get().client !== client) return;
        trainedThisTurn = driver.result?.progress ?? null;
        setTimeout(resolveNow, 30);
      });
      return;
    }
    trainedThisTurn = driver?.result?.progress ?? null;
    if (!driver && !get().spectator.unlocked && !get().spectator.watching && client.usesWorker && typeof client.endTurnAsync === 'function') {
      void resolveInWorker();
      return;
    }
    // Let the overlay paint before the (synchronous) resolution.
    setTimeout(resolveNow, 30);

    function handleTurnFailure(e: unknown, withoutOrders: boolean) {
      if (!client || !views) return;
      stopResolving();
      let recovered = false;
      if (lastGood) {
        try {
          client.load(lastGood);
          recovered = true;
        } catch {
          // fall through to the error below
        }
      }
      console.error('legatum: end turn failed', e);
      if (recovered) { startTraining(); startPlanningAhead(); }
      // The engine is deterministic: the same orders from the same state fail the same way. The second
      // failure on one turn offers a way out instead of the same message again.
      const key = `${views[0]?.turn ?? 0}:${lastGood ?? ''}`;
      const count = failedTurn?.key === key ? failedTurn.count + 1 : 1;
      failedTurn = { key, count };
      if (count >= 2 && recovered) {
        set({ busy: null, ready: humans.map(() => false), error: null, turnFailure: { cleared: withoutOrders } });
        return;
      }
      set({
        busy: null,
        ready: humans.map(() => false),
        error: `The turn could not be resolved (${String(e)}).${recovered ? ' The game was restored to the start of this turn; your orders are kept.' : ''}`,
      });
    }

    function scheduleEndTurnPerf(resolvedTurn: number, wasmMs: number, ioMs: number, commitStart: number | null, syncCommitMs: number) {
      finalizePendingEndTurnPerf(true);
      const gen = perfGameGeneration;
      pendingEndTurnPerf = {
        generation: gen,
        turn: resolvedTurn,
        wasmMs,
        ioMs,
        commitStart,
        syncCommitMs,
        frameId: null,
      };
      if (typeof requestAnimationFrame === 'function' && typeof document !== 'undefined' && !document.hidden) {
        pendingEndTurnPerf.frameId = requestAnimationFrame(() => {
          if (!pendingEndTurnPerf || pendingEndTurnPerf.generation !== gen) return;
          pendingEndTurnPerf.frameId = null;
          finalizePendingEndTurnPerf(false);
        });
      } else {
        finalizePendingEndTurnPerf(true);
      }
    }

    async function resolveInWorker() {
      const view0 = views?.[0];
      if (!client || !views || !view0 || seq !== turnSeq || get().client !== client) return;
      if (get().screen !== 'game') { set({ busy: null }); return; }
      const submitted = humans.map((_, i) => { const v = views[i]; return !v || isEliminated(v) || withoutOrders ? [] : withAirHealing(v, orders[i] ?? [], get().airHeld[v.me]); });
      const map = mapViewport();
      const era = view0.players.find((player) => player.id === view0.me)?.era ?? 1;
      const continued = !!view0.continued_after_victory;
      const checkpoint = !continued && isHistoryCheckpoint(view0.turn);
      let early: ReturnType<typeof deriveTurn> = null;
      const opts: EndTurnAsyncOptions = {
        viewsFor: humans,
        prepare: [
          (result, next) => { early = deriveTurn(views, next, result, submitted); },
          (_, next) => { const { seat } = get(); if (next[seat] && views[seat]) prepareTurnView(next[seat], views[seat]); },
        ],
        turnTime: !continued && client.recordTurnTime ? { turn: view0.turn, endedAt, activeSeconds, era, sessionId: currentPlaySessionId(),
          workloadJson: JSON.stringify(workload?.summary(view0, submitted[0] ?? [])) } : undefined,
        frameTime: !continued && client.recordFrameTime ? takeTurnFrameTime(view0.turn, {
          units: view0.units.length,
          cities: view0.cities.length,
          zoom: map?.zoom ?? 0,
          canvasPixels: map ? map.w * map.h * (globalThis.devicePixelRatio || 1) ** 2 : 0,
        }) : undefined,
        includeArchive: checkpoint,
        includePublicArchive: checkpoint,
      };
      const resolvedTurn = view0.turn;
      const tWasm0 = perfNow();
      try {
        const asyncRes = await client.endTurnAsync!(Object.fromEntries(humans.map((p, i) => [p, submitted[i] ?? []])), opts);
        const tWasm1 = perfNow();
        const wasmMs = tWasm0 !== null && tWasm1 !== null ? tWasm1 - tWasm0 : 0;
        if (seq !== turnSeq || get().client !== client) return;
        if (get().screen !== 'game') { set({ busy: null }); return; }
        failedTurn = null;
        if (get().turnFailure) set({ turnFailure: null });
        if (asyncRes.result.training_lines?.length) {
          writeTrainingLog(asyncRes.result.training_lines);
        }
        resetActivePlayTurn();
        if (asyncRes.save !== null) remember(client, asyncRes.save);
        else if (asyncRes.saveError) console.warn('legatum: turn save serialization failed; turn resolved without updated recovery snapshot', asyncRes.saveError);
        const tCommit0 = perfNow();
        measureTurn('applyTurn', () => applyTurn(views, asyncRes.views, asyncRes.result, early, submitted));
        const tCommitSync = perfNow();
        const syncCommitMs = tCommit0 !== null && tCommitSync !== null ? tCommitSync - tCommit0 : 0;
        scheduleEndTurnPerf(resolvedTurn, wasmMs, 0, tCommit0, syncCommitMs);
        queueAutosave(client);
        queueEngineLoad(client);
        startTraining(asyncRes.views[0]);
        startPlanningAhead();
      } catch (e) {
        if (isWorkerCancelledError(e) || seq !== turnSeq || get().client !== client) return;
        handleTurnFailure(e, withoutOrders);
      }
    }

    function resolveNow() {
      const view0 = views?.[0];
      if (!client || !views || !view0 || seq !== turnSeq || get().client !== client) return;
      if (get().screen !== 'game') { set({ busy: null }); return; }
      let result: TurnResult;
      const spec = get().spectator;
      const specFor = (i: number) => seatSpectator(spec, i, views.length);
      const submitted = humans.map((_, i) => { const v = views[i]; return !v || isSeatEliminated(v, specFor(i)) || withoutOrders ? [] : withAirHealing(v, orders[i] ?? [], get().airHeld[v.me]); });
      const resolvedTurn = view0.turn;
      const tWasm0 = perfNow();
      try {
        result = measureTurn('endTurn', () => client.endTurn(Object.fromEntries(humans.map((p, i) => [p, submitted[i] ?? []]))));
      } catch (e) {
        handleTurnFailure(e, withoutOrders);
        return;
      }
      const tWasm1 = perfNow();
      const wasmMs = tWasm0 !== null && tWasm1 !== null ? tWasm1 - tWasm0 : 0;
      failedTurn = null;
      if (get().turnFailure) set({ turnFailure: null });
      if (result.training_lines?.length) {
        writeTrainingLog(result.training_lines);
      }
      if (!view0.continued_after_victory && client.recordTurnTime) {
        try {
          const era = view0.players.find((player) => player.id === view0.me)?.era ?? 1;
          client.recordTurnTime(view0.turn, endedAt, activeSeconds, era, currentPlaySessionId(), JSON.stringify(workload?.summary(view0, submitted[0] ?? [])));
        } catch (e) {
          console.error('legatum: turn play time was not recorded', e);
        }
      }
      if (!view0.continued_after_victory && client.recordFrameTime) {
        try {
          const map = mapViewport();
          client.recordFrameTime(takeTurnFrameTime(view0.turn, { units: view0.units.length, cities: view0.cities.length,
            zoom: map?.zoom ?? 0, canvasPixels: map ? map.w * map.h * (globalThis.devicePixelRatio || 1) ** 2 : 0 }));
        } catch (e) {
          console.error('legatum: turn frame times were not recorded', e);
        }
      }
      resetActivePlayTurn();
      const tIo0 = perfNow();
      let nextSpec = spec;
      const human0 = humans[0];
      const nextViews = measureTurn('readViews', () => {
        if (humans.length === 1 && human0 !== undefined) {
          if (spec.unlocked) {
            return [spec.perspective === 'god'
              ? (client.observerViewFor?.(human0) ?? client.observerView?.() ?? client.view(human0))
              : client.view(spec.perspective)];
          }
          const raw = client.view(human0);
          if (spec.watching && isTeamEliminated(raw, spec)) {
            nextSpec = { unlocked: true, watching: true, perspective: 'god', seatPlayer: human0 };
            return [client.observerViewFor?.(human0) ?? client.observerView?.() ?? raw];
          }
          return [raw];
        }
        return readViews(client, humans);
      });
      if (nextSpec !== spec) set({ spectator: nextSpec });
      const tIo1 = perfNow();
      const ioMs = tIo0 !== null && tIo1 !== null ? tIo1 - tIo0 : 0;
      const tCommit0 = perfNow();
      measureTurn('applyTurn', () => applyTurn(views, nextViews, result, null, submitted));
      const tCommitSync = perfNow();
      const syncCommitMs = tCommit0 !== null && tCommitSync !== null ? tCommitSync - tCommit0 : 0;
      scheduleEndTurnPerf(resolvedTurn, wasmMs, ioMs, tCommit0, syncCommitMs);
      queueAutosave(client);
      startTraining();
      startPlanningAhead();
    }
  };

  return {
    screen: 'title',
    setupMode: 'solo',
    titleMenu: null,
    client: null,
    sessionResets: 0,
    humans: [],
    observer: INACTIVE_OBSERVER,
    views: null,
    seat: 0,
    ...emptySeats(0),
    selection: null,
    mode: 'normal',
    unlockReopen: null,
      eraReopen: null,
    unlockReopenSeq: 0,
    imposable: [],
    hostVerdict: null,
    warCancelled: null,
    report: null,
    reportHistory: [],
    reportTurn: null,
    reportArrow: null,
    pings: [],
    pingMode: false,
    pinMode: false,
    reportOpen: false,
    alarmSeen: [],
    alarmStep: {},
    siegeSeen: {},
    forgeAsked: {},
    holdReopen: null,
    techOpen: false,
    techFocus: null,
    marketDraft: null,
    territory: { open: false, claimHover: false },
    improve: { hover: null, pick: null },
    place: null,
    air: { plane: null, what: null, hover: null },
    airHeld: {},
    diplomacyTeam: null,
    diplomacyTakeover: null,
    outcomeDismissed: false, outcomeStage: 'reveal',
    defeatDismissed: [],
    eliminationTurns: {},
    eliminationRanks: {},
    spectator: INACTIVE_SPECTATOR,
    resolvingToEnd: false,
    vpExpanded: false,
    goalDialog: null,
    goalDialogUnit: null,
    freeTechsOpen: false,
    freeTechsPrompted: {},
    promotionModalOpen: false,
    promotionModalDismissed: {},
    anim: null,
    fights: null,
    focus: null,
    busy: null,
    training: null,
    liveFeedbackEnabled: false,
    liveFeedbackConsented: false,
    liveFeedback: [],
    setLiveFeedbackEnabled: (enabled) => setFeedback(() => ({
      liveFeedbackEnabled: enabled && liveFeedbackAccess() === true, liveFeedbackConsented: false,
    })),
    setLiveFeedbackConsented: (consented) => setFeedback(() => ({ liveFeedbackConsented: consented })),
    addLiveFeedback: (entry) => setFeedback((s) => ({ liveFeedback: [...s.liveFeedback, entry].slice(-MAX_LIVE_FEEDBACK) })),
    deleteLastLiveFeedback: () => setFeedback((s) => (s.liveFeedback.length ? { liveFeedback: s.liveFeedback.slice(0, -1) } : s)),
    error: null,
    lastHash: null,
    net: null,
    online: null,
    hostRefusal: null,
    staging: null,
    stagingSeat: null,
    stagingRoomId: null,
    stagingConnected: false,
    stagingClaiming: false,
    stagingLeaving: false,
    booted: false,
    forecastTick: 0,
    autosaveNotice: false,
    rewinds: [],
    unitIntros: [],
    introSeats: [],
    meetingPeople: null,

    goto: (screen) => {
      if (screen !== 'game') {
        const s = get();
        const unwindingTurn = Boolean(s.training?.waiting) || s.busy === 'Resolving turn…';
        if (unwindingTurn) {
          turnSeq++;
          s.client?.cancelPending?.('Left game screen');
        }
        stopResolving();
        stopObserverPlayback();
        pauseTraining();
        if (unwindingTurn) set({ busy: null, ready: s.humans.map(() => false) });
      }
      if (screen === 'title') {
        endHosting();
        endRelaySession();
      }
      set({ screen, ...(screen !== 'game' ? { introSeats: [] } : {}) });
      if (screen === 'game') resumeTraining();
    },
    openMultiplayer: (titleMenu) => {
      set({ titleMenu });
      get().goto('title');
    },
    openSetup: (setupMode) => set({ screen: 'setup', setupMode, error: null }),

    boot: async () => {
      if (get().booted) return;
      const onlineInfo = await online().info().catch(() => null);
      // A reload of a tab that hosts a game resumes it, in the same room when the relay still has it.
      const resume = hostingRecord();
      let resumed = false;
      if (resume && onlineInfo?.relay) {
        try {
          await startHosting(onlineInfo.relay, resume.announce, resume, hostingEvents());
          resumed = true;
        } catch {
          stopHosting();
        }
      } else if (resume) stopHosting();
      // A reloaded guest tab goes back to the room it joined, if the game is still there.
      const room = resumed ? null : rememberedRoom();
      if (room) setServerBase(room);
      const status = resumed || room ? await fetchStatus(undefined, undefined, 6000) : null;
      if (room && !status) {
        setServerBase('');
        rememberRoom(null);
      } else if (room) startRelayWatch();
      set({ booted: true, online: onlineInfo, net: status ? { status, mySeat: null, seats: status.seats, conn: 'closed' } : null });
      // The host goes back to its game room (unless the remembered seat below resumes the game).
      const arrival = !!status?.is_local;
      // A reloaded tab proves ownership with its session credential, even if status still
      // sees the old socket. Never bootstrap a released/replaced seat automatically.
      const remembered = rememberedSeatFor(serverBase());
      if (remembered?.autoJoin === false) {
        if (arrival) set({ screen: 'setup', setupMode: 'host' });
        return;
      }
      if (remembered?.roomId && remembered.token && status) {
        const host = remembered.seat === 0 && status.is_local;
        set(host ? { screen: 'setup', setupMode: 'host' } : { screen: 'staging' });
        get().enterStaging(host);
        return;
      }
      const seat = remembered && status?.has_game ? status.seats.find((x) => x.seat === remembered.seat) : undefined;
      if (remembered?.token && seat && seat.reserved !== false) get().joinSeat(remembered.seat, remembered.name);
      else if (remembered && seat) set({ screen: arrival ? 'setup' : 'join', ...(arrival ? { setupMode: 'host' as const } : {}) });
      else if (arrival) set({ screen: 'setup', setupMode: 'host' });
    },

    joinOnline: async (relay, room, locked = false) => {
      setJoinCode('');
      set({ joinCodeText: '', joinCodeRejected: null, joinCodeLockout: null });
      const previous = serverBase();
      setServerBase(roomBase(relay, room));
      const status = await fetchStatus(undefined, undefined, 6000);
      if (!status) {
        // Tell a room that is gone (404) from a host that is away (503) or an unreachable relay.
        let code = 0;
        try {
          code = (await fetch(`${serverBase()}/api/status`, { cache: 'no-store', signal: AbortSignal.timeout(4000) })).status;
        } catch {
          // offline
        }
        setServerBase(previous);
        return code === 404 ? 'This game has ended.' : code === 503 ? HOST_AWAY : 'Could not reach that game. Try again.';
      }
      startRelayWatch();
      rememberRoom(serverBase());
      set({ error: null, net: { status, mySeat: null, seats: status.seats, conn: 'closed', locked }, screen: status.staging ? 'staging' : 'join' });

      return null;
    },

    refreshStatus: async () => {
      const status = await fetchStatus();
      const net = get().net;
      if (status) set({ net: { ...net, mySeat: net?.mySeat ?? null, conn: net?.conn ?? 'closed', status, seats: status.seats } });
      return status;
    },

    joinCodeText: '',
    joinCodeRejected: null,
    joinCodeLockout: null,
    setJoinCodeText: (text) => {
      setJoinCode(text);
      set({ joinCodeText: text });
    },

    hostOnline: async (name, code) => {
      hostedIntroHistory = null;
      const relay = get().online?.relay;
      if (!relay) return 'This version has no online play.';
      const info = get().online!;
      set({ error: null, hostRefusal: null });
      endRelaySession();
      try {
        await startHosting(relay, { name, build: info.build, rules_version: info.rules_version, protocol: info.protocol, locked: !!code }, null, hostingEvents(), null, code ?? null);
      } catch (e) {
        if (e instanceof RelayRefusal) set({ hostRefusal: e });
        return e instanceof RelayRefusal ? e.message : 'Could not open your game. Check your internet connection and try again.';
      }
      rememberSeat(null);
      const status = await fetchStatus();
      if (!status) {
        stopHosting();
        return 'Could not open your game. Try again.';
      }
      set({ net: { status, mySeat: null, seats: status.seats, conn: 'closed' }, screen: 'setup', setupMode: 'host' });
      return null;
    },

    hostOnlineFromSave: async (name, save, code) => {
      const info = get().online;
      if (!info?.relay) return 'This version has no online play.';
      if (save.client !== 'wasm' || typeof save.game !== 'string') return 'This save cannot be hosted. Choose another file, or host a new game.';
      try {
        checkSaveText(save.game);
        if (!saveHasCurrentRules(save.game)) return olderRulesMessage(save.playtest);
      } catch (e) {
        return loadErrorMessage(e, save.playtest);
      }
      set({ error: null, hostRefusal: null });
      endRelaySession();
      try {
        await startHosting(info.relay, { name, build: info.build, rules_version: info.rules_version, protocol: info.protocol, locked: !!code }, null, hostingEvents(), save.game, code ?? null);
      } catch (e) {
        if (e instanceof RelayRefusal) set({ hostRefusal: e });
        const message = e instanceof Error ? e.message : String(e);
        return /cannot resume/i.test(message) ? DAMAGED_SAVE_MESSAGE : e instanceof RelayRefusal ? e.message : 'Could not open your game. Check your internet connection and try again.';
      }
      rememberSeat(null);
      const status = await fetchStatus();
      if (!status) {
        stopHosting();
        return 'Could not open your game. Try again.';
      }
      hostedIntroHistory = baselineUnitIntros([], save.unitIntros);
      // Seats keep their saved names and are open for guests. The host takes seat 0 for itself, as in a new game.
      set({ net: { status, mySeat: null, seats: status.seats, conn: 'closed' } });
      if (status.has_game) get().joinSeat(0, status.seats[0]?.name || name);
      else set({ screen: 'setup', setupMode: 'host' });
      return null;
    },

    hostNewGame: async (setup) => {
      set({ busy: 'Surveying the map…', error: null });
      try {
        const status = await hostGame(setup);
        set({ busy: null, net: { status, mySeat: null, seats: status.seats, conn: 'closed' } });
        get().joinSeat(0, setup.players[0]?.name || 'Host');
      } catch (e) {
        console.warn('host game', e);
        set({ busy: null, error: 'Could not start the game. Try again.' });
      }
    },

    joinSeat: (seat, name) => {
      set({ busy: 'Joining…', error: null });
      connectRemote(seat, name);
    },

    releaseOnlineSeat: (seat) => {
      const net = get().net;
      const target = net?.seats.find((s) => s.seat === seat);
      if (!net?.status.is_local || seat === net.mySeat || !target || target.connected || target.reserved === false) return;
      set({ error: null });
      if (!remote?.releaseSeat(seat)) set({ error: connectionFirst('open') });
    },

    removeOnlinePlayer: (seat) => {
      const net = get().net;
      const target = net?.seats.find((s) => s.seat === seat);
      // A connected guest, or an open seat no guest has taken (it would hold up the turn).
      if (!net?.status.is_local || seat === net.mySeat || !target || !(target.connected || target.reserved === false)) return;
      set({ error: null });
      if (!remote?.removeSeat(seat)) set({ error: connectionFirst('open') });
    },

    rejoinOnline: () => {
      set({ error: null });
      remote?.rejoin();
    },

    reclaimOnlineSeat: () => {
      const net = get().net;
      if (!net?.status.is_local || !net.credentialRejected || !remote || get().busy) return;
      set({ busy: 'Reclaiming…', error: null });
      remote.reclaimSeat();
    },

    leaveOnline: () => {
      turnSeq++;
      stopPlanningAhead();
      stopResolving();
      stopTraining();
      clearObserverTimer();
      observerStepping = false;
      dropRemote();
      endHosting();
      endRelaySession();
      get().client?.dispose?.();

      set({
        ...resetSessionUi(),
        ...emptySeats(0),
        client: null,
        humans: [],
        observer: INACTIVE_OBSERVER,
        spectator: INACTIVE_SPECTATOR,
        views: null,
        screen: 'title',
        busy: null,
      });
    },

    openGameReport: () => set({
      ...resetTransientOverlays(),
      outcomeDismissed: false,
      outcomeStage: 'report',
    }),

    continueAfterVictory: () => {
      const { client, views, humans, observer } = get();
      if (client instanceof RemoteClient) {
        // Online: only the host may continue; its fresh view (and every guest's) arrives from the game.
        if (!views || !hostingHere()) return;
        if (!client.continueGame()) set({ error: connectionFirst('open') });
        else set({ outcomeDismissed: true, error: null });
        return;
      }
      if (!client || !views || observer.active || client.kind !== 'wasm' || humans.length !== 1) return;
      if (typeof client.continueAfterVictory !== 'function') return;
      try {
        client.continueAfterVictory();
        const nextViews = readViews(client, humans);
        set({
          views: nextViews,
          outcomeDismissed: true,
          lastHash: client.hash?.() ?? null,
          error: null,
        });
        try { remember(client, client.save()); } catch { /* non-fatal */ }
        queueAutosave(client);
        startPlanningAhead();
      } catch (e) {
        set({ error: String(e) });
      }
    },

    endGame: () => {
      const { client, views, humans, observer, busy } = get();
      if (client instanceof RemoteClient) {
        // Online: only the host may end it; its finished view (and every guest's) arrives from the game.
        if (views && hostingHere() && !client.endGame()) set({ error: connectionFirst('open') });
        return;
      }
      if (!client?.endEarly || !views || observer.active || busy || views[0]?.finished) return;
      stopPlanningAhead();
      stopTraining();
      try {
        client.endEarly();
        set({
          ...resetTransientOverlays(),
          ...emptySeats(humans.length),
          views: readViews(client, humans),
          outcomeDismissed: false,
          outcomeStage: 'report',
          lastHash: client.hash?.() ?? null,
          error: null,
        });
        try { remember(client, client.save()); } catch { /* non-fatal */ }
        queueAutosave(client);
      } catch (e) {
        set({ error: String(e) });
      }
    },

    exitToTitle: () => {
      turnSeq++;
      stopPlanningAhead();
      stopResolving();
      // A join owns a socket before its first view installs the remote client.
      if (remote || get().client?.kind === 'remote') get().leaveOnline();
      else {
        const s = get();
        if (s.busy || observerStepping) {
          s.client?.cancelPending?.('Exited to title');
          observerStepping = false;
          if (s.busy) set({ busy: null, ready: s.humans.map(() => false) });
        }
        get().goto('title');
      }
    },

    enterStaging: (host = false) => {
      if (staging) return;
      disarmAutoStagingSeat();
      staging = new StagingClient({
        connection: (connected) => set((s) => ({
          stagingConnected: connected,
          stagingRoomId: connected ? s.stagingRoomId : null,
        })),
        claiming: (claiming) => set({ stagingClaiming: claiming, stagingSeat: staging?.seat ?? null }),
        leaving: (leaving) => set({ stagingLeaving: leaving }),
        left: () => {
          disarmAutoStagingSeat();
          set({ stagingSeat: null, stagingRoomId: null, stagingClaiming: false, error: null });
        },
        taken: (seat, roomId) => {
          disarmAutoStagingSeat();
          set({ stagingSeat: seat, stagingRoomId: roomId, stagingClaiming: false, error: null });
        },
        state: (state) => {
          set((s) => ({
            staging: state, stagingSeat: staging?.seat ?? null, stagingRoomId: staging?.confirmedRoomId ?? null,
            net: s.net ? { ...s.net, status: { ...s.net.status, staging: state } } : null,
          }));
          tryAutoTakeStagingSeat(state);
        },
        started: (seat, _gameId, token) => {
          const name = staging?.name ?? `Player ${seat + 1}`;
          staging = null;
          disarmAutoStagingSeat();
          set({ staging: null, stagingSeat: null, stagingRoomId: null, stagingClaiming: false, busy: 'Joining…' });
          connectRemote(seat, name, token);
        },
        seatLost: (message) => {
          disarmAutoStagingSeat();
          set({ stagingSeat: null, stagingRoomId: null, stagingClaiming: false, error: message });
        },
        closed: () => {
          disarmAutoStagingSeat();
          set((s) => ({
            staging: null, stagingSeat: null, stagingRoomId: null, stagingClaiming: false, error: 'The host closed the game room.',
            net: s.net ? { ...s.net, status: { ...s.net.status, staging: null } } : null,
          }));
        },
        error: (message, code) => {
          const wasAutoTake = stagingAutoSeatInFlight;
          stagingAutoSeatInFlight = false;
          if (wasAutoTake && (code === 'seat_occupied' || code === 'not_open' || code === 'seat_reserved')) {
            set({ stagingSeat: staging?.seat ?? null, stagingRoomId: staging?.confirmedRoomId ?? null });
            if (tryAutoTakeStagingSeat(get().staging)) return;
          } else {
            disarmAutoStagingSeat();
          }
          set((s) => ({
            // A wrong code is shown in the code box, not as a second notice.
            // Likewise, an automatic claim discovering a locked room (e.g. invite link) reveals the code box cleanly.
            ...(code === 'wrong_join_code' || code === 'too_many_codes' || code === 'join_code_busy'
              ? { joinCodeRejected: s.joinCodeText, joinCodeLockout: code === 'wrong_join_code' ? null : message, error: null }
              : wasAutoTake && code === 'join_code_needed'
                ? { error: null }
                : { error: message }),
            stagingSeat: staging?.seat ?? null,
            stagingRoomId: staging?.confirmedRoomId ?? null,
            net: s.net && (code === 'join_code_needed' || code === 'wrong_join_code') ? { ...s.net, locked: true } : s.net,
          }));
        },
      }, undefined, undefined, host);
      stagingAutoSeatArmed = !host && staging.seatPhase === 'watching';
      if (staging.seatPhase === 'claiming') set({ stagingSeat: staging.seat, stagingRoomId: null, stagingClaiming: true });
      staging.connect();
    },

    exitStaging: (leaveSeat = false) => {
      disarmAutoStagingSeat();
      if (leaveSeat) staging?.leaveAndDisconnect();
      else staging?.disconnect();
      staging = null;
      set({ staging: null, stagingSeat: null, stagingRoomId: null, stagingConnected: false, stagingClaiming: false, stagingLeaving: false });
    },

    takeStagingSeat: (seat, name) => {
      disarmAutoStagingSeat();
      rememberPlayerName(name);
      if (!staging?.take(seat, name)) return false;
      set({ error: null, stagingSeat: staging.seat, stagingRoomId: staging.confirmedRoomId });
      return true;
    },

    releaseStagingSeat: (seat) => {
      const state = get();
      const occupant = state.staging?.occupants[seat];
      if (!state.net?.status.is_local || seat === state.stagingSeat ||
        state.staging?.config.seats[seat]?.kind !== 'open' || !occupant || occupant.connected) return;
      set({ error: null });
      if (!staging?.release(seat)) set({ error: connectionFirst('open') });
    },

    removeStagingPlayer: (seat) => {
      const state = get();
      const occupant = state.staging?.occupants[seat];
      if (!state.net?.status.is_local || seat === state.stagingSeat || state.staging?.config.seats[seat]?.kind !== 'open' || !occupant?.connected) return;
      set({ error: null });
      if (!staging?.remove(seat)) set({ error: connectionFirst('open') });
    },

    updateStagingSeat: (p) => {
      if (p.name !== undefined) rememberPlayerName(p.name);
      staging?.update(p);
    },

    setStagingReady: (ready) => staging?.ready(ready),

    leaveStagingSeat: () => {
      if (get().stagingSeat === null || get().stagingLeaving) return;
      disarmAutoStagingSeat();
      set({ error: null });
      if (!staging?.leave()) set({ error: connectionFirst('leave') });
    },

    set: (p) => {
      const normalized = normalizeMapToolPatch(p, get());
      if (Object.keys(normalized).length > 0) set(normalized);
    },

    startGame: async (setup, options) => {
      const startingSession = getAccountSession();
      const humanCount = setup.players.filter((player) => player.is_human).length;
      if (humanCount > 1) {
        set({ error: 'Play with other people through Multiplayer, then Host Game.' });
        return;
      }
      turnSeq++;
      stopPlanningAhead();
      stopResolving();
      stopObserverPlayback();
      pauseTraining();
      const archivePlaytest = isAstraPlaytestPage();
      set({ busy: 'Surveying the map…', error: null });
      const tStart = perfNow();
      markGameStart();
      try {
        const client = await createClient();
        const tMap = perfNow();
        await client.newGame(setup);
        const tMapDone = perfNow();
        try { performance.mark('legatum:newgame-done'); } catch { /* no User Timing */ }
        if (archivePlaytest) archivePlaytests.add(client);
        afterLoad(client);
        const tReady = perfNow();
        // After afterLoad, which starts this game's perf summary from zero.
        if (tMap !== null && tMapDone !== null) recordNewGameMs(tMapDone - tMap);
        if (tStart !== null && tReady !== null) recordStartToTurn1Ms(tReady - tStart);
        // A watched game is not saved, but it is a new game too: under the last game's id, the title would hide that game's
        // Continue, and Load an earlier turn would list its turns.
        campaign = newCampaignId();
        const isObserver = get().observer.active;
        if (isObserver) {
          set({ rewinds: [], introSeats: [] });
          return;
        }
        const first = get().views?.[0];
        const capital = first?.cities.find((city) => city.owner === first.me && city.is_capital);
        if (capital) get().select({ kind: 'city', id: capital.id }, true);
        if (options?.liveFeedback && startingSession === getAccountSession() && liveFeedbackAccess() === true) {
          set({ liveFeedbackEnabled: true, liveFeedbackConsented: true });
        }
        set({ rewinds: [], introSeats: introEnabled() ? get().humans.map((_, i) => i) : [] });
        const views = get().views;
        claimNewCampaignIfSignedIn(campaign);
        if (views) writeAutosave(client, views);
      } catch (e) {
        const message = e instanceof Error ? e.message : String(e);
        markGameStartEnded();
        set({ busy: null, error: isMissingWasmError(message) ? message : `Could not start the game: ${message}` });
        if (get().screen === 'game') {
          resumeTraining();
          if (!get().observer.active) startPlanningAhead();
        }
      }
    },

    loadSave: (save, forkHistory = false) => openSave(save, { forkHistory }),

    continueAutosave: (record, save, baseRevision) => {
      if (baseRevision === undefined) restoreTabRevisionForRecord(record.campaign, record.turn, record.savedAt);
      return openSave(save, { resume: record.campaign, restoreOrders: true, baseRevision });
    },

    rewindTo: async (target, save) => {
      // Left from the open game, or (from the title) from this game's newest kept turn.
      const live = target === campaign && get().views && get().client?.kind !== 'remote';
      const newest = live ? null : parseAutosave((await listAutosaves()).find((r) => r.campaign === target)?.text ?? null);
      const from = live ? (get().views?.[0]?.turn ?? save.turn) : newest?.turn ?? save.turn;
      const rewind = {
        from,
        prior: live ? get().rewinds : newest ? saveRewinds(newest) : saveRewinds(save),
        liveFeedback: live ? get().liveFeedback : sanitizeLiveFeedback(newest?.liveFeedback ?? save.liveFeedback),
        liveFeedbackEnabled: live ? get().liveFeedbackEnabled : Boolean(newest?.liveFeedbackEnabled ?? save.liveFeedbackEnabled),
        liveFeedbackConsented: live ? get().liveFeedbackConsented : (newest ?? save).liveFeedbackConsented === true && ownsCampaign(target),
      };
      await openSave(save, { resume: target, rewind });
    },

    canPing: () => {
      const s = get();
      if (isReadOnlyObserver(s)) return false;
      const { client, views, seat } = s;
      return pingAvailable(views?.[seat], client instanceof RemoteClient && client.canPing());
    },

    setPingMode: (on) => {
      if (on && get().canPing()) set(mapToolFields({ kind: 'ping' }));
      else if (get().pingMode) set({ pingMode: false });
    },

    canPin: () => {
      const s = get(), view = s.views?.[s.seat];
      return !!view && !view.finished && !isReadOnlyObserver(s);
    },

    setPinMode: (on) => {
      if (on && get().canPin()) set(mapToolFields({ kind: 'pin' }));
      else if (get().pinMode) set({ pinMode: false });
    },

    sendPing: (hex) => {
      const { client, views, seat, pings } = get();
      const view = views?.[seat];
      if (!client || !view || !get().canPing()) return false;
      const now = Date.now();
      if (now - lastPingAt < PING_MIN_GAP_MS) return false;
      lastPingAt = now;
      if (client instanceof RemoteClient) client.sendPing(hex);
      // Show your own ping at once; teammates receive it through the host.
      set({ pings: withPing(pings, { from: view.me, team: view.team, hex, turn: view.turn, seq: ++pingSeq }), pingMode: false });
      return true;
    },

    select: (sel, jump = false, toPromote = false) => {
      const s = get();
      const { selection: prev, attacker, views, seat } = s;
      const v = views?.[seat];
      const readOnly = isReadOnlyObserver(s);
      if (!readOnly && !toPromote && sel?.kind === 'unit' && v) {
        const lockedUnit = v.units.find((u) => u.id === sel.id && u.owner === v.me && u.occupation_lock != null);
        if (lockedUnit) {
          const notice = occupationSelectionNotice(v, lockedUnit);
          set({
            selection: prev?.kind === 'unit' ? null : prev,
            ...mapToolFields({ kind: 'idle' }),
            error: notice,
          });
          feel.invalid();
          if (jump) get().jumpTo(lockedUnit.pos);
          return;
        }
      }
      const foreignCity = !readOnly && sel?.kind === 'city' && v?.cities.some((c) => c.id === sel.id && v.players.find((p) => p.id === c.owner)?.team !== v.team);
      const fromUnit = !readOnly && prev?.kind === 'unit' && v?.units.some((u) => u.id === prev.id && u.owner === v.me && u.military) ? prev.id : null;
      // Clicking a foreign city with a unit selected keeps that unit at hand for "Attack with".
      const keep = foreignCity ? fromUnit ?? (prev?.kind === 'city' && prev.id === sel.id ? attacker : null) : null;
      if (!readOnly && sel?.kind === 'city' && v) {
        const seen = get().siegeSeen[v.me];
        const cities = seen?.turn === v.turn ? seen.cities : [];
        if (!cities.includes(sel.id)) set({ siegeSeen: { ...get().siegeSeen, [v.me]: { turn: v.turn, cities: [...cities, sel.id] } } });
      }
      set({
        selection: sel,
        ...mapToolFields({ kind: 'idle' }),
        attacker: keep,
        territory: { ...get().territory, claimHover: false },
      });
      if (jump && sel) {
        const v = get().views?.[get().seat];
        const pos = sel.kind === 'unit' ? v?.units.find((u) => u.id === sel.id)?.pos
          : sel.kind === 'camp' ? v && campHex(v, sel.id)
          : sel.kind === 'air' ? v?.cities.find((c) => c.id === v?.aircraft?.find((a) => a.id === sel.id)?.city)?.pos
            : v?.cities.find((c) => c.id === sel.id)?.pos;
        if (pos) get().jumpTo(pos);
      }
    },

    setMode: (mode) => {
      if (mode !== 'normal' && isReadOnlyObserver(get())) return;
      if (mode === 'normal') set({ mode: 'normal' });
      else set(mapToolFields({ kind: mode }));
    },

    editOrders: (fn, feedback) => {
      const s = get();
      const { seat, views, orders, ready, errors } = s;
      const view = views?.[seat];
      if (isReadOnlyObserver(s) || !view || view.finished) return;
      const curOrders = orders[seat] ?? [];
      const stops = [...(s.missionStops[seat] ?? [])];
      // An edit works on what was ordered, refused or not: stopping one mission can make room for another refused before.
      const next = fn(markRefusedMissions(curOrders), view, stops);
      // Match the remote client's deduplication: no changed payload means the server stays Ready.
      if (JSON.stringify(next) === JSON.stringify(curOrders)) return;
      pendingPurchase = null;
      const changed = next.flatMap((order, i) => curOrders.some((old) => JSON.stringify(old) === JSON.stringify(order)) ? [] : [i]);
      const o = [...orders];
      o[seat] = next;
      const e = [...errors];
      const isRemote = s.client?.kind === 'remote';
      const prevSeatErrors = errors[seat] ?? [];
      const seatErrors = validateSeat(seat, next);
      e[seat] = seatErrors;
      const error = isRemote ? s.error : reconcileValidationError(s.error, prevSeatErrors, seatErrors);
      const r = [...ready];
      r[seat] = false; // editing orders un-readies the seat (the server does the same)
      // A new aircraft action replaces its standing posture.
      const held = get().airHeld;
      const owner = view.me;
      const changedPlanes = changed.flatMap((i) => {
        const order = next[i];
        const plane = order ? airOrderPlane(order) : null;
        return plane !== null && !seatErrors.some((error) => error.index === i)
          && view.aircraft?.some((aircraft) => aircraft.id === plane) ? [plane] : [];
      });
      const oldHold = held[owner];
      const upgraded = changedPlanes.filter((id) => pendingAirOrder(next, id)?.type === 'UpgradeAircraft');
      const undone = curOrders.flatMap((o) => (o.type === 'UpgradeAircraft' && !pendingAirOrder(next, o.plane) ? [o.plane] : []));
      const airHeld = oldHold && (changedPlanes.length || undone.length) ? { ...held, [owner]: holdAfterEdit(oldHold, view.turn, changedPlanes, upgraded, undone) } : held;
      workloadFor(s)?.edit(
        view,
        changed.map((i) => next[i]!),
        seatErrors.some((err) => changed.includes(err.index)),
        next.length < curOrders.length,
      );
      uncheckedEdit = isRemote ? { orders: next, changed } : null;
      const missionStops = s.missionStops.map((list, i) => (i === seat ? liveStops(stops, next) : list));
      if (isRemote) keepOnlineStops(remote?.gameId ?? null, view.me, view.turn, missionStops[seat] ?? []);
      set({ orders: o, missionStops, errors: e, error, ready: r, airHeld, endTurnConfirmation: null, notice: null });
      // An online host must hear of a Fighter that is back on Heal.
      if (undone.length) syncAirPosture(view, oldHold);
      if (feedback) {
        if (feedback === 'purchase' && get().client?.kind === 'remote') {
          pendingPurchase = { orders: JSON.stringify(next), changed };
        } else {
          // Adding to a city's queue sends the whole queue again: a build it already refused is not news (the city panel shows it).
          const old = (err: OrderError) => prevSeatErrors.some((prev) => prev.message === err.message
            && extendsQueue(curOrders[prev.index], next[err.index]));
          orderFeedback(feedback, feedback === 'queue' ? seatErrors.filter((err) => !old(err)) : seatErrors, changed);
        }
      }
    },

    nextUnit: () => {
      const s = get();
      const view = s.views?.[s.seat];
      if (isReadOnlyObserver(s) || !view) return;
      const { seat, orders, selection, errors } = s;
      const cur = selection?.kind === 'unit' || selection?.kind === 'air' ? selection.id : null;
      const seatOrders = orders[seat] ?? [];
      const seatErrors = errors[seat] ?? [];
      const valid = seatOrders.filter((_, i) => !seatErrors.some((e) => e.index === i));
      const u = nextUnitNeedingOrders(view, valid, cur, s.airHeld[view.me]);
      // Arriving by the move-on looks the same as arriving by Return: an aircraft opens with its strike picker.
      if (u?.kind === 'air') openAircraft(u.id);
      else if (u) get().select({ kind: u.kind, id: u.id }, true);
      else get().select(null);
    },

    airAnswered: (plane) => {
      const selected = get().selection;
      if (selected?.kind !== 'air' || selected.id !== plane) return;
      const { orders: plan, airHeld: held } = get(), opened = panelOpened();
      // Only if the player has not picked something else, changed the plan or opened the side panel meanwhile (as for a land unit's order).
      setTimeout(() => {
        const s = get();
        const view = s.views?.[s.seat];
        if (!view || s.selection !== selected || s.orders !== plan || s.airHeld !== held || opened()) return;
        const errors = s.errors[s.seat] ?? [];
        const valid = (s.orders[s.seat] ?? []).filter((_, i) => !errors.some((e) => e.index === i));
        if (!aircraftNeedingOrders(view, valid, s.airHeld[view.me]).some((a) => a.plane.id === plane)) s.nextUnit();
      }, 120);
    },

    holdAir: (plane) => {
      const s = get();
      if (isReadOnlyObserver(s)) return;
      const { views, seat, airHeld } = s;
      const v = views?.[seat];
      if (!v) return;
      const currentHold = airHeld[v.me];
      const held = currentHold?.turn === v.turn ? currentHold.planes : [];
      if (held.includes(plane)) return;
      set({ airHeld: { ...airHeld, [v.me]: { turn: v.turn, planes: [...held, plane], before: currentHold?.before, rested: restedWithout(currentHold, [plane]), asleep: currentHold?.asleep, healing: currentHold?.healing?.filter((id) => id !== plane) } }, air: { plane: null, what: null, hover: null } });
      syncAirPosture(v, airHeld[v.me]);
      get().airAnswered(plane);
    },

    sleepAir: (plane) => {
      const s = get(), view = s.views?.[s.seat];
      if (isReadOnlyObserver(s) || !view) return;
      s.restAir([plane], !s.airHeld[view.me]?.asleep?.includes(plane));
      get().airAnswered(plane);
    },

    restAir: (planes, asleep, button = false) => {
      const s = get();
      if (isReadOnlyObserver(s)) return;
      const { views, seat, airHeld } = s;
      const v = views?.[seat];
      if (!v) return;
      const now = airHeld[v.me], others = (ids: readonly number[] = []) => ids.filter((id) => !planes.includes(id));
      const earlier = restedWithout(now, planes), rested = asleep && button ? { turn: v.turn, planes: [...(earlier?.turn === v.turn ? earlier.planes : []), ...planes] } : earlier;
      set({ airHeld: { ...airHeld, [v.me]: { turn: now?.turn ?? v.turn, before: now?.before, rested, planes: others(now?.planes), asleep: [...others(now?.asleep), ...(asleep ? planes : [])], healing: now?.healing && others(now.healing) } }, air: { plane: null, what: null, hover: null } });
      syncAirPosture(v, airHeld[v.me]);
    },

    healAir: (plane) => {
      const s = get();
      if (isReadOnlyObserver(s)) return;
      const { views, seat, airHeld } = s;
      const v = views?.[seat];
      const aircraft = v?.aircraft?.find((a) => a.id === plane && a.owner === v.me);
      if (!v || !aircraft) return;
      const now = airHeld[v.me];
      const healing = now?.healing ?? [];
      const stopping = healing.includes(plane) && aircraft.hp < 100;
      if (!stopping && aircraft.hp >= 100) {
        set({ error: 'Already at full health: nothing to heal.' });
        return;
      }
      set({ airHeld: { ...airHeld, [v.me]: { turn: now?.turn ?? v.turn, before: now?.before, rested: restedWithout(now, [plane]), planes: (now?.planes ?? []).filter((id) => id !== plane),
        asleep: now?.asleep?.filter((id) => id !== plane), healing: stopping ? healing.filter((id) => id !== plane) : [...healing.filter((id) => id !== plane), plane] } },
        air: { plane: null, what: null, hover: null } });
      syncAirPosture(v, airHeld[v.me]);
      get().airAnswered(plane);
    },

    nextDecision: (first = false) => {
      const s = get();
      const view = s.views?.[s.seat];
      if (isReadOnlyObserver(s) || !view || s.busy || s.ready[s.seat]) return;
      const seatOrders = s.orders[s.seat] ?? [];
      const seatErrors = s.errors[s.seat] ?? [];
      const list = pendingDecisions(view, seatOrders, seatErrors, s);
      const decision = first ? topDecision(list, s.selection, view) : nextDecision(list, s.selection, view);
      if (decision) get().openDecision(decision);
    },

    openDecision: (decision) => {
      const s = get();
      const view = s.views?.[s.seat];
      if (isReadOnlyObserver(s) || !view || s.busy || s.ready[s.seat]) return;
      const seatOrders = s.orders[s.seat] ?? [];
      const seatErrors = s.errors[s.seat] ?? [];
      // In the Empire view, a city opens beside the map the player is looking at (issue 4798).
      const jump = !useEmpire.getState().empire || needsCloseMap(decision);
      // An offer or a call to arms opens on its own table.
      if (decision.kind === 'diplomacy') set({ selection: null, ...mapToolFields({ kind: 'idle' }), diplomacyTakeover: { mode: 'offer', id: decision.id }, reportOpen: false, techOpen: false });
      else if (decision.kind === 'mission') {
        set({ selection: null, ...mapToolFields({ kind: 'idle' }), reportOpen: false, techOpen: false });
        openMissions({ slot: decision.slot });
      }
      else if (decision.kind === 'research') set({ selection: null, ...mapToolFields({ kind: 'idle' }), techOpen: true });
      else if (decision.kind === 'freeTechs') set({ selection: null, ...mapToolFields({ kind: 'idle' }), freeTechsOpen: true });
      else if (decision.kind === 'promotion') {
        // A garrison held in a captured city can't be selected for orders, but its perk is free to take: select it for this
        // choice only (`commands.ts::releaseHeldUnit` lets go), so the card shows the unit named.
        get().select({ kind: view.aircraft?.some((a) => a.id === decision.id) ? 'air' : 'unit', id: decision.id }, true, true);
        set({ promotionModalOpen: true, ...mapToolFields({ kind: 'idle' }) });
      }
      else if (decision.kind === 'siege') get().select({ kind: 'city', id: decision.id }, true);
      else if (decision.kind === 'air') openAircraft(decision.id);
      else if (decision.kind === 'treasury') { if (decision.target) get().select(decision.target, jump); else get().select(null); }
      else {
        get().select({ kind: decision.kind, id: decision.id }, jump);
        if (decision.kind === 'unit') {
          const invalidRanged = seatOrders.find((o, i) => o.type === 'RangedAttack' && o.unit === decision.id
            && seatErrors.some((e) => e.index === i));
          const peace = invalidRanged?.type === 'RangedAttack' ? peacefulRangedAt(view, invalidRanged.target) : null;
          // An attack on a team at Peace is fixed by deciding on War: ask, as when ordering it.
          if (peace && invalidRanged?.type === 'RangedAttack') set({ warPrompt: { seat: s.seat, view, unit: decision.id, target: invalidRanged.target, team: peace.team, ranged: true } });
          else if (invalidRanged) set({ ...mapToolFields({ kind: 'ranged' }), error: decision.label });
        }
      }
      feel.select();
    },

    toggleReady: async (which) => {
      const was = get();
      if (was.client instanceof RemoteClient && was.client.state === 'open' && hostChecking(was) && !was.busy && !was.ready[0]) {
        set({ busy: CHECKING_ORDERS });
        was.client.checkAgain();
        const answered = await hostChecked(HOST_CHECK_MS);
        const now = get();
        if (now.busy === CHECKING_ORDERS) set({ busy: null });
        // Another game, seat or turn, or no connection: there is nothing left to end.
        if (now.client !== was.client || now.sessionResets !== was.sessionResets || now.views?.[0]?.turn !== was.views?.[0]?.turn || now.net?.conn !== 'open') return;
        const same = JSON.stringify(now.orders) === JSON.stringify(was.orders) && !now.errors[0]?.length;
        if (!answered || !same) { set({ error: answered ? PLAN_CHANGED : ++was.client.unanswered > 1 ? HOST_SILENT : NOT_CHECKED }); return; }
      }
      const { seat, ready, errors, orders, busy, views, observer: obs } = get();
      if (obs.active || busy || !views || views[0]?.finished) return;
      const s = which ?? seat;
      const seatView = views[s];
      if (!seatView) return;
      const spec = seatSpectator(get().spectator, s, views.length);
      const observer = isSeatEliminated(seatView, spec);
      if (observer && !canResolveToEnd(seatView, get().client?.kind === 'remote' ? get().net : null, spec)) return;
      const client = get().client;
      let submitted = orders;
      const seatOrders = orders[s] ?? [];
      if (!ready[s] && !observer && automatedUnits(seatView, seatOrders).length) {
        set({ busy: 'Planning automation…' });
        try {
          const planned = await addAutomatedOrders(seatView, seatOrders);
          // A load, disconnect, or order edit while WASM initializes invalidates this plan.
          if (get().client !== client || get().views !== views || get().orders !== orders || get().screen !== 'game') return;
          workloadFor(get())?.planned(seatOrders, planned);
          submitted = orders.map((list, i) => i === s ? planned : list);
          set({ orders: submitted });
        } catch (error) {
          if (get().client === client) set({ error: `Could not plan automation: ${String(error)}` });
          return;
        } finally {
          if (get().client === client && get().busy === 'Planning automation…') set({ busy: null });
        }
      }
      // Recheck the actual plan after automation and validation. A refused start can leave
      // the other route to choose. Taking Ready back and observer turns always go through.
      const r = [...ready], e = [...errors], list = submitted[s] ?? [];
      r[s] = !r[s];
      const online = get().client === remote ? remote : null;
      if (r[s] && !observer) {
        if (!online) e[s] = list.length ? validateSeat(s, list) : [];
        if (seatView.mission_choice && missionDecision(seatView, list, acceptedOrders(list, e[s]))) {
          set({ errors: e, endTurnConfirmation: { seat: s, view: seatView, orders: list } });
          return;
        }
      }
      if (online) {
        // Online: the server resolves the turn once every human seat is Ready.
        if (s !== 0 || online.state !== 'open') return;
        const sent = observer ? [] : withAirHealing(seatView, list, get().airHeld[seatView.me]);
        online.syncOrders(sent);
        const guestWorkload = r[s] && !observer && !hostingHere() ? (() => {
          const w = workloadFor(get());
          return w ? { active_seconds: currentOnlineTurnSeconds(), workload: w.summary(seatView, sent) } : undefined;
        })() : undefined;
        if (!online.setReady(r[s], guestWorkload)) return;
        set({ ready: r, ...(observer ? { orders: [[]], errors: [[]] } : {}) });
        return;
      }
      if (r[s] && observer) e[s] = [];
      set({ ready: r, errors: e });
      if (allReady(views, r)) resolveTurn();
    },

    endTurnWithoutOrders: () => {
      const { client, views, busy } = get();
      if (!client || !views || busy || client.kind === 'remote') return;
      set({ turnFailure: null });
      resolveTurn(true);
    },

    watchAsSpectator: () => {
      const s = get();
      const view = s.views?.[s.seat];
      if (!view) return;
      const spec = seatSpectator(s.spectator, s.seat, s.views?.length ?? 0);
      const myId = seatPlayerId(view, spec);
      const defeatDismissed = [...new Set([...s.defeatDismissed, myId])];
      // Omniscient Watch is restricted to solo local games (and remote games via host authorization);
      // local hot-seat keeps each human seat isolated so a defeated seat never leaks into a living seat's view.
      if (s.client?.kind === 'wasm' && s.humans.length === 1 && s.views!.length === 1) {
        const teamOut = isTeamEliminated(view, spec);
        const nextSpec: SpectatorState = { unlocked: teamOut, watching: true, perspective: 'god', seatPlayer: myId };
        const nextViews = teamOut
          ? [s.client.observerViewFor?.(myId) ?? s.client.observerView?.() ?? view]
          : s.views!;
        set({
          ...resetTransientOverlays(),
          defeatDismissed,
          spectator: nextSpec,
          views: nextViews,
          // What one view saw of the turn is not shown in another.
          ...(nextViews !== s.views && { anim: null }),
        });
        return;
      }
      set({ ...resetTransientOverlays(), defeatDismissed });
    },

    setSpectatorPerspective: (perspective) => {
      const s = get();
      const view = s.views?.[s.seat];
      if (!s.client || !view || !s.spectator.unlocked || s.views!.length !== 1) return;
      if (s.spectator.perspective === perspective) return;
      if (s.client.kind === 'remote') {
        const rc = s.client as RemoteClient;
        rc.setObserverPerspective(perspective === 'god' ? null : perspective);
        return;
      }
      const myId = seatPlayerId(view, s.spectator);
      const nextView = perspective === 'god'
        ? (s.client.observerViewFor?.(myId) ?? s.client.observerView?.() ?? view)
        : s.client.view(perspective);
      const nextViews = s.views!.map((v, i) => (i === s.seat ? nextView : v));
      const hex = perspective !== 'god' ? capitalOrUnit(nextView) : null;
      set({
        spectator: { ...s.spectator, perspective, seatPlayer: myId },
        views: nextViews,
        anim: null,
        selection: null,
        ...mapToolFields({ kind: 'idle' }),
        ...(hex ? { focus: { hex, seq: ++focusSeq } } : {}),
      });
    },

    resolveToEnd: () => {
      const s = get();
      const view = s.views?.[s.seat];
      const spec = seatSpectator(s.spectator, s.seat, s.views?.length ?? 0);
      if (!view || !canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, spec) || s.busy || s.screen !== 'game' ||
        (s.client?.kind === 'remote' && s.net?.conn !== 'open')) return;
      const myId = seatPlayerId(view, spec);
      const defeatDismissed = [...new Set([...s.defeatDismissed, myId])];
      if (s.client?.kind === 'wasm' && s.humans.length === 1 && s.views!.length === 1) {
        const teamOut = isTeamEliminated(view, spec);
        const nextSpec: SpectatorState = {
          unlocked: s.spectator.unlocked || teamOut,
          watching: true,
          perspective: s.spectator.unlocked ? s.spectator.perspective : 'god',
          seatPlayer: myId,
        };
        const nextViews = !s.spectator.unlocked && teamOut
          ? [s.client.observerViewFor?.(myId) ?? s.client.observerView?.() ?? view]
          : s.views!;
        set({
          ...resetTransientOverlays(),
          resolvingToEnd: true,
          spectator: nextSpec,
          views: nextViews,
          ...(nextViews !== s.views && { anim: null }),
          error: null,
          defeatDismissed,
        });
      } else {
        set({ ...resetTransientOverlays(), resolvingToEnd: true, error: null, defeatDismissed });
      }
      queueObserverTurn();
    },
    stopResolving,

    jumpTo: (hex, clear, shimmer) => set({ focus: { hex, seq: ++focusSeq, ...(clear ? { clear } : {}), ...(shimmer ? { shimmer } : {}) } }),

    skipFights: () => {
      const a = get().anim;
      const q = a?.plan?.queue;
      if (!a?.plan || !q || q.skipped) return;
      // A replay skipped is over; the turn's queue skipped plays what is left at once.
      if (q.replay) { set({ anim: null }); return; }
      const t = observerAnimElapsedMs(a, performance.now());
      if (t >= q.end) return;
      const plan = skipQueue(a.plan, t);
      set({ anim: { ...a, plan } });
    },

    replayFight: (at) => {
      const { fights, report } = get();
      if (!fights || report?.turn !== fights.turn || isMapMotionDisabled()) return false;
      const beat = fights.beats.find((b) => b.hexes.includes(`${at.q},${at.r}`));
      if (!beat) return false;
      set({ anim: { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan: replayPlan(beat), moments: null } });
      return true;
    },

    reopenUnlock: (tech) => set({ unlockReopen: tech, eraReopen: null, unlockReopenSeq: get().unlockReopenSeq + 1 }),
    reopenEra: (era, first) => set({ eraReopen: { era, first }, unlockReopen: null, unlockReopenSeq: get().unlockReopenSeq + 1 }),

    observerPlay: () => {
      const { observer, views } = get();
      if (!observer.active || observer.playing || views?.[0]?.finished) return;
      set({ observer: { ...observer, playing: true } });
      if (observer.cursor >= observer.history.length - 1) startPlanningAhead(true);
      scheduleObserverStep();
    },

    observerPause: () => {
      stopPlanningAhead();
      stopObserverPlayback();
    },

    observerTogglePlay: () => {
      if (get().observer.playing) get().observerPause();
      else get().observerPlay();
    },

    observerSetSpeed: (speed) => {
      const { observer, anim } = get();
      if (!observer.active || observer.speed === speed) return;
      let nextAnim: MoveAnim | null | undefined;
      if (anim) {
        if (speed >= 8) {
          nextAnim = null;
        } else {
          const now = performance.now();
          nextAnim = {
            ...anim,
            start: now,
            offset: observerAnimElapsedMs(anim, now),
            rate: observerAnimRate(speed),
          };
        }
      }
      set({
        observer: { ...observer, speed },
        ...(nextAnim !== undefined ? { anim: nextAnim } : {}),
      });
      if (observer.playing) scheduleObserverStep();
    },

    observerStepForward: () => {
      const { client, observer, views } = get();
      const prevView = views?.[0];
      if (!client || !observer.active || !prevView || observerStepping) return;
      // If rewound, replay the cached deterministic snapshot instantly (with its cached turn events if present).
      if (observer.cursor < observer.history.length - 1) {
        const nextCursor = observer.cursor + 1;
        const snap = observer.history[nextCursor];
        if (!snap) return;
        try {
          client.load(snap.save);
        } catch (e) {
          stopObserverPlayback();
          set({ error: `Could not step forward: ${String(e)}` });
          return;
        }
        const nextView = readObserverView(client, observer.perspective);
        if (snap.turnResult) {
          applyTurn([prevView], [nextView], snap.turnResult);
        } else {
          const { report, reportHistory } = rebuildObserverReports(observer.history, nextCursor, observer.perspective, nextView);
          set({
            views: [nextView],
            report,
            reportHistory,
            reportTurn: null,
            reportArrow: null,
            reportOpen: report ? get().reportOpen : false,
            anim: null,
            lastHash: snap.hash || null,
            error: null,
          });
        }
        set({
          observer: { ...get().observer, cursor: nextCursor, playing: nextView.finished ? false : get().observer.playing },
          ...(nextView.finished ? { outcomeDismissed: false, outcomeStage: 'reveal' as const } : {}),
        });
        if (nextView.finished) clearObserverTimer();
        else if (get().observer.playing && nextCursor >= get().observer.history.length - 1) startPlanningAhead(true);
        return;
      }
      if (prevView.finished) {
        stopPlanningAhead();
        stopObserverPlayback();
        return;
      }
      if (client.usesWorker && typeof client.endTurnAsync === 'function') {
        stopPlanningAhead();
        observerStepping = true;
        const seq = turnSeq;
        const requestedPerspective = observer.perspective;
        const opts: EndTurnAsyncOptions = requestedPerspective === 'god'
          ? { observerView: true }
          : { viewsFor: [requestedPerspective] };
        void client.endTurnAsync({}, opts).then((asyncRes) => {
          if (seq === turnSeq) observerStepping = false;
          const cur = get();
          if (seq !== turnSeq || cur.client !== client || !cur.observer.active) return;
          const currentPerspective = cur.observer.perspective;
          const nextView = currentPerspective === requestedPerspective
            ? (asyncRes.views[0] ?? readObserverView(client, currentPerspective))
            : readObserverView(client, currentPerspective);
          const prevForAnim = cur.views?.[0] ?? prevView;
          const snap = { turn: nextView.turn, save: asyncRes.save ?? '', hash: asyncRes.result.hash, turnResult: asyncRes.result };
          const history = [...cur.observer.history, snap];
          applyTurn([prevForAnim], [nextView], asyncRes.result);
          set({
            observer: {
              ...get().observer,
              history,
              cursor: history.length - 1,
              playing: nextView.finished ? false : get().observer.playing,
            },
            ...(nextView.finished ? { outcomeDismissed: false, outcomeStage: 'reveal' as const } : {}),
          });
          if (nextView.finished) clearObserverTimer();
          else if (get().observer.playing) {
            // Pre-compute the next turn's AI orders off the main thread while this turn animates.
            startPlanningAhead(true);
            scheduleObserverStep();
          }
        }, (e) => {
          if (seq === turnSeq) observerStepping = false;
          if (isWorkerCancelledError(e) || seq !== turnSeq || get().client !== client) return;
          stopObserverPlayback();
          set({ error: `Could not end the turn: ${String(e)}` });
        });
        return;
      }
      let result: TurnResult;
      try {
        result = client.endTurn({});
      } catch (e) {
        stopObserverPlayback();
        set({ error: `Could not end the turn: ${String(e)}` });
        return;
      }
      const nextView = readObserverView(client, observer.perspective);
      const snap = { turn: nextView.turn, save: client.save(), hash: result.hash, turnResult: result };
      const history = [...observer.history, snap];
      applyTurn([prevView], [nextView], result);
      set({
        observer: {
          ...get().observer,
          history,
          cursor: history.length - 1,
          playing: nextView.finished ? false : get().observer.playing,
        },
        ...(nextView.finished ? { outcomeDismissed: false, outcomeStage: 'reveal' as const } : {}),
      });
      if (nextView.finished) clearObserverTimer();
    },

    observerStepBack: () => {
      const { client, observer } = get();
      if (!client || !observer.active || observer.cursor <= 0) return;
      // Invalidate any in-flight worker turn from `observerStepForward` so its late resolution cannot clobber the rewind.
      if (observerStepping) {
        turnSeq++;
        observerStepping = false;
        client.cancelPending?.('Observer stepped back');
      }
      stopPlanningAhead();
      clearObserverTimer();
      const prevCursor = observer.cursor - 1;
      const snap = observer.history[prevCursor];
      if (!snap) return;
      try {
        client.load(snap.save);
      } catch (e) {
        set({ error: `Could not step back: ${String(e)}`, observer: { ...observer, playing: false } });
        return;
      }
      const nextView = readObserverView(client, observer.perspective);
      const sel = get().selection;
      const keepSel = sel && (
        (sel.kind === 'city' && nextView.cities.some((c) => c.id === sel.id)) ||
        (sel.kind === 'unit' && nextView.units.some((u) => u.id === sel.id)) ||
        (sel.kind === 'air' && nextView.aircraft?.some((a) => a.id === sel.id))
      ) ? sel : null;
      // Rebuild perspective-filtered reports up to prevCursor (no stale events from later turns).
      const { report, reportHistory } = rebuildObserverReports(observer.history, prevCursor, observer.perspective, nextView);
      set({
        views: [nextView],
        selection: keepSel,
        observer: { ...observer, cursor: prevCursor, playing: false },
        report,
        reportHistory,
        reportTurn: null,
        reportArrow: null,
        reportOpen: report ? get().reportOpen : false,
        anim: null,
        outcomeDismissed: false,
        outcomeStage: 'reveal',
        lastHash: snap.hash || null,
        error: null,
      });
    },

    observerSetPerspective: (perspective) => {
      const { client, observer } = get();
      if (!client || !observer.active || observer.perspective === perspective) return;
      const nextView = readObserverView(client, perspective);
      const sel = get().selection;
      const keepSel = sel && (
        (sel.kind === 'city' && nextView.cities.some((c) => c.id === sel.id)) ||
        (sel.kind === 'unit' && nextView.units.some((u) => u.id === sel.id)) ||
        (sel.kind === 'air' && nextView.aircraft?.some((a) => a.id === sel.id))
      ) ? sel : null;
      const hex = perspective === 'god' ? null : capitalOrUnit(nextView);
      const { report, reportHistory } = rebuildObserverReports(observer.history, observer.cursor, perspective, nextView);
      set({
        views: [nextView],
        selection: keepSel,
        observer: { ...observer, perspective },
        report,
        reportHistory,
        reportTurn: null,
        reportArrow: null,
        reportOpen: report ? get().reportOpen : false,
        anim: null,
        ...(hex ? { focus: { hex, seq: ++focusSeq } } : {}),
        // Close single-empire modals when switching to God view so a stale tech view doesn't linger.
        techOpen: perspective === 'god' ? false : get().techOpen,
      });
    },

    observerToggleCleanHud: () => {
      const { observer } = get();
      if (!observer.active) return;
      const cleanHud = !observer.cleanHud;
      set({
        observer: { ...observer, cleanHud },
        ...(cleanHud ? resetTransientOverlays() : {}),
      });
    },

    observerSetCleanHud: (cleanHud) => {
      const { observer } = get();
      if (!observer.active || !!observer.cleanHud === cleanHud) return;
      set({
        observer: { ...observer, cleanHud },
        ...(cleanHud ? resetTransientOverlays() : {}),
      });
    },

    observerFitWorld: () => {
      const { observer } = get();
      if (!observer.active) return;
      set({ observer: { ...observer, fitWorldSeq: (observer.fitWorldSeq ?? 0) + 1 } });
    },

  };
});

/** How many turn reports the report view can step back through (kept in memory for the session). */
const REPORT_HISTORY = 20;

/** Add a resolved turn's report; a replayed turn replaces its old entry; keep the last `max`. */
export function pushReport(history: TurnReport[], report: TurnReport, max = REPORT_HISTORY): TurnReport[] {
  return [...history.filter((r) => r.turn < report.turn), report].slice(-max);
}

/** The report the report view shows: the chosen turn, else the latest. */
export const viewedReport = (s: { report: TurnReport | null; reportHistory: TurnReport[]; reportTurn: number | null }) =>
  (s.reportTurn === null ? null : s.reportHistory.find((r) => r.turn === s.reportTurn)) ?? s.report;

/** Step the report view one turn back (-1) or forward (+1) through the history. */
export function stepReport(delta: -1 | 1): void {
  const s = useGame.getState();
  const shown = viewedReport(s);
  if (!shown) return;
  const i = s.reportHistory.findIndex((r) => r.turn === shown.turn);
  const next = s.reportHistory[i + delta];
  if (i < 0 || !next) return;
  s.set({ reportTurn: next === s.report ? null : next.turn, reportFocus: undefined, reportArrow: null });
}

// A request behind a story belongs to one report and one viewer until the story ends.
export function hasHeldReportRequest(s: State): boolean {
  return s.reportOpen && s.heldReportRequest?.report === s.report && s.heldReportRequest.seat === s.seat;
}

/** The "Last turn" control and the L key: open the latest report, or close it if it's showing. */
export function toggleLastTurnReport(): void {
  const s = useGame.getState();
  if (!s.report) return;
  if (s.reportOpen) s.set({ reportOpen: false, reportArrow: null });
  else s.set({ reportOpen: true, reportTurn: null, reportFocus: undefined });
}

const NO_ALARMS: Alarm[] = [];
const ALARM_TAILS = new WeakMap<Alarm[], Map<number, Alarm[]>>();
/** The alarm screen this seat has yet to see for the latest turn. */
export const pendingAlarms = (s: Pick<State, 'report' | 'seat' | 'alarmSeen' | 'alarmStep' | 'views'>): Alarm[] => {
  const alarms = s.report?.alarms?.[s.seat];
  if (!alarms?.length || s.alarmSeen.includes(s.seat) || s.views?.[s.seat]?.finished) return NO_ALARMS;
  const step = s.alarmStep[s.seat] ?? 0;
  if (!step) return alarms;
  let tails = ALARM_TAILS.get(alarms);
  if (!tails) { tails = new Map(); ALARM_TAILS.set(alarms, tails); }
  let tail = tails.get(step);
  if (!tail) { tail = alarms.slice(step); tails.set(step, tail); }
  return tail;
};

// Empire colours follow the faction: tell the colour helpers who is who before any component renders the new views.
useGame.subscribe((state, previous) => {
  const view = state.views?.[state.seat] ?? state.views?.[0];
  if (state.views !== previous.views || state.screen !== previous.screen) {
    showPeoplesRules(state.screen === 'game' && !!view?.rule_experiments?.peoples_test);
  }
  if (view?.players && (state.views !== previous.views || state.seat !== previous.seat)) {
    setSeatFactions(view.players.map((p) => p.faction), unmetSeats(view), colorsOf(view.players));
  }
  const n = state.notice;
  if (n?.declaredWarTeam !== undefined && state.errors !== previous.errors) {
    const seatOrders = state.orders[n.seat];
    if (seatOrders === n.after && !declaredWarTeams(seatOrders, state.errors[n.seat]).includes(n.declaredWarTeam)) {
      useGame.setState({ notice: null });
    }
  }
});

useGame.subscribe((state, previous) => {
  if (state.sessionResets !== previous.sessionResets || state.seat !== previous.seat) resetMissions();
  if (state.screen !== previous.screen || state.client !== previous.client || state.seat !== previous.seat) cancelTurnFeedback();
  if (state.endTurnConfirmation && !previous.endTurnConfirmation) workloadFor(state)?.prompted();
  if (state.selection?.kind === 'city' && (previous.selection?.kind !== 'city' || previous.selection.id !== state.selection.id)) {
    const view = state.views?.[state.seat];
    if (view?.cities.some((c) => c.id === state.selection?.id && c.owner === view.me)) workloadFor(state)?.cityOpened();
  }
});

// A different player at this browser cannot inherit permission to listen, even between games.
let feedbackSession = getAccountSession();
subscribeAccount(() => {
  const previous = feedbackSession;
  feedbackSession = getAccountSession();
  if (previous === feedbackSession && liveFeedbackAccess() !== false) return;
  clearHostedFeedbackConsent();
  const state = useGame.getState();
  if (state.liveFeedbackEnabled || state.liveFeedbackConsented) state.setLiveFeedbackEnabled(false);
});

// Orders entered for the turn in progress are kept beside its autosave, a moment after each change, and come back on Continue.
let ordersTimer: ReturnType<typeof setTimeout> | null = null;
let ordersKept = '';
/** True while orders sit unsaved because the browser would not keep them: only then does closing the tab warn. */
let ordersAtRisk = false;
function keepOrdersNow() {
  ordersTimer = null;
  const s = useGame.getState();
  const firstView = s.views?.[0];
  if (!s.client || s.client.kind === 'remote' || !firstView || s.observer.active) { ordersAtRisk = false; return; }
  const turn = firstView.turn;
  const pending = s.orders.some((list) => list.length > 0);
  const text = pending ? JSON.stringify(s.orders) : null;
  const stops = pending && s.missionStops.some((list) => list.length) ? JSON.stringify(s.missionStops) : undefined;
  const key = `${campaign}:${turn}:${text}:${stops}`;
  if (key === ordersKept) return;
  ordersKept = key;
  writePendingOrders({ campaign, turn, text, ...(stops && { stops }) })
    .then(() => { if (ordersKept === key) ordersAtRisk = false; })
    .catch(() => { if (ordersKept === key) ordersAtRisk = pending; });
}
useGame.subscribe((state, previous) => {
  if (state.orders === previous.orders && state.views === previous.views) return;
  if (ordersTimer !== null) clearTimeout(ordersTimer);
  ordersTimer = setTimeout(keepOrdersNow, 400);
});
if (typeof window !== 'undefined') {
  // A reload right after an order: write it now instead of waiting out the pause.
  window.addEventListener('pagehide', () => { if (ordersTimer !== null) { clearTimeout(ordersTimer); keepOrdersNow(); } });
  window.addEventListener('beforeunload', (event) => {
    if (!ordersAtRisk) return;
    event.preventDefault();
    event.returnValue = '';
  });
}
