import { productionCard } from './cityPanelScroll';
import { campHex } from '../hire';
import { useAdvisorQuotes } from './dealQuotes';
import { keepTurns } from '../format';
import { warForecast } from '../map/warForecast';
import { canQuoteDeal, dealPrice } from '../quickTrade';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useCelebration } from '../celebrate/MomentLane';
import { useLossesShown } from '../celebrate/LossesCard';
import { useMissionsUi } from '../missions/state';
import { useCombatFx } from '../feel';
import { mapPressed, mapTaken, mapViewport, slideMap } from '../map/camera';
import { useMapTouch } from '../map/mapTouch';
import { tileOnScreen } from '../map/screenPos';
import { empireOpenIn } from '../empireUnlock';
import { currentCampaign, hasHeldReportRequest, useGame } from '../store';
import { isPaused } from '../pause';
import type { GameClient } from '../client';
import type { Hex } from '../types';
import { loadWasmModule, loadedWasmModule } from '../wasmClient';
import { accountsEnabled, saveAdvisorDefault, useAccount } from '../platform/accounts';
import { AdvisorFace, AdvisorFigure, AdvisorTail } from './AdvisorFigure';
import { quietly, sectionsNow, useEmpirePanel } from '../map/empirePanelShown';
import { showGood } from '../map/empireOpen';
import { useEmpire } from '../map/empire';
import { pendingDecisions } from '../turnFlow';
import { surplusOffer } from './advisorTips';
import { bubbleSpots, cardCovers, readScreen, stageLayout, tappedCards } from './advisorStage';
import { bigMoment, momentShown } from './ask/moments';
import { useEmpireIntro } from './empireIntro';
import { Kbd } from './index';
import { useGuide } from './guideState';
import { useOverlays } from '../map/overlays';
import { isNormal, useStance } from '../map/stance';
import type { Stance } from '../map/view';
import { discoveriesUsed } from './advisorDiscovery';
import { acceptedOrders, researchChosen } from '../orders';
import { LANDMARK_BUILD, WONDER_LIST } from '../missions/model';
import { adviceQuestion, saysMore } from './ask/advice';
import { openAsk, show, turnOf, useAsk, useCanAsk } from './ask/askState';
import { askable, advisorSuggestion, canAutoOpenSurplusTrade, eraEntryFromReport, isNewGameScope, itemsForTurn, practiceKind, useAdvisor, type AdvisorTarget, type PracticeKind } from './advisorModel';
import { useCoarsePointer } from './useCoarsePointer';
import { useFightsPlaying } from '../celebrate/FightStrip';

import './Advisor.css';

/** In a row of the Materials list that isn't open: on the page, but not on screen. */
const folded = (e: Element) => !e.matches('summary') && !!e.closest('details:not([open])');

/** The material whose tip is open, with its way to the world market on screen. */
export const openMarketChip = (): string | null => [...document.querySelectorAll<HTMLElement>('[data-testid^="stockpile-buy-"]')]
  .find((e) => !folded(e))?.dataset.testid?.slice('stockpile-buy-'.length) ?? null;

/** The Victory race: its own panel, or the top of the Empire view's. */
const RACE = '.game :is(.panel.vp, .ep-race)', PANEL_LEDGER = '.ep-race [data-testid="leader-ribbon-ledger"]';
/** With another section of that panel open, the way to the race and the missions. */
const TO_OVERVIEW = '.ep-nav button[data-section="Overview"]:not([aria-current])';
/** The Diplomacy section of that panel: what you can do on the empire's own page, its row in the list, or the way back to the list. */
const DIPLOMACY = '[data-testid="empire-diplomacy"]', TO_DIPLOMACY = '.ep-nav button[data-section="Diplomacy"]:not([aria-current])', TO_EMPIRES = `${DIPLOMACY} #ed-tab-empires[aria-selected="false"]`;
/** A step that names no empire never points at the page of one. */
/** What a step is about on an empire's page; the whole of what you can do there when it names nothing. */
const PARTS = { deal: '[data-testid="make-deal"]:not(:disabled)', weariness: '.diplomacy-weariness' };
const inDiplomacy = (team?: string, part?: keyof typeof PARTS) => (team ? [...(part ? [`${DIPLOMACY}:has(.ed-do[data-team="${team}"]) ${PARTS[part]}`] : []), `${DIPLOMACY} .ed-do[data-team="${team}"]`, `${DIPLOMACY} .ed-met button[data-team="${team}"]`] : [`${DIPLOMACY} .ed-met button`]);

/** Look up mounted controls afresh: a panel can open or move without changing the suggestion. */
export function targetElement(target: Exclude<NonNullable<AdvisorTarget>, { kind: 'tile' }>): HTMLElement | null {
  const first = (...selectors: string[]) => selectors.map((s) => document.querySelector<HTMLElement>(s)).find((e) => e && e.getClientRects().length && !e.closest('[hidden]') && !folded(e)) ?? null;
  const action = (label: RegExp) => [...document.querySelectorAll<HTMLElement>('.unit-panel button')]
    .find((e) => label.test(e.getAttribute('aria-label') ?? e.textContent?.trim() ?? '') && e.getClientRects().length) ?? null;
  const stockpileChip = (kind: string) => first(`.topbar .supply-${kind.toLowerCase()}`, `.d-strip .supply-${kind.toLowerCase()}`,
    // A narrow touch screen lists the materials under one button: the row once that is open.
    `.materials-list [data-material="${kind}"] > summary`, '.topbar .materials-button');
  switch (target.name) {
    case 'menu': return first('.game .menu > .icon-btn');
    case 'ask': return first('.game .menu > .ask-top');
    case 'research': return first('.topbar .research-chip', '[data-advisor-target="research"]');
    case 'turn': return target.value === 'end'
      ? first('.seatbar .cta', '[data-advisor-target="turn-end"]')
      : first('.seatbar .cta', '[data-advisor-target="turn-next"]', '[data-advisor-target="turn-end"]');
    case 'race': return first(`${RACE} .leader-ribbon`, `${RACE} .rivals`, '[data-advisor-target="race"]', TO_OVERVIEW);
    // In the Empire view's panel: the Diplomacy section, or the face of the empire it is about, which opens that empire there.
    case 'diplomacy': return first(`${RACE} .rivals-foot button`, `${RACE} [data-testid="leader-ribbon-toggle"]`,
      ...inDiplomacy(target.value, target.part), ...(target.value ? [`.ep-race button[data-rival-team="${target.value}"]`] : []), TO_DIPLOMACY, `${DIPLOMACY} .ed-back`, TO_EMPIRES, '[data-advisor-target="race"]');
    case 'coalition': return first(`${RACE} [data-testid="pledge-coalition"]`, `${RACE} [data-testid="join-coalition"]`, `${RACE} [data-testid="coalition-strip"]`, '[data-advisor-target="race"]', TO_OVERVIEW);
    case 'rivalRow': {
      const visibleInTrack = (e: HTMLElement) => {
        if (!e.getClientRects().length) return false;
        const track = e.closest<HTMLElement>('.lr-track');
        if (!track) return true;
        const tr = track.getBoundingClientRect();
        if (tr.width <= 0) return true;
        const r = e.getBoundingClientRect();
        return r.left >= tr.left - 1 && r.right <= tr.right + 1;
      };
      const exact = target.value
        ? [...document.querySelectorAll<HTMLElement>(`${RACE} .rivals button.rv-row, ${RACE} .leader-ribbon button[data-rival-team]`)]
          .find((e) => e.dataset.rivalTeam === target.value && visibleInTrack(e)) ?? null
        : null;
      return exact ?? first(`${RACE} .rivals button.rv-row`, `${RACE} .rivals-foot button`, `${RACE} [data-testid="leader-ribbon-toggle"]`, ...inDiplomacy(target.value, target.part), TO_DIPLOMACY, `${DIPLOMACY} .ed-back`, TO_EMPIRES, '[data-advisor-target="race"]');
    }
    case 'panelTrade': return first('.ep-nav button[data-section="Trade"]:not([aria-current])', '.ed-goods', '.ed-back', '.ed');
    case 'panelNews': return first('.ep-nav button[data-section="Trade"]:not([aria-current])', '.ed-news-link', '.ed-back', '.ed');
    case 'found': return action(/^Found City/i);
    case 'pillage': return action(/^Pillage/i);
    case 'promote': return first('[data-testid="veteran-promotion-picker"]');
    case 'renameVeteran': return first('[data-testid="unit-rename-btn"]');
    case 'fortify': return action(/^(Fortify|Sleep)/i);
    case 'skip': return action(/^Skip/i);
    case 'explore': return action(/^Auto-explore/i);
    case 'heal': return action(/^Heal/i);
    case 'upgrade': return action(/^Upgrade to /i);
    case 'siege': return action(/^Siege/i);
    case 'stockpile': return stockpileChip(target.value!);
    // The + stands in the chip's tip: the chip until that opens.
    // The way to the world market, in the chip's tip too.
    case 'marketBuy': return first(`[data-testid="stockpile-buy-${target.value}"]`) ?? stockpileChip(target.value!);
    case 'marketSell': return first(`[data-testid="stockpile-sell-${target.value}"]`) ?? stockpileChip(target.value!);
    case 'marketOrder': return first('[data-testid="empire-trade"] [data-testid="market-order"][data-side="sell"]:not(:disabled)', '[data-testid="empire-trade"] .trade-subtab[data-side="sell"]');
    case 'cities': return first('[data-testid="cities-button"]');
    case 'mapYields': return first('.map-lenses [data-overlay="yields"]', '.map-lenses .lens-toggle');
    // Reset view shows only once the player has leaned or turned the 3D map.
    case 'tableView': return first('.table-controls .table-reset', '.table-controls');
    case 'empireView': return first('[data-testid="empire-view-button"]', '.empire-switch button:nth-child(2)');
    case 'wholeMap': return first('[data-testid="whole-map"]');
    case 'airRecon': return action(/^Recon/i);
    case 'ping': return first('[data-testid="ping-button"]');
    case 'autoFire': return action(/^Auto-fire from city/i);
    case 'provinceFocus': return first('.city-panel [data-advisor="provinceFocus"]');
    case 'joinProvince': return first('.city-panel [data-advisor="joinProvince"]');
    case 'openCity': return first('[data-testid="unit-open-city"] button');
    // The sidebar's line for a mission that can begin.
    case 'missions': return first('[data-testid="mission-ready"]', '[data-testid="sidebar-missions"]', PANEL_LEDGER, TO_OVERVIEW);
    // The first lesson names See all, so it rings that, not the line for a mission that can begin.
    // A short window's Empire panel has no See all: Ledger opens the same page there.
    case 'missionTree': return first('[data-testid="open-missions"]', '[data-testid="sidebar-missions"]:not(:has([data-testid="open-missions"]))', PANEL_LEDGER, '[data-testid="sidebar-missions"]', TO_OVERVIEW);
    // One mission under way: its line beside the map.
    case 'mission': return first(`[data-testid="side-mission-${target.value}"]`, PANEL_LEDGER, '[data-testid="sidebar-missions"]', TO_OVERVIEW);
    // The world wonders a city can build, for the player to choose among (MissionCard.tsx::chooseWonder shows the same place).
    case 'wonders': return first(...WONDER_LIST);
    // The great deed's landmark, and its action beside the map (MissionCard.tsx::chooseLandmark, GoalActions.tsx).
    case 'landmark': return first(LANDMARK_BUILD);
    case 'greatDeed': return first('.goal-action .goal-action-btn:not(:disabled)');
    case 'egyptGrow': return first('.city-panel [data-testid="egypt-grow-instead"]', '.city-panel .production-choice[data-item="p:Grow"] button.prod');
    case 'ranged': return action(/^Ranged attack/i);
    case 'hire': return first(`.hire-row[data-hire="${target.value}"] button.prod`);
    case 'build':
    case 'buyItem':
    case 'queueBuild': {
      const card = productionCard(target.value);
      // An older unit is reached through “Also” first.
      const folded = card?.closest('details.unit-line:not([open])');
      if (folded) return folded.querySelector<HTMLElement>('summary');
      if (target.name === 'buyItem') return card?.querySelector<HTMLElement>('button.btn-buy') ?? null;
      // A touch screen queues with + Queue. A mouse queues with Shift+click on Build.
      const queue = target.name === 'queueBuild' && card?.querySelector<HTMLElement>('button.queue-add, button.upgrade-queue');
      return queue || card?.querySelector<HTMLElement>('button.prod') || null;
    }
    case 'buyTile': return [...document.querySelectorAll<HTMLElement>('.city-panel button')].find((e) => /^Buy a tile/.test(e.textContent?.trim() ?? '') && e.getClientRects().length) ?? null;
    case 'buyCity': return first('[data-testid="buy-city-offer"]');
    case 'closeResearch': return first('dialog.tech-modal[open] .tree-done', 'dialog.tech-modal[open] button[aria-label="Close research"]');
    case 'researchQueue': return first('dialog.tech-modal[open] .tree-node.available')
      ?? first('dialog.tech-modal[open] .tree-node.researching');
    case 'queueTech': {
      const modal = document.querySelector<HTMLElement>('dialog.tech-modal[open]');
      // Ring the + button, not the card: a plain click on the card replaces the research path, so a player who clicks
      // the ringed card loses the queue and the step asks again. With a mouse the ring keeps the + shown (research.css).
      const add = [...(modal?.querySelectorAll<HTMLElement>('button.tn-add-queue') ?? [])].find((el) => el.dataset.techAdd === target.value);
      if (add) return add;
      const node = [...(modal?.querySelectorAll<HTMLElement>('.tree-node') ?? [])].find((el) => el.dataset.tech === target.value);
      return node ?? null;
    }
    case 'tech': {
      const modal = document.querySelector<HTMLElement>('dialog.tech-modal[open]');
      const node = [...(modal?.querySelectorAll<HTMLElement>('.tree-node') ?? [])].find((el) => el.dataset.tech === target.value);
      return node ?? null;
    }
  }
}

export type TargetAnchorKind = 'production-row' | 'portrait' | 'drawer-row' | 'rivals-toggle' | 'rivals-diplomacy' | 'strip-faces' | 'materials-button' | 'panel-face' | 'panel-ledger' | 'panel-overview' | 'panel-section' | 'panel-empire' | 'panel-page' | 'panel-back' | 'panel-empires' | 'panel-materials' | 'default';

/** Classify the live DOM anchor resolved by targetElement so the ring and card instruction stay in lockstep. */
export function targetAnchorKind(el: HTMLElement | null): TargetAnchorKind {
  if (!el) return 'default';
  if (el.matches('.unit-line > summary')) return 'production-row';
  // The desktop frame's faces in the strip: they open the Victory race in the rail, where the control itself is.
  if (el.matches('.d-faces')) return 'strip-faces';
  if (el.matches('.materials-button')) return 'materials-button';
  if (el.dataset.testid === 'leader-ribbon-toggle') return 'rivals-toggle';
  if (el.closest('.ep-race') && el.matches('[data-testid="leader-ribbon-ledger"]')) return 'panel-ledger';
  if (el.closest('.ep-race') && el.matches('.leader-ribbon [data-rival-team]')) return 'panel-face';
  if (el.closest('.ep-nav')) return el.dataset.section === 'Overview' ? 'panel-overview' : 'panel-section';
  if (el.matches('[data-testid="empire-trade"] .ed-back')) return 'panel-materials';
  if (el.matches(TO_EMPIRES)) return 'panel-empires';
  if (el.closest(DIPLOMACY)) return el.matches('.ed-back') ? 'panel-back' : el.closest('.ed-do, .ed-stands') ? 'panel-page' : 'panel-empire';
  if (el.closest('.rivals')) return 'drawer-row';
  if (el.closest('.leader-ribbon')) return 'portrait';
  if (el.closest('.rivals-foot')) return 'rivals-diplomacy';
  return 'default';
}

/** A step about Diplomacy, from where the player is in the Empire view's panel: another section, the list of empires, or an empire's page. */
function diplomacyStep(instruction: string, kind: TargetAnchorKind): string {
  const named = /^(?:Click|Tap) (.+?) in the (?:leader ribbon|rivals list)(?:, then | to open Diplomacy\.$)(.*)$/.exec(instruction), pick = /\btap\b/i.test(instruction) ? 'tap' : 'click';
  const rest = named ? named[2]! : instruction.replace(/^(?:Click|Tap) Diplomacy to /, '').replace(' in Diplomacy', '').replace(/^./, (c) => c.toLowerCase());
  const empire = named ? `${pick} ${named[1]}` : kind === 'panel-empire' ? `${pick} the highlighted empire` : '';
  const way = [kind === 'panel-section' ? 'open Diplomacy' : kind === 'panel-back' ? 'open All empires' : kind === 'panel-empires' ? 'open Empires' : '', kind === 'panel-page' ? '' : empire, rest.replace(/\.$/, '')].filter(Boolean);
  const last = way.pop() ?? `see what you can do with ${named?.[1] ?? 'them'}`, said = way.length ? `${way.join(', ')}, then ${last}` : last, text = /[?!]$/.test(said) ? said : `${said}.`;
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Match the instruction to the control the player can currently reach. */
export function stepInstruction(
  step: { instruction: string; target?: AdvisorTarget },
  resolved: TargetAnchorKind | HTMLElement | null,
): string {
  const kind: TargetAnchorKind = typeof resolved === 'string' ? resolved : targetAnchorKind(resolved);
  if (kind === 'production-row') return 'Open the highlighted row to see the build options.';
  if (kind === 'strip-faces' && step.target?.kind === 'control' && step.target.name !== 'race') return `${/\b[Tt]ap\b/.test(step.instruction) ? 'Tap' : 'Click'} the faces at the top right. ${step.instruction}`;
  if (kind === 'panel-overview') return 'Open Overview in the panel to see this.';
  if (step.target?.kind === 'control' && step.target.name === 'panelTrade') return kind === 'panel-section' ? step.instruction : kind === 'panel-materials' ? 'Go back to All materials, then choose a material.' : 'Choose a material.';
  if (step.target?.kind === 'control' && step.target.name === 'panelNews') return kind === 'panel-section' ? step.instruction : kind === 'panel-materials' ? 'Go back to All materials, then open News.' : 'Open News.';
  if (kind === 'panel-section' || kind === 'panel-empire' || kind === 'panel-page' || kind === 'panel-back' || kind === 'panel-empires') return diplomacyStep(step.instruction, kind);
  if (kind === 'materials-button') return step.instruction.replace(/^(Click|Tap) /, '$1 Materials, then ');
  // The Empire view's panel has faces along its top, and Ledger beside them, where the close map has Rivals and See all.
  if (kind === 'panel-ledger') {
    if (/beside the map\.$/.test(step.instruction)) return step.instruction.replace(/the mission(?: line)? beside the map\.$/, 'Ledger, then Missions.');
    return step.instruction.replace('“See all” opens your mission tree', '“Ledger” opens the score ledger, with your missions on the tab beside it');
  }
  if (kind === 'panel-face') {
    if (step.target?.kind !== 'control' || step.target.name !== 'diplomacy') return step.instruction.replace(' in the rivals list', ' in the leader ribbon');
    const then = step.instruction.replace(/^(?:Open Rivals in the leader ribbon, )?(?:click|tap) Diplomacy(?:, then| to) /i, (at) => (/ to $/.test(at) ? 'to ' : ''));
    return `Select the highlighted empire to open Diplomacy${then.startsWith('to ') ? ` and ${then.slice(3)}` : `, then ${then.charAt(0).toLowerCase()}${then.slice(1).replace(' in Diplomacy', '')}`}`;
  }
  if (step.target?.kind === 'control' && step.target.name === 'rivalRow') {
    if (kind === 'rivals-toggle' && / in the leader ribbon/.test(step.instruction)) {
      return step.instruction
        .replace(/^(Click|Tap) (.+?) in the leader ribbon, then /, (_, verb: string, name: string) =>
          `Open Rivals in the leader ribbon, ${verb.toLowerCase()} ${name}, then `)
        .replace(/^(Click|Tap) (.+?) in the leader ribbon/, (_, verb: string, name: string) =>
          `Open Rivals in the leader ribbon, then ${verb.toLowerCase()} ${name}`);
    }
    if (kind === 'drawer-row') {
      return step.instruction.replace(/^(Click|Tap) (.+?) in the leader ribbon/, '$1 $2 in Rivals');
    }
  }
  // Rivals is closed, and what the lesson points at is inside it.
  if (kind === 'rivals-toggle' && !/^Open Rivals\b/.test(step.instruction)) {
    return `Open Rivals, then ${step.instruction.charAt(0).toLowerCase()}${step.instruction.slice(1)}`;
  }
  if (kind === 'rivals-diplomacy') {
    return step.instruction.replace(/^Open Rivals in the leader ribbon, (click|tap) Diplomacy/, (_, verb: string) =>
      `${verb.charAt(0).toUpperCase()}${verb.slice(1)} Diplomacy in Rivals`);
  }
  return step.instruction;
}

/** Cards and panels can cover a tile. Only ring it when the canvas is on top. */
export function onMapSurface(hit: Element | null): boolean {
  return !!hit?.matches('canvas.map-canvas') && hit.hasAttribute('data-game-map');
}

/** The tile's place is inside the map's box, though a panel may stand over it. */
function tileInWindow(hex: Hex): boolean {
  const at = tileOnScreen(hex), map = document.querySelector<HTMLElement>('[data-game-map]')?.getBoundingClientRect();
  return !!at && !!map && at.x >= map.left && at.x <= map.right && at.y >= map.top && at.y <= map.bottom;
}

/** The space between a control and its ring. */
const RING_GAP = 6;

/** How much the ring grows and shrinks as it pulses: `scale(1.12)` in `@keyframes advisor-ring` (Advisor.css). */
const RING_SWELL = 0.12;

/** The ring drawn round a control, at rest. */
function controlRing(el: HTMLElement): { x: number; y: number; width: number; height: number; inset?: boolean } | null {
  const r = el.getBoundingClientRect();
  if (!r.width || !r.height) return null;
  // Improve's rows (Upgrade, Siege) sit right under their heading in a small window: the ring lies on the button's edge.
  // A build row's Buy stands close beside its turns.
  if (el.closest('.improve-row') || el.matches('.btn-buy')) return { x: r.left - 2, y: r.top - 2, width: r.width + 4, height: r.height + 4, inset: true };
  // The ring stays on screen: a control at the window's edge gets a thinner gap on that side.
  const edge = 3, left = Math.max(edge, r.x - RING_GAP), top = Math.max(edge, r.y - RING_GAP);
  const right = Math.min(innerWidth - edge, r.right + RING_GAP), bottom = Math.min(innerHeight - edge, r.bottom + RING_GAP);
  return { x: left, y: top, width: Math.max(right - left, r.width), height: Math.max(bottom - top, r.height) };
}

/** The ring round a control at the widest point of its pulse. The advisor's words keep clear of this, not only of the
 * control: on a build row the pulse adds 18 px to each side (#4937). */
export function widestRing(el: HTMLElement): DOMRect | null {
  const ring = controlRing(el);
  if (!ring) return null;
  const swell = ring.inset ? 0 : RING_SWELL;
  return new DOMRect(ring.x - ring.width * swell / 2, ring.y - ring.height * swell / 2, ring.width * (1 + swell), ring.height * (1 + swell));
}

function targetRect(target: AdvisorTarget): { x: number; y: number; width: number; height: number; tile: boolean; points?: string; inset?: boolean; inTip?: boolean } | null {
  if (!target) return null;
  if (target.kind === 'tile') {
    const at = tileOnScreen(target.hex);
    if (!at || !tileInWindow(target.hex)) return null;
    if (!onMapSurface(document.elementFromPoint(at.x, at.y))) return null;
    if (at.corners) {
      const xs = at.corners.map((c) => c.x), ys = at.corners.map((c) => c.y), x = Math.min(...xs), y = Math.min(...ys);
      return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y, tile: true, points: at.corners.map((c) => `${(c.x - x).toFixed(1)},${(c.y - y).toFixed(1)}`).join(' ') };
    }
    const r = at.radius * 1.1;
    return { x: at.x - r, y: at.y - r, width: 2 * r, height: 2 * r, tile: true };
  }
  const el = targetElement(target), r = el?.getBoundingClientRect();
  if (!r || !r.width || !r.height || r.bottom < 0 || r.top > innerHeight || r.right < 0 || r.left > innerWidth) return null;
  const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  if (!hit || !(el === hit || el?.contains(hit))) return null;
  return { ...controlRing(el!)!, tile: false, inTip: !!el!.closest('.tip-bubble') };
}

/** Controls in the city or unit panel. */
const PANEL_CONTROLS = new Set(['ranged', 'pillage', 'heal', 'upgrade', 'siege', 'airRecon', 'autoFire', 'promote', 'renameVeteran', 'provinceFocus', 'joinProvince', 'buyCity', 'buyTile', 'egyptGrow']);

/** Leave one hex radius beyond the target tile when placing the card. */
export function tileCardBlocker(x: number, y: number, radius: number): DOMRect {
  return new DOMRect(x - 2 * radius, y - 2 * radius, 4 * radius, 4 * radius);
}

/** Try the side of a tile facing away from the middle of the window first. */
export function tileCardTops(target: DOMRect, cardHeight: number, windowHeight: number): number[] {
  const above = target.top - 12 - cardHeight;
  const below = target.bottom + 12;
  return target.top + target.height / 2 >= windowHeight / 2 ? [above, below] : [below, above];
}

/** Find a map edge, or else a place right beside one of `panels`, that covers none of `rects` with the card's top at `top`. */
export function cardEdgePosition(rects: DOMRect[], cardWidth: number, cardHeight: number, windowWidth: number, top: number, panels: DOMRect[] = []): number | null {
  const beside = panels.flatMap((r) => [r.right + 12, r.left - 12 - cardWidth]).filter((left) => left >= 16 && left <= windowWidth - cardWidth - 16);
  for (const left of [16, windowWidth - cardWidth - 16, ...beside]) {
    const free = rects.every((r) => left + cardWidth + 8 <= r.left || left >= r.right + 8 || top + cardHeight + 8 <= r.top || top >= r.bottom + 8);
    if (free) return left + cardWidth / 2;
  }
  return null;
}

export interface DialogBox { readonly left: number; readonly bottom: number; readonly width: number }
export interface PlacementBox { readonly left: number; readonly top: number; readonly width: number }

/** Explicit floating-card placement mode so geometry from a previous mode (e.g. a closed dialog) can never leak. */
export type AdvisorPlacement =
  | { readonly kind: 'hidden' }
  | { readonly kind: 'in-dialog'; readonly rect: DialogBox | null }
  | { readonly kind: 'in-placement'; readonly rect: PlacementBox | null }
  | { readonly kind: 'desktop'; readonly top: number | null; readonly left: number | null;
    /** Speaking as a bubble from the figure, drawn large, or small where the large one would cover what he is talking about. */ readonly beside?: 'large' | 'small'; /** A narrower bubble, where a panel is open. */ readonly slim?: boolean; /** A bubble without its “Only important tips” link, where it fits only without that row. */ readonly bare?: boolean; /** It may cover a city's banner, because the card would too. */ readonly loose?: boolean };

export type AdvisorPlacementMode = AdvisorPlacement['kind'];

export function derivePlacementMode(state: {
  hidden: boolean;
  hasSuggestion: boolean;
  hasModal: boolean;
  inPlacement: boolean;
}): AdvisorPlacementMode {
  if (state.hidden || !state.hasSuggestion) return 'hidden';
  if (state.hasModal) return 'in-dialog';
  if (state.inPlacement) return 'in-placement';
  return 'desktop';
}

export function initialPlacement(mode: AdvisorPlacementMode): AdvisorPlacement {
  switch (mode) {
    case 'hidden': return { kind: 'hidden' };
    case 'in-dialog': return { kind: 'in-dialog', rect: null };
    case 'in-placement': return { kind: 'in-placement', rect: null };
    case 'desktop': return { kind: 'desktop', top: null, left: null };
  }
}

export function placementEqual(a: AdvisorPlacement, b: AdvisorPlacement): boolean {
  if (a.kind !== b.kind) return false;
  switch (a.kind) {
    case 'hidden':
      return true;
    case 'in-dialog': {
      const br = (b as Extract<AdvisorPlacement, { kind: 'in-dialog' }>).rect;
      if (a.rect === br) return true;
      return !!a.rect && !!br && a.rect.left === br.left && a.rect.bottom === br.bottom && a.rect.width === br.width;
    }
    case 'in-placement': {
      const br = (b as Extract<AdvisorPlacement, { kind: 'in-placement' }>).rect;
      if (a.rect === br) return true;
      return !!a.rect && !!br && a.rect.left === br.left && a.rect.top === br.top && a.rect.width === br.width;
    }
    case 'desktop': {
      const bd = b as Extract<AdvisorPlacement, { kind: 'desktop' }>;
      return a.top === bd.top && a.left === bd.left && a.beside === bd.beside && !!a.slim === !!bd.slim && !!a.bare === !!bd.bare && !!a.loose === !!bd.loose;
    }
  }
}

export function placementStyle(placement: AdvisorPlacement, viewportHeight: number): CSSProperties | undefined {
  switch (placement.kind) {
    case 'hidden':
      return undefined;
    case 'in-dialog':
      return placement.rect
        ? { left: placement.rect.left, bottom: viewportHeight - placement.rect.bottom, width: placement.rect.width }
        : undefined;
    case 'in-placement':
      return placement.rect
        ? { left: placement.rect.left, top: placement.rect.top, bottom: 'auto', width: placement.rect.width }
        : undefined;
    case 'desktop':
      if (placement.top === null && placement.left === null) return undefined;
      return {
        ...(placement.top !== null ? { top: placement.top, bottom: 'auto' } : {}),
        ...(placement.left !== null ? { left: placement.left, transform: 'translateX(-50%)' } : {}),
      };
  }
}

// The ring checks the centre. A promotion can pass that check while its effect is below the fold.
// Reveal the whole control once, after the dock and its scroll hint have taken their space.
function revealDockControl(el: HTMLElement, area: HTMLElement): boolean {
  const box = area.getBoundingClientRect();
  const header = area.querySelector('.cp-head');
  const top = header && !header.contains(el) ? header.getBoundingClientRect().bottom : box.top + area.clientTop;
  const bottom = box.top + area.clientTop + area.clientHeight;
  const rect = el.getBoundingClientRect();
  if (rect.height > bottom - top) return false;
  if (rect.top < top || rect.bottom > bottom) {
    area.scrollTop += rect.top < top ? Math.floor(rect.top - top) : Math.ceil(rect.bottom - bottom);
  }
  const visible = el.getBoundingClientRect();
  return visible.top >= top - 1 && visible.bottom <= bottom + 1;
}

export function AdvisorRing({ target, still, placed, onTargetKind, onDockOverflow }: {
  target: AdvisorTarget; still: boolean; placed?: boolean;
  onTargetKind?: (kind: TargetAnchorKind) => void;
  onDockOverflow?: () => void;
}) {
  const [rect, setRect] = useState<ReturnType<typeof targetRect>>(null);
  // Switching wounded units can keep the same Heal target while the panel changes under it.
  const panelSelection = useGame((s) => target?.kind === 'control' && PANEL_CONTROLS.has(target.name)
    ? s.selection : null);
  const onKindRef = useRef(onTargetKind);
  onKindRef.current = onTargetKind;
  useEffect(() => {
    if (!target) { setRect(null); onKindRef.current?.('default'); return; }
    // Null, not '': a new target whose first measure finds nothing (a tile under a panel) must still clear the old ring.
    let frame = 0, scroll = 0, last: string | null = null, lastKind: TargetAnchorKind | null = null, marked: HTMLElement | null = null, jumped = false;
    const askedAt = performance.now(), taken = mapTaken();
    const measure = () => {
      // A control that only shows on hover (a technology's +) stays shown while the advisor points at it.
      const el = target.kind === 'control' && target.name === 'queueTech' ? targetElement(target) : null;
      if (el !== marked) { marked?.removeAttribute('data-advisor-target'); el?.setAttribute('data-advisor-target', ''); marked = el; }
      const next = targetRect(target);
      const key = next ? `${next.x},${next.y},${next.width},${next.height},${next.inset},${next.inTip},${next.points}` : '';
      if (key !== last) { last = key; setRect(next); }
      // A side panel can stand over the tile: bring it out once, as the step arrives, never once the player has pressed on the map or moved it.
      if (mapTaken() !== taken || mapPressed()) jumped = true;
      const waited = performance.now() - askedAt;
      if (target.kind === 'tile' && !next && !jumped && waited > 800 && waited < 1500 && tileInWindow(target.hex)) {
        jumped = true;
        quietly(() => useGame.getState().jumpTo(target.hex, true));
      }
      const kind = target.kind === 'control' ? targetAnchorKind(targetElement(target)) : 'default';
      if (kind !== lastKind) {
        // The same step can go on at another control, on the page the last one opened: that one may be cut off in its turn.
        if (lastKind !== null && target.kind === 'control') { window.clearTimeout(scroll); scroll = window.setTimeout(bringIntoView, 150); }
        lastKind = kind; onKindRef.current?.(kind);
      }
      // The map camera can glide and pan; follow it on every frame.
      frame = requestAnimationFrame(measure);
    };
    measure();
    // A build card or technology further down its list is brought into view inside its own panel.
    const bringIntoView = () => {
      if (target.kind !== 'control') return;
      const el = targetElement(target), r = el?.getBoundingClientRect();
      if (onDockOverflow && el) {
        const area = el.closest<HTMLElement>('.unit-panel-body, .city-panel');
        if (area) {
          if (!revealDockControl(el, area)) onDockOverflow();
          return;
        }
      }
      // A tree node, a build row or a button in the side panel can sit cut off at the edge of its own scroll area while still inside the window. Its ring needs room below it too (#4903).
      const box = el?.closest('.tree-scroll, .city-panel, .ep-body')?.getBoundingClientRect();
      const clipped = !!box && !!r && (r.top < box.top || r.bottom + RING_GAP > box.bottom || r.left < box.left || r.right > box.right);
      if (el && r && (r.top < 0 || r.bottom > innerHeight || clipped || !targetRect(target))) el.scrollIntoView({ block: clipped ? 'nearest' : 'center', inline: 'nearest' });
    };
    scroll = window.setTimeout(bringIntoView, 150);
    return () => {
      cancelAnimationFrame(frame);
      window.clearTimeout(scroll);
      marked?.removeAttribute('data-advisor-target');
    };
  }, [panelSelection, onDockOverflow, target?.kind, target?.kind === 'tile' ? `${target.hex.q},${target.hex.r}` : target?.kind === 'control' ? `${target.name}:${target.value}` : '']);
  if (!rect) return null;
  return <div className={`advisor-ring${rect.tile ? ' map-target' : ''}${rect.inset ? ' advisor-ring--inset' : ''}${rect.inTip ? ' advisor-ring--tip' : ''}${placed ? ' advisor-ring--place' : ''}${still ? ' still' : ''}`} data-testid="advisor-ring" aria-hidden="true"
    style={{ left: rect.x, top: rect.y, width: rect.width, height: rect.height }}>
      {/* On the 3D table the ring lies along the tile's own edges, in px. */}
      {rect.points && <svg width="100%" height="100%" overflow="visible">
        {placed && <polygon points={rect.points} fill="rgba(255, 250, 232, 0.24)" stroke="rgba(24, 18, 8, 0.85)" strokeWidth="8" />}
        <polygon points={rect.points} fill="none" stroke="currentColor" strokeWidth={placed ? 4.5 : 4} strokeLinejoin="round" />
      </svg>}
      {rect.tile && !rect.points && <svg viewBox="0 0 100 100" width="100%" height="100%" preserveAspectRatio="none">
        {placed && <polygon points="50,3 97,26 97,74 50,97 3,74 3,26" fill="rgba(255, 250, 232, 0.24)" stroke="rgba(24, 18, 8, 0.85)" strokeWidth="11" />}
        <polygon points="50,3 97,26 97,74 50,97 3,74 3,26" fill="none" stroke="currentColor" strokeWidth={placed ? 6 : 5} />
      </svg>}
    </div>;
}

/** A drag counts once it is over. */
const tableViewOf = ({ stance, held }: { stance: Stance | null; held?: Stance }) => (stance ? (isNormal(held ?? stance) ? 'normal' : 'moved') : undefined);

/** Stable identity for the active game: online `gameId` for remote games, else the local campaign id. */
export function advisorGameKey(
  client: (Pick<GameClient, 'kind'> & { gameId?: string | null }) | null,
  campaignId = currentCampaign(),
): string | null {
  if (client?.kind === 'remote') {
    return typeof client.gameId === 'string' && client.gameId.length > 0 ? `online:${client.gameId}` : null;
  }
  return campaignId ? `campaign:${campaignId}` : null;
}

/** Count the routine steps this player does themselves, so the advisor stops pointing at them once they are known. */
function usePractice(gameKey: string | null) {
  const view = useGame((s) => s.views?.[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const ready = useGame((s) => !!s.ready[s.seat]);
  const techOpen = useGame((s) => s.techOpen);
  const practise = useAdvisor((s) => s.practise);
  const markSeen = useAdvisor((s) => s.markSeen);
  const diplomacyTakeover = useGame((s) => s.diplomacyTakeover);
  const section = useEmpirePanel((s) => (s.shown ? s.section : null)), comparing = useGame((s) => !!s.marketDraft) && section === 'Trade';
  const pings = useGame((s) => s.pings);
  const airHealing = useGame((s) => (view ? s.airHeld[view.me]?.healing?.length ?? 0 : 0));
  const overlays = useOverlays();
  const tableView = useStance(tableViewOf), tableMoved = useRef(false);
  const turn = view?.turn;
  useEffect(() => {
    if (!view) return;
    if (section === 'Cities') markSeen('cities', view.turn);
    if (diplomacyTakeover || section === 'Diplomacy') markSeen('diplomacy', view.turn);
    if (comparing) markSeen('quickTrade', view.turn);
    if (overlays.yields) markSeen('mapYields', view.turn);
    if (pings.some((ping) => ping.from === view.me && ping.turn === view.turn)) markSeen('teamPing', view.turn);
    // Heal on an aircraft is a client hold, not an order, so discoveriesUsed cannot see it.
    if (airHealing > 0 && !useAdvisor.getState().seen.includes('airHeal')) markSeen('airHeal', view.turn);
  }, [diplomacyTakeover, section, comparing, overlays.yields, pings, view, markSeen, airHealing]);
  // Turning or tilting the 3D map and putting it back is all its lesson teaches. A player who does it unasked needs no lesson.
  useEffect(() => {
    const asked = useAdvisor.getState().showing === 'tableView';
    if (view && (tableView === 'normal' ? tableMoved.current : tableView === 'moved' && !tableMoved.current && !asked)) markSeen('tableView', view.turn);
    tableMoved.current = tableView === 'moved';
  }, [tableView, view, markSeen]);
  // Record previous-turn endTurn bookkeeping before current-turn orders so turnPractised keeps the current turn's guard.
  const lastTurn = useRef<{ gameKey: string | null; turn: number } | undefined>(undefined);
  useEffect(() => {
    if (turn === undefined) return;
    if (ready) practise(['endTurn'], turn);
    else if (lastTurn.current && lastTurn.current.gameKey === gameKey && turn > lastTurn.current.turn) {
      practise(['endTurn'], lastTurn.current.turn);
    }
    lastTurn.current = { gameKey, turn };
  }, [turn, ready, gameKey, practise]);
  useEffect(() => {
    if (!view || !orders?.length) return;
    const kinds = orders.filter((_, i) => !errors?.some((e) => e.index === i)).map((o) => practiceKind(o, view)).filter((k): k is PracticeKind => k !== null);
    if (kinds.length) practise(kinds, view.turn);
    for (const id of discoveriesUsed(orders.filter((_, i) => !errors?.some((e) => e.index === i)))) {
      if (!useAdvisor.getState().seen.includes(id)) markSeen(id, view.turn);
    }
  }, [orders, errors, view, practise, markSeen]);
  const researchWasOpen = useRef(false);
  useEffect(() => {
    if (researchWasOpen.current && !techOpen && turn !== undefined && orders?.some((o) => o.type === 'SetResearch' || o.type === 'SetResearchQueue' || o.type === 'SetResearchGoal') && view && researchChosen(orders, view.research)) practise(['closeResearch'], turn);
    researchWasOpen.current = techOpen;
  }, [techOpen]);
}

/**
 * The bubble's place beside the figure: where it is while that is clear, else the nearest clear one. He stands smaller where
 * his full size would cover what he is talking about. Null where neither fits: the card then finds a place by itself.
 */
function besideHim(el: HTMLElement, box: DOMRect, subject: DOMRect[], clear: DOMRect[], was: { beside?: 'large' | 'small'; slim?: boolean; bare?: boolean }, moving: boolean): { at: DOMRect; size: 'large' | 'small'; slim: boolean; bare: boolean } | null {
  const screen = readScreen();
  if (!screen || moving && !was.beside) return null;
  const men = (['large', 'small'] as const).flatMap((size) => {
    const man = stageLayout(size === 'large' ? 'speak' : 'rest', screen).figure;
    return man && !cardCovers(subject, new DOMRect(man.left + man.width * 0.15, man.top, man.width * 0.85, man.height)) ? [{ size, man }] : [];
  });
  const now = men.find((m) => m.size === was.beside)?.man;
  if (now && box.left >= 12 && box.top >= 64 && box.bottom <= screen.foot - 4 && box.right <= now.left && now.left - box.right < 140 && !cardCovers(clear, box)) return { at: box, size: was.beside!, slim: !!was.slim, bare: !!was.bare };
  // A bubble is wider and lower than the card, so it is measured as one.
  const classes = el.className, sizes = [false, true].flatMap((bare) => [false, true].map((slim) => {
    el.classList.add('beside'); el.classList.toggle('slim', slim); el.classList.toggle('bare', bare);
    return { bare, slim, width: el.offsetWidth, height: el.offsetHeight };
  }));
  el.className = classes;
  // The link goes before the words have to leave his side.
  for (const bare of [false, true]) for (const { size, man } of men) for (const { slim, width, height } of sizes.filter((s) => s.bare === bare))
    for (const at of bubbleSpots(man, screen.dock, screen.foot, width, height)) if (!cardCovers(clear, at)) return { at, size, slim, bare };
  return null;
}

export function Advisor() {
  const card = useRef<HTMLElement>(null);
  const touch = useCoarsePointer();
  const touchQueue = useCoarsePointer(true);
  const [liveAnchorKind, setLiveAnchorKind] = useState<TargetAnchorKind | null>(null);
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const selection = useGame((s) => s.selection);
  const mode = useGame((s) => s.mode);
  const pingArmed = useGame((s) => s.pingMode);
  const techOpen = useGame((s) => s.techOpen);
  const report = useGame((s) => s.report);
  const reportHistory = useGame((s) => s.reportHistory);
  const client = useGame((s) => s.client);
  const animationsOn = useCombatFx((s) => s.enabled);
  // An answer the player asked for is pointing at something: one ring at a time.
  const pointing = useAsk((s) => !!s.ring);
  const gamePaused = useGame((s) => isPaused(s.net));
  // While pinning, a map click pins a tile, so a lesson that asks for one would mislead.
  const paused = useGame((s) => s.pinMode || !!s.busy || !!s.endTurnConfirmation || (s.reportOpen && !(s.techOpen && hasHeldReportRequest(s))) || !!s.ready[s.seat] ||
    (s.client?.kind === 'remote' && s.net?.conn !== 'open'));
  const [blockingOverlay, setBlockingOverlay] = useState(false);
  const [openChip, setOpenChip] = useState<string | null>(null);
  useEffect(() => {
    const check = () => {
      setBlockingOverlay(!!document.querySelector('[data-game-overlay]:not([data-dismissible])'));
      setOpenChip(openMarketChip());
    };
    check();
    const observer = new MutationObserver(check);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-game-overlay', 'data-dismissible', 'open'] });
    const unsubscribe = useGame.subscribe(check);
    return () => { observer.disconnect(); unsubscribe(); };
  }, []);
  const place = useGame((s) => s.place);
  const placingTile = place?.intent === 'tile' ? place.city : null;
  const placingBuild = place && place.intent !== 'tile' ? { city: place.city, building: place.building } : null;
  const guideOpen = useGuide((s) => s.open);
  const { active: celebration, holding } = useCelebration();
  // The turn's Losses card sits where the advisor's card does: it stands down until the card is closed.
  const lossesShown = useLossesShown((s) => s.shown);
  // Choosing a mission's city is a question of its own: the card stands down until it is answered, as the moments do.
  const pickingMission = useMissionsUi((s) => !!s.picking);
  // Your fights playing one at a time (#2097): the card would cover the playback strip and its Skip.
  const fightsPlaying = useFightsPlaying();
  const { enabled, importantOnly, setImportantOnly, seen, turnSkipped, practice, tips, locks, discoveryTurn, gameKey: advisorGame, lastObservedTurn, markSeen, skip, noteTip, noteSurplusOpened, observeGame } = useAdvisor();
  // Establish game scope before practice/discovery effects run so switching with restored orders records into the new game.
  const gameKey = advisorGameKey(client);
  const awaitingGameSync = Boolean(view && (lastObservedTurn === null || gameKey !== advisorGame || isNewGameScope({ gameKey: advisorGame, lastObservedTurn, discoveryTurn, tips }, view.turn, gameKey)));
  useLayoutEffect(() => { if (view) observeGame(view, gameKey); }, [view, gameKey, awaitingGameSync, observeGame]);
  usePractice(gameKey);
  const overlays = useOverlays();
  const tableView = useStance(tableViewOf), empireOpened = useGame(empireOpenIn), empireReady = useEmpire((s) => s.ready), empire = useEmpire((s) => s.empire);
  const panelShown = useEmpirePanel((s) => s.shown), panelBeside = useEmpirePanel((s) => s.beside);
  const section = useEmpirePanel((s) => (s.shown ? s.section : null)), activeSection = useEmpirePanel((s) => (s.shown || s.beside ? s.section : null));
  const sections = section ? sectionsNow(section, empireOpened) : undefined;
  const ticket = useGame((s) => s.marketDraft?.kind ?? null), ticketShown = (panelBeside || empire) && activeSection === 'Trade';
  // Touch skips the welcome card; record it seen right away so later lessons and Return ownership stay in sync.
  useEffect(() => {
    if (touch && enabled && view?.turn === 1 && !seen.includes('welcome')) markSeen('welcome');
  }, [touch, enabled, view?.turn, seen, markSeen]);
  const [, refreshPlan] = useState(0);
  useEffect(() => {
    if (!view || !enabled || loadedWasmModule()) return;
    let active = true;
    void loadWasmModule().then(() => { if (active) refreshPlan((n) => n + 1); }).catch(() => { /* Basic guidance remains available. */ });
    return () => { active = false; };
  }, [view, enabled]);
  // The Empire view is introduced with his tips off too: he is here for that, and no longer.
  const talking = useAsk((s) => s.talking), intro = useEmpireIntro(view, touch), on = enabled || !!intro || talking === 'audience';
  const takenOver = blockingOverlay || guideOpen || holding || !!celebration || lossesShown || fightsPlaying || pickingMission || !on || !view || view.finished;
  const hidden = paused || takenOver || !view;
  const canAsk = useCanAsk();
  const turnLabel = document.querySelector<HTMLElement>('.seatbar .cta-label')?.textContent?.trim()
    ?? document.querySelector<HTMLElement>('[data-advisor-target="turn-next"]')?.getAttribute('aria-label')?.replace(/^Next decision: /, '') ?? undefined;
  // Nothing to plan while the card is hidden (a takeover, the Guide, a paused game) or before observeGame resets a switched game's history.
  const hostQuote = useAdvisorQuotes(view);
  const advice = view && enabled && !hidden && !awaitingGameSync ? advisorSuggestion({ view, orders: orders[seat] ?? [], errors: errors[seat], selection,
    humans: humans.length, remote: client?.kind === 'remote', paused: gamePaused, canPing: useGame.getState().canPing(), pingArmed, openChip, openTradeGood: ticketShown ? ticket : null, canSuggestDeal: canQuoteDeal(client), dealPrice: (team, kind) => dealPrice(client, view, acceptedOrders(orders[seat] ?? [], errors[seat]), team, kind, hostQuote), discoveryTurn, importantOnly, yieldsVisible: overlays.yields, tableView: sections ? undefined : tableView, empireAvailable: empireReady && empireOpened, sections, touch, touchQueue, techOpen, mode, turnLabel, placingTile, placingBuild, local: useGame.getState(),
    researchQueueDrained: report?.events[seat]?.some((event) => event.type === 'ResearchQueueAdvanced' && event.player === view.me && event.next === null),
    events: report?.turn === view.turn - 1 ? report.events[seat] : [],
    eraUp: eraEntryFromReport(report, view, seat, reportHistory),
    // This turn's surprise wars count (#2099), so the reason line states real odds on the turn War is declared.
    forecast: client ? warForecast(client, view, orders[seat] ?? []).forecast : undefined }, seen,
    itemsForTurn(turnSkipped, view.turn), practice, tips, locks) : null;
  // While map placement is open, only the suggestion guiding that placement keeps showing (its current step rings the tile).
  const placeStep = (a: typeof advice) => a?.steps[a.current]?.target?.kind === 'tile';
  const suggestion = placingTile !== null
    ? (advice?.tip && advice.current >= 2 && placeStep(advice) ? advice : null)
    : placingBuild !== null
      ? (advice?.id === `city:${placingBuild.city}` && placeStep(advice) ? advice : null)
      : advice;
  const activeStep = suggestion?.steps[suggestion.current];
  // Its way to the market stood in the chip's tip. In the Empire view that opens the material in Trade, and the lesson has done its work.
  // The `surplus` tip stays visible beside the open Trade panel so its step can point at Sell (#5401).
  const learned = suggestion && ticket && panelShown && section === 'Trade' && ['stockpiles', 'works', 'keepStock'].includes(suggestion.id)
    && suggestion.steps.some((step) => step.target?.kind === 'control' && step.target.value === ticket) ? suggestion.id : null;
  useEffect(() => { if (learned && view) markSeen(learned, view.turn); }, [learned]); // eslint-disable-line react-hooks/exhaustive-deps
  const stepTargetKey = activeStep?.target?.kind === 'control' ? `${activeStep.target.name}:${activeStep.target.value ?? ''}` : activeStep?.target?.kind === 'tile' ? `${activeStep.target.hex.q},${activeStep.target.hex.r}` : '';
  useEffect(() => { setLiveAnchorKind(null); }, [stepTargetKey]);
  // While he talks his card is off the screen, so nothing counts as shown.
  // Nor while he is about to step forward for a big moment.
  const big = view && !hidden && !awaitingGameSync && !techOpen && !place && !talking
    ? enabled && bigMoment(view, tips, report?.turn === view.turn - 1 ? report.events[seat] ?? [] : []) || (momentShown(tips, view.turn) ? null : intro) : null;
  const [waited, setWaited] = useState<string | null>(null);
  const bigId = big && `${view!.turn}:${big.id}`, forward = bigId !== null && bigId !== waited;
  useEffect(() => {
    if (!big || !forward) return;
    // Once the turn has settled: whatever it opens with comes first. Where he has no room, the everyday card goes on.
    const step = window.setTimeout(() => {
      const screen = readScreen();
      if (screen && stageLayout('audience', screen).panel.width >= (big === intro ? 400 : 520)) openAsk('advice', big); else setWaited(bigId);
    }, 700), give = window.setTimeout(() => setWaited(bigId), 1000);
    return () => { window.clearTimeout(step); window.clearTimeout(give); };
  }, [bigId, forward]);
  const carded = !hidden && !talking && !forward;
  const tipKey = carded && suggestion?.tip ? suggestion.id.slice('tip:'.length) : null;
  // A support tip's last step points at the city, which the unit panel and the card can cover: bring it to the free map.
  const supportCity = carded && suggestion?.id.startsWith('tip:support:') && suggestion.current === 1 ? suggestion.steps[1]?.target : null;
  useEffect(() => { if (supportCity?.kind === 'tile') useGame.getState().jumpTo(supportCity.hex); }, [supportCity?.kind === 'tile' ? `${supportCity.hex.q},${supportCity.hex.r}` : null]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (tipKey && view) noteTip(tipKey, view.turn); }, [tipKey, view?.turn, noteTip]);
  const showing = carded && suggestion ? suggestion.id : null;
  // Once per game on desktop (>= 960 px mouse), quietly open Trade beside the map 700 ms after the surplus card settles (#5401).
  const surplusAutoReady = Boolean(view && carded && suggestion?.id.startsWith('tip:surplus:') && canAutoOpenSurplusTrade({
    suggestionId: suggestion.id,
    carded,
    importantOnly,
    touch,
    viewportWidth: window.innerWidth,
    selection,
    mode,
    techOpen,
    placing: !!place,
    panelOpen: panelBeside || panelShown,
    empireOpen: empire,
    decisions: pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], useGame.getState()),
    tips,
    turn: view.turn,
    disabledByFixture: !!(globalThis as { __legatumSurplusAutoOpenOff?: boolean }).__legatumSurplusAutoOpenOff,
  }));
  useEffect(() => {
    if (!surplusAutoReady || !view) return;
    const turn = view.turn;
    const timer = window.setTimeout(() => {
      const s = useGame.getState(), liveView = s.views?.[s.seat];
      if (!liveView || liveView.turn !== turn) return;
      const liveOrders = s.orders[s.seat] ?? [], liveErrors = s.errors[s.seat] ?? [];
      const liveAccepted = acceptedOrders(liveOrders, liveErrors);
      const panel = useEmpirePanel.getState(), adv = useAdvisor.getState();
      const allowed = canAutoOpenSurplusTrade({
        suggestionId: adv.showing,
        carded: !adv.quiet && !!adv.showing,
        importantOnly: adv.importantOnly,
        touch,
        viewportWidth: window.innerWidth,
        selection: s.selection,
        mode: s.mode,
        techOpen: s.techOpen,
        placing: !!s.place,
        panelOpen: panel.beside || panel.shown,
        empireOpen: useEmpire.getState().empire,
        decisions: pendingDecisions(liveView, liveOrders, liveErrors, s),
        tips: adv.tips,
        turn: liveView.turn,
        disabledByFixture: !!(globalThis as { __legatumSurplusAutoOpenOff?: boolean }).__legatumSurplusAutoOpenOff,
      });
      if (!allowed) return;
      const offer = surplusOffer(liveView, liveAccepted, liveOrders);
      if (!offer || adv.showing !== `tip:surplus:${offer.kind}`) return;
      noteSurplusOpened(liveView.turn);
      showGood(offer.kind, 'sell', offer.amount, { quiet: true });
    }, 700);
    return () => window.clearTimeout(timer);
  }, [surplusAutoReady, view?.turn, suggestion?.id, touch, noteSurplusOpened]);
  // Closing the Trade panel also dismisses the surplus card so one close action closes both (#5401).
  // Clearing autoOpened whenever the surplus card disappears (sale, dismissal, or new turn) restores
  // the normal Return guard on the open panel in gameplayKeys.ts.
  const openSurplus = useRef<{ id: string; turn: number } | null>(null);
  const autoOpened = useEmpirePanel((s) => !!s.autoOpened);
  useEffect(() => {
    const showingSurplusInTrade = Boolean(view && carded && suggestion?.id.startsWith('tip:surplus:') && panelBeside && activeSection === 'Trade');
    if (showingSurplusInTrade && (!openSurplus.current || openSurplus.current.turn === view!.turn)) {
      openSurplus.current = { id: suggestion!.id, turn: view!.turn };
      return;
    }
    if (autoOpened) useEmpirePanel.setState({ autoOpened: false });
    if (!panelBeside && openSurplus.current) {
      const closed = openSurplus.current;
      openSurplus.current = null;
      if (view && closed.turn === view.turn) skip(closed.id, view.turn);
      return;
    }
    if (openSurplus.current) openSurplus.current = null;
  }, [panelBeside, activeSection, autoOpened, carded, suggestion?.id, view?.turn, skip]);
  const tileTarget = carded && activeStep?.target?.kind === 'tile' ? activeStep.target.hex : null;
  useEffect(() => { useAdvisor.setState({ showing, tileTarget }); return () => useAdvisor.setState({ showing: null, tileTarget: null }); }, [showing, tileTarget?.q, tileTarget?.r]); // eslint-disable-line react-hooks/exhaustive-deps
  // What the player may ask about. It outlasts the card while something covers it, so the command bar opens on it.
  useEffect(() => {
    if (!hidden) useAsk.setState({ advice: suggestion && askable(suggestion) && saysMore(suggestion) ? { at: turnOf(useGame.getState()), said: suggestion } : null });
  });
  useEffect(() => { useAdvisor.setState({ quiet: hidden }); return () => useAdvisor.setState({ quiet: true }); }, [hidden]);
  const [modal, setModal] = useState<HTMLDialogElement | null>(null);
  useEffect(() => {
    if (!techOpen) { setModal(null); return; }
    // Research loads lazily: techOpen can change before its dialog exists. Follow the actual
    // top-layer element so guidance never remains behind the full-screen takeover.
    const sync = () => setModal(document.querySelector<HTMLDialogElement>('dialog.tech-modal[open]'));
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['open'] });
    return () => observer.disconnect();
  }, [techOpen]);
  const inPlacement = !!placingBuild && !modal;
  const placementMode = derivePlacementMode({ hidden, hasSuggestion: !!suggestion, hasModal: !!modal, inPlacement });
  const held = suggestion?.garrisonAt;
  const stepKey = `${placementMode}:${suggestion?.id ?? ''}:${suggestion?.current ?? -1}${held ? `:${held.q},${held.r}` : ''}`;
  // The step whose card has its place. Before that the card is not drawn: it never opens in one place and moves to another.
  const [settled, setSettled] = useState<string | null>(null);
  const arrived = useRef<{ key: string; at: number; done?: boolean } | null>(null);
  // Out of sight while it would cover the card of a tile the player tapped (#5261). It keeps its place for when that card closes.
  const [aside, setAside] = useState(false);
  // The step that says only what to do next, because on a touch screen the whole card would cover what it is about or a panel.
  // “Why?” opens the rest. Measured afresh for each step and each kind of pointer.
  const [cut, setCut] = useState<{ open: boolean } | null>(null), shortened = touch && !!cut, brief = shortened && !cut.open;
  useLayoutEffect(() => { setCut(null); }, [stepKey, touch]);
  const [placement, setPlacement] = useState<AdvisorPlacement>(() => initialPlacement(placementMode));
  // Measure the full card once per layout. Measuring the strip as a new candidate would
  // immediately make the collision disappear and alternate between the two layouts.
  const [foot, setFoot] = useState<{ key: string; rect: PlacementBox; expanded: boolean } | null>(null);
  const showFullCard = useCallback(() => setFoot(null), []);
  const decided = useRef('');
  const tried = useRef('');
  const compact = foot && !foot.expanded && placementMode === 'desktop';
  const committedPlacement = useRef<AdvisorPlacement>(placement);
  const lastPlacementKey = useRef<{ key: string; modal: HTMLDialogElement | null }>({ key: '', modal: null });
  // The card that last nudged the map to show the units it names: once per card and screen edge, so the player keeps the camera.
  const panned = useRef<string | null>(null);
  // Where the map's camera was last seen, and when it last moved.
  const moved = useRef<{ camera: string | null; at: number }>({ camera: null, at: -Infinity });
  // When the current card first showed at this edge: the nudge comes only then, never while the player is panning later.
  const shownAt = useRef<{ id: string; at: number } | null>(null);
  useLayoutEffect(() => {
    const commit = (next: AdvisorPlacement) => {
      if (!placementEqual(committedPlacement.current, next)) {
        committedPlacement.current = next;
        setPlacement(next);
      }
    };
    if (placementMode !== 'desktop') {
      decided.current = '';
      if (foot) setFoot(null);
    }
    const resetBaseline = lastPlacementKey.current.key !== stepKey || lastPlacementKey.current.modal !== modal;
    lastPlacementKey.current = { key: stepKey, modal };
    if (placementMode === 'hidden') {
      // Hidden clears stale geometry.
      commit(initialPlacement(placementMode));
      return;
    }
    if (!suggestion) return;
    let activeBaseline: AdvisorPlacement = resetBaseline ? initialPlacement(placementMode) : committedPlacement.current;
    if (activeBaseline.kind !== placementMode) activeBaseline = initialPlacement(placementMode);
    let frame = 0;
    const measure = () => {
      const el = card.current;
      // The bubble's opening movement is not a change of size.
      if (el?.getAnimations?.().length) { frame = requestAnimationFrame(measure); return; }
      if (!el) { arrived.current = null; setSettled(null); }
      else if (arrived.current?.key !== stepKey) arrived.current = { key: stepKey, at: performance.now() };
      // An overlap of up to 4 px hides nothing worth reading.
      const own = el?.getBoundingClientRect();
      setAside(!!own && placementMode === 'desktop' && cardCovers(tappedCards(), new DOMRect(own.x + 4, own.y + 4, own.width - 8, own.height - 8)));
      let nextPlacement: AdvisorPlacement = activeBaseline;
      if (placementMode === 'in-dialog' && modal) {
        const r = modal.getBoundingClientRect();
        nextPlacement = { kind: 'in-dialog', rect: { left: r.left, bottom: r.bottom, width: r.width } };
      } else if (placementMode === 'in-placement') {
        const placePanel = document.querySelector<HTMLElement>('[data-testid="city-placement"]');
        const r = placePanel?.getBoundingClientRect();
        if (r && r.width > 0) {
          const h = el?.getBoundingClientRect().height || 42;
          const top = r.bottom + 8 + h <= innerHeight ? Math.round(r.bottom + 8) : Math.max(8, Math.round(r.top - h - 8));
          nextPlacement = { kind: 'in-placement', rect: { left: r.left, top, width: r.width } };
        } else {
          nextPlacement = { kind: 'in-placement', rect: null };
        }
      } else if (placementMode === 'desktop' && el) {
        const curTop = activeBaseline.kind === 'desktop' ? activeBaseline.top : null;
        const curLeft = activeBaseline.kind === 'desktop' ? activeBaseline.left : null;
        const box = el.getBoundingClientRect();
        const step = suggestion.steps[suggestion.current];
        // What the words keep clear of: for a control, its ring. His figure and the strip keep clear of the control itself.
        let target: DOMRect | null = null, control: DOMRect | null = null;
        if (step?.target?.kind === 'control') {
          const el = targetElement(step.target);
          control = el?.getBoundingClientRect() ?? null;
          target = el && widestRing(el);
        }
        else if (step?.target?.kind === 'tile') {
          const p = tileOnScreen(step.target.hex);
          if (p) target = tileCardBlocker(p.x, p.y, p.radius);
        }
        const panel = selection && step && suggestion.id !== 'welcome' && !touch && innerWidth >= 700 && innerWidth <= 960
          ? document.querySelector<HTMLElement>('.game:not(.desk-game) .left-dock > :is(.unit-panel, .city-panel)') : null;
        const column = panel?.getBoundingClientRect().width ? panel.parentElement?.getBoundingClientRect() : null;
        // The strip reserves 64px plus an 8px gap. Compare the original dock bounds even while shortened.
        const bottom = column ? column.bottom + (compact ? 72 : 0) : 0;
        const layout = column ? [stepKey, stepTargetKey, selection?.kind, selection?.id, innerWidth, innerHeight,
          column.left, column.top, column.width, bottom].join(':') : '';
        if (foot && foot.key !== layout) {
          decided.current = '';
          tried.current = '';
          setFoot(null);
          return;
        }
        if (compact) {
          const line = el.querySelector<HTMLElement>('.advisor-step')!;
          const text = line.querySelector('strong')!;
          // A list control scrolls into the shortened panel once, as usual. A map target cannot.
          const inside = step?.target?.kind === 'control' && panel?.contains(targetElement(step.target));
          if (box.height > 64 || line.scrollWidth > line.clientWidth || text.offsetHeight > 2 * parseFloat(getComputedStyle(text).lineHeight) + 1
              || (target && !inside && cardCovers([control ?? target], box))) {
            setFoot(null);
            return;
          }
          frame = requestAnimationFrame(measure);
          return;
        }
        let selectedTile: DOMRect | null = null;
        if (selection) {
          const entity = selection.kind === 'unit' ? view?.units.find((u) => u.id === selection.id) : selection.kind === 'city' ? view?.cities.find((c) => c.id === selection.id)
            : selection.kind === 'camp' && view ? { pos: campHex(view, selection.id) } : null;
          const p = entity && tileOnScreen(entity.pos);
          if (p) selectedTile = new DOMRect(p.x - p.radius, p.y - p.radius, 2 * p.radius, 2 * p.radius);
        }
        // The tile an open touch or site card describes. Not the card itself: it makes way for this one, and the two would chase each other.
        const inspected = useMapTouch.getState().touchInfo?.hex;
        const inspectedAt = inspected && tileOnScreen(inspected);
        const inspectedTile = inspectedAt ? new DOMRect(inspectedAt.x - inspectedAt.radius, inspectedAt.y - inspectedAt.radius, 2 * inspectedAt.radius, 2 * inspectedAt.radius) : null;
        // The garrison lesson points at Diplomacy, but its held city must remain visible too.
        const heldAt = suggestion.garrisonAt && tileOnScreen(suggestion.garrisonAt);
        const heldTile = heldAt ? tileCardBlocker(heldAt.x, heldAt.y, heldAt.radius) : null;
        // Also keep clear of the map tools and the player's own cities with their banners (drawn above the tile).
        const tools = document.querySelector('.map-lenses')?.getBoundingClientRect() ?? null;
        // The docked Settle legend floats above the bar and is outside the bar's measured box.
        const legendBox = document.querySelector('.map-lenses[data-docked="true"] .lens-legend')?.getBoundingClientRect();
        const legend = legendBox && legendBox.width > 0 && legendBox.height > 0 ? legendBox : null;
        // What the connection banner says. (The advisor is hidden whenever its Rejoin and Leave show.)
        const connection = document.querySelector('.game .conn-banner')?.getBoundingClientRect() ?? null;
        // Live game feedback's recording state and its Pause button. The card tucks close under it (8 px, not 12), so on
        // the first turn it still fits above the capital instead of dropping over the units.
        const pill = document.querySelector('.lf-pill')?.getBoundingClientRect();
        const feedback = pill ? new DOMRect(pill.x, pill.y, pill.width, pill.height - 4) : null;
        const ownCities = (view?.cities ?? []).filter((c) => c.owner === view?.me).map((c) => tileOnScreen(c.pos))
          .filter((p): p is NonNullable<typeof p> => !!p).map((p) => new DOMRect(p.x - 1.3 * p.radius, p.y - 2.3 * p.radius, 2.6 * p.radius, 3.3 * p.radius));
        // Units the card names (an early war's enemy army) stay in view where they can, like the player's own cities.
        // A city it names keeps its whole banner (name, star and Build run right of the tile) in view.
        const ownAt = (h: { q: number; r: number }) => (view?.cities ?? []).some((c) => c.owner === view?.me && c.pos.q === h.q && c.pos.r === h.r);
        const named = (suggestion.keepClear ?? []).map((h) => ({ city: ownAt(h), p: tileOnScreen(h) })).filter((n): n is { city: boolean; p: NonNullable<typeof n.p> } => !!n.p)
          .map(({ city, p }) => city ? new DOMRect(p.x - 2.3 * p.radius, p.y - 2.3 * p.radius, 4.6 * p.radius, 3.3 * p.radius)
            : new DOMRect(p.x - p.radius, p.y - 1.6 * p.radius, 2 * p.radius, 2.6 * p.radius));
        // A step in the Victory race keeps the empires it is about in view: the strip of faces, and the open table.
        const inRace = step?.target?.kind === 'control' && (step.target.name === 'coalition' || step.target.name === 'rivalRow');
        const race = inRace ? [...document.querySelectorAll('.game .leader-ribbon, .game .lr-popover')].map((e) => e.getBoundingClientRect()) : [];
        const every = [target, ...race, selectedTile, inspectedTile, heldTile, tools, legend, connection, feedback, ...ownCities, ...named].filter((r): r is DOMRect => !!r && r.width > 0);
        const clearOf = (rects: DOMRect[]) => (top: number) => rects.every((r) => top + box.height + 8 <= r.top || top >= r.bottom + 8);
        // Keep the step target, the selection, and an open Settle legend and its controls visible.
        const isMust = (r: DOMRect) => r === target || race.includes(r) || r === selectedTile || r === inspectedTile || r === heldTile || r === legend || r === feedback || (legend !== null && r === tools);
        const home = 76;
        // The desktop frame's console runs along the foot: the card stays above it.
        const floor = innerHeight - box.height - 8 - (document.querySelector('.d-console')?.getBoundingClientRect().height ?? 0);
        // A tile target takes the side away from the middle of the window; other steps keep the usual slot.
        const tileToClear = step?.target?.kind === 'tile' ? target : heldTile;
        // Only a tile under the card's own column moves it out of the usual slot.
        const topsFor = (rects: DOMRect[]) => [...(tileToClear && rects.includes(tileToClear) ? tileCardTops(tileToClear, box.height, innerHeight) : []),
          home, ...rects.map((r) => r.bottom + 12), ...rects.map((r) => r.top - 12 - box.height)].filter((top) => top >= 64 && top <= floor);
        // No height clears every banner, the connection banner stands in the usual place, or in a narrow window the usual place covers a side panel: try either map edge, then beside an open panel.
        let nextLeft: number | null = null;
        // Judged for the CSS slot (the centre), not the card's current column, so it cannot flip back and forth.
        const inColumn = (rects: DOMRect[], left: number) => rects.filter((r) => r.right > left && r.left < left + box.width);
        // In the narrowest windows a card low in the centre would clip the turn button, so there the slot stops short of
        // it. A card that fits higher up keeps the centre: moving it would only cover more of an open panel.
        const dock = document.querySelector('.game .turn-action-dock')?.getBoundingClientRect();
        const centre = innerWidth / 2 - box.width / 2;
        const atCentre = inColumn(every, centre);
        const centreTop = topsFor(atCentre).find(clearOf(atCentre));
        const clipsDock = !!dock?.width && dock.left - 12 < centre + box.width && (centreTop === undefined || centreTop + box.height + 8 > dock.top);
        const slot = clipsDock ? dock.left - 12 - box.width : centre;
        const blockers = slot === centre ? atCentre : inColumn(every, slot);
        const must = blockers.filter(isMust);
        const options = topsFor(blockers);
        const cities = blockers.filter((r) => r !== tools);
        const best = options.find(clearOf(blockers)) ?? (legend ? undefined : options.find(clearOf(cities))) ?? options.find(clearOf(must))
          // With no room for all of them, what the step is about comes before the tile being read about.
          ?? options.find(clearOf(must.filter((r) => r !== inspectedTile)));
        let next = best === undefined || best === home ? null : Math.round(best);
        const fallback = new DOMRect(slot, next ?? home, box.width, box.height);
        // The banner stands in the usual place: a free edge of the map comes before a place further down, where the card could cover a unit.
        const underBanner = !!connection && inColumn([connection], slot).length > 0;
        const slotFits = (rects: DOMRect[]) => {
          const atSlot = inColumn(rects, slot);
          return !atSlot.length || !!topsFor(atSlot).find(clearOf(atSlot));
        };
        // The edges belong to the free map: never slide over the Victory race sidebar, This Turn, minimap, an open unit or city panel, or the connection banner.
        const panelElements = [...document.querySelectorAll('.game .leader-ribbon, .game .lr-popover, .game .sidebar-goal, .game .ms-side, .game .turn-action-dock, .game .turn-details, .game .empire-panel:not([aria-hidden="true"]), .d-rail, .minimap, .game .empire-switch, .unit-panel, .city-panel, .game .conn-banner')];
        const panels = panelElements.map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0);
        // The Victory race, the two map buttons and the Empire view's panel stay in view at every width; the other panels only have to in a narrow window, or once the card is cut down to fit beside them.
        const kept = innerWidth <= 960 || brief ? panels : [...document.querySelectorAll('.game .leader-ribbon, .game .empire-switch, .game .empire-panel:not([aria-hidden="true"])')].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0);
        const coversPanel = cardCovers(kept, fallback);
        let relaxedCities = false;
        // Named units count when an edge can clear them too; otherwise the card places as if they were not named.
        const others = every.filter((r) => !named.includes(r));
        // The card keeps its place while it covers nothing. While the map moves it also stays over a banner or the map
        // tools, never over what the step is about, and is placed afresh once the map rests.
        const view2d = mapViewport(), camera = view2d ? `${view2d.x},${view2d.y},${view2d.zoom},${view2d.table?.lean},${view2d.table?.turn}` : '';
        if (moved.current.camera !== camera) moved.current = { camera, at: moved.current.camera === null ? -Infinity : performance.now() };
        // A slow frame can outlast the grace period between two moves of the same drag.
        const panning = performance.now() - moved.current.at < (arrived.current!.done ? 400 : 200) || !!document.querySelector('canvas[data-game-map]:active');
        // It waits a moment for the map to start moving, then until it rests, but not for as long as the player keeps dragging it.
        // It is drawn once its place has stopped changing: a bubble that finds no clear place becomes a card for a frame before it takes a looser one.
        const settle = (at: AdvisorPlacement) => {
          const age = performance.now() - arrived.current!.at;
          // The map makes room for a selected unit 420 ms after the tap, and would slide it under a short card that is already out.
          if (age > 1600 || !panning && age > (brief ? 600 : 100) && placementEqual(committedPlacement.current, at)) {
            // At rest until the map moves again, though the wait after a move is longer from here.
            if (!panning && !arrived.current!.done) moved.current.at = -Infinity;
            arrived.current!.done = true;
            setSettled(stepKey);
          }
        };
        const inWindow = box.left >= 0 && box.right <= innerWidth && box.top >= 64 && box.top <= floor;
        const was: Partial<Extract<AdvisorPlacement, { kind: 'desktop' }>> = activeBaseline.kind === 'desktop' ? activeBaseline : {};
        const bubble = (loose?: boolean) => {
          if (compact || !el.getAnimations) return null;
          const clear = panning ? every.filter(isMust) : [...every, ...panels];
          const spot = besideHim(el, box, [control ?? target, selectedTile, inspectedTile, heldTile, ...race].filter((r): r is DOMRect => !!r && r.width > 0), loose ? clear.filter((r) => !ownCities.includes(r)) : clear, was, panning);
          return spot && { kind: 'desktop' as const, top: Math.round(spot.at.top), left: Math.round(spot.at.left + spot.at.width / 2), beside: spot.size, slim: spot.slim, bare: spot.bare, loose };
        };
        const spot = bubble(was.beside && was.loose);
        if (spot) {
          nextPlacement = spot;
          settle(nextPlacement);
          activeBaseline = nextPlacement;
          commit(nextPlacement);
          frame = requestAnimationFrame(measure);
          return;
        }
        // The map moved and his bubble no longer fits: the card that replaces it is also drawn only once it has its place,
        // unless the player is using it (#5119).
        if (was.beside && arrived.current!.done && !el.contains(document.activeElement)) {
          arrived.current = { key: stepKey, at: performance.now() };
          setSettled(null);
        }
        if (inWindow && !cardCovers(panning ? every.filter(isMust) : [...every, ...panels], box)) {
          next = curTop;
          nextLeft = curLeft;
        } else if (!slotFits(every) || underBanner || coversPanel) {
          const edgeTops = [home, ...panels.map((r) => Math.round(r.bottom + 12))].filter((top, i, a) => top >= 64 && top <= floor && a.indexOf(top) === i);
          const passes = [every];
          // A short step can still dock instead of covering a city. Keep named subjects and tools.
          const withoutCities = coversPanel && ownCities.length ? every.filter((r) => !ownCities.includes(r)) : null;
          if (withoutCities) passes.push(withoutCities);
          if (named.length && !slotFits(others)) passes.push(others);
          // The usual column can't even clear what the step is about: a city's banner gives way before that does.
          const musts = every.filter(isMust);
          if (!slotFits(musts)) passes.push(musts);
          // Out from under the banner, any free edge of the map comes before a place beside a panel, which is mid-map.
          // Last, its usual height (below an open unit, say), moved sideways off the panel.
          search: for (const tops of next === null ? [edgeTops] : [edgeTops, [next]]) for (const rects of passes) for (const beside of underBanner ? [[], panels] : [panels]) {
            for (const edgeTop of tops) {
              const candidate = cardEdgePosition([...rects, ...panels], box.width, box.height, innerWidth, edgeTop, beside);
              if (candidate !== null) {
                nextLeft = candidate;
                next = edgeTop === home ? null : edgeTop;
                relaxedCities = rects === withoutCities;
                break search;
              }
            }
          }
          // A narrow window has no place clear of the side panels too: the control the step rings still wins, and so does
          // anything else the player must answer or press (#4822), though never by covering what the step is about.
          const press = [feedback, connection, legend, legend && tools].filter((r): r is DOMRect => !!r && r.width > 0);
          const missesTarget = !!target && (step?.target?.kind === 'control' ? cardCovers([target], fallback) : !slotFits([target]));
          if (nextLeft === null && (missesTarget || cardCovers(press, fallback))) {
            // A tile gives up the clear ring around it before the tile itself is covered.
            const tight = target ? [[target]] : [];
            if (target && step?.target?.kind === 'tile') tight.push([new DOMRect(target.x + target.width / 4, target.y + target.height / 4, target.width / 2, target.height / 2)]);
            else if (selectedTile) tight.unshift([...(target ? [target] : []), selectedTile]);
            // The pulse may pass under the card before the control does.
            if (control) tight.push([control]);
            last: for (const rects of [...tight.map((r) => [...r, ...press]), ...(missesTarget ? tight : target ? [] : [press])]) {
              for (const edgeTop of [...edgeTops, ...press.map((r) => Math.ceil(r.bottom + 8)).filter((top) => top >= 64 && top <= floor)]) {
                const candidate = cardEdgePosition(rects, box.width, box.height, innerWidth, edgeTop);
                if (candidate !== null) {
                  nextLeft = candidate;
                  next = edgeTop === home ? null : edgeTop;
                  break last;
                }
              }
            }
          }
        }
        // At an edge over units it names (no place clears them all), nudge the map once so they stand beside the card.
        const viewport = mapViewport();
        // Once per edge: a panel the steps open moves the card to the other edge, where it may now cover the city.
        const shown = `${suggestion.id}:${nextLeft === null ? 'slot' : nextLeft < innerWidth / 2 ? 'left' : 'right'}`;
        if (shownAt.current?.id !== shown) shownAt.current = { id: shown, at: performance.now() };
        if (nextLeft !== null && named.length && viewport && panned.current !== shown && performance.now() - shownAt.current.at < 600) {
          const left = nextLeft - box.width / 2, right = nextLeft + box.width / 2, top = next ?? home;
          const covered = named.filter((r) => r.right + 8 > left && r.left - 8 < right && r.bottom + 8 > top && r.top - 8 < top + box.height);
          if (covered.length) {
            panned.current = shown;
            let shift = nextLeft < innerWidth / 2 ? right + 8 - Math.min(...covered.map((r) => r.left)) : left - 8 - Math.max(...covered.map((r) => r.right));
            // The step's tile keeps the clear margin the map's selection reveal wants from the side panels
            // (`MapCanvas` hudObstacles), so a click on it next does not move the map a second time
            // (a city's wider banner may still move it a little).
            const at = step?.target?.kind === 'tile' ? tileOnScreen(step.target.hex) : null;
            if (at) {
              const margin = Math.max(100, 2.5 * at.radius);
              for (const r of document.querySelectorAll('.game .report, .game .vp, .game .seatbar > *, .game .left-dock > *, .game .minimap, .game .map-lenses')) {
                const b = r.getBoundingClientRect();
                if (!b.width || b.bottom + 10 <= at.y - margin || b.top - 10 >= at.y + margin) continue;
                if (shift > 0 && b.left >= at.x) shift = Math.min(shift, b.left - 10 - margin - at.x);
                if (shift < 0 && b.right <= at.x) shift = Math.max(shift, b.right + 10 + margin - at.x);
              }
            }
            if (Math.sign(shift) === (nextLeft < innerWidth / 2 ? 1 : -1)) {
              const mid = { x: viewport.w / 2, y: viewport.h / 2 };
              slideMap(mid, { x: mid.x + shift, y: mid.y });
            }
          }
        }
        if (nextLeft === null && slot < centre) nextLeft = slot + box.width / 2;
        const full = new DOMRect((nextLeft ?? innerWidth / 2) - box.width / 2, next ?? home, box.width, box.height);
        if (touch && suggestion.current > 0 && !panning && cardCovers([...every.filter(isMust), ...panels], full)) setCut((c) => c ?? { open: false }); // #5346
        // The bubble gives up a city's banner where the card does. Never the minimap: the map's buttons stand on it (#4780).
        nextPlacement = (!was.beside && cardCovers(ownCities, full) ? bubble(true) : null)
          ?? { kind: 'desktop', top: next, left: nextLeft };
        settle(nextPlacement);
        // The map can start to move just after the choice and push the full card over the open panel. Choose again once it
        // rests, unless the strip was already tried here and its text did not fit.
        const pushed = tried.current !== layout && !panning && cardCovers(panels, full);
        if (layout !== decided.current || pushed) {
          decided.current = layout;
          // Keep at least 110px of usable panel, as for a connection banner over the dock.
          if (column && column.height > 110 + 72) {
            const strip = new DOMRect(column.left, bottom - 64, column.width, 64);
            const outside = panelElements.filter((e) => e !== panel).map((e) => e.getBoundingClientRect());
            const needsStrip = relaxedCities || cardCovers(panels, full);
            // A card held during a pan can still need the city retry at rest. Decide again then.
            if (panning && !needsStrip) decided.current = '';
            if (needsStrip && !cardCovers(outside, strip)) {
              tried.current = layout;
              setFoot({ key: layout, rect: strip, expanded: false });
            }
          }
        }
      }
      activeBaseline = nextPlacement;
      commit(nextPlacement);
      frame = requestAnimationFrame(measure);
    };
    measure();
    return () => cancelAnimationFrame(frame);
  }, [placementMode, stepKey, modal, selection, view, foot, stepTargetKey, touch, brief]);
  // Below, `placement` may still be the last card's: it speaks only for a card on the screen.
  const beside = placementMode === 'desktop' && !compact && placement.kind === 'desktop' ? placement.beside : undefined;
  // Any non-bubble card (ordinary desktop card, docked strip, or placement card) carries his face, so hide the resting figure while it shows (#5408).
  const faced = carded && !!suggestion && !modal && !aside && !beside;
  // Until a new step has its place, he stands as he last did (staying hidden across ordinary-card transitions so he never flashes), and is back at once when the card carrying his face goes.
  const settling = carded && placementMode === 'desktop' && !compact && settled !== stepKey;
  const stood = useRef<{ beside?: 'large' | 'small'; faced?: boolean }>({});
  if (!settling) stood.current = { beside: carded ? beside : undefined, faced };
  const now = stood.current;
  const more = !!suggestion && askable(suggestion) && saysMore(suggestion);
  const figure = !takenOver && (enabled || talking) && !modal && !(now.faced && !talking) && <AdvisorFigure key="figure" stage={talking ?? (now.beside === 'large' ? 'speak' : 'rest')} speaking={!!now.beside || (settling && !!suggestion)} tucked={importantOnly} said={hidden ? undefined : suggestion?.id} about={!hidden && more} />;
  if (hidden || !suggestion || !carded) return figure || null;
  const step = suggestion.steps[suggestion.current];
  const opensCity = step?.target?.kind === 'control' && step.target.name === 'openCity';
  const welcome = suggestion.id === 'welcome';
  const lesson = suggestion.acknowledge && !welcome;
  const ask = () => openAsk(more ? 'advice' : undefined);
  // He has just said so himself, stepping forward: the card only has the step.
  const told = suggestion.id.startsWith('tip:war:declared:') && tips[suggestion.id.replace('tip:war:declared:', 'moment:war:')] === view!.turn;
  const reply = !modal && !inPlacement && !compact && !opensCity && more && canAsk && <button type="button" className="advisor-reply" data-testid="advisor-reply" onClick={ask}>{adviceQuestion(view, suggestion)}</button>;
  /** He points while it is ringed, until the next click. */
  const showTile = (target: AdvisorTarget) => { if (target?.kind === 'tile') show({ label: '', ring: target, go: (g) => g.jumpTo(target.hex, true) }); };
  const person = <button type="button" className="advisor-seal" aria-label="Ask your advisor" title="Ask your advisor" disabled={!canAsk} onClick={ask}><AdvisorFace size={modal || inPlacement || compact ? 24 : 48} /></button>;
  // Never apply stale geometry from another mode even for a single render before useLayoutEffect commits.
  const activePlacement = placement.kind === placementMode ? placement : initialPlacement(placementMode);
  const cardStyle = placementStyle(compact ? { kind: 'in-placement', rect: foot.rect } : activePlacement, innerHeight);
  const resolvedStepTarget = step?.target?.kind === 'control' ? targetElement(step.target) : null;
  const effectiveAnchorKind = liveAnchorKind ?? targetAnchorKind(resolvedStepTarget);
  const content = <>
    {beside && <AdvisorTail of={card} />}
    {/* Inside a dialog, only ring a control in that dialog: anything behind it can't be clicked. */}
    <AdvisorRing target={pointing || modal && !(step?.target?.kind === 'control' && modal.contains(resolvedStepTarget)) ? null : step?.target ?? null} still={!animationsOn} placed={inPlacement && step?.target?.kind === 'tile'} onTargetKind={setLiveAnchorKind}
      onDockOverflow={compact && step?.target?.kind === 'control' ? showFullCard : undefined} />
    <aside ref={card} className={`advisor-card${animationsOn ? '' : ' still'}${settling ? ' settling' : ''}${aside ? ' aside' : ''}${brief ? ' brief' : ''}${welcome ? ' welcome' : ''}${modal ? ' in-dialog' : ''}${compact ? ' in-placement dock-foot' : inPlacement ? ' in-placement' : ''}${beside ? ' beside' : ''}${beside && placement.kind === 'desktop' && placement.slim ? ' slim' : ''}${beside && placement.kind === 'desktop' && placement.bare ? ' bare' : ''}`}
      style={cardStyle}
      data-overlay-slot="story-hint" data-testid="advisor" data-advisor-id={suggestion.id} data-advisor-control={step?.target?.kind === 'control' ? step.target.name : undefined} aria-label="Advisor" onKeyDown={(e) => e.stopPropagation()}>
      {person}
      <div className="advisor-copy" role="status" aria-live="polite" aria-atomic="true">
        <h3>{suggestion.title}</h3>
        {!told && <p>{keepTurns(suggestion.why)}</p>}
        {/* The how-it-works line is for reading before acting: step 1 only, so later steps leave the map clear. */}
        {/* Once a unit on the city is in hand (step 1 rings its Open city link) the player has read it: the shorter card
            then fits beside the map's panels instead of over the selection. The question waits too: the face still asks it. */}
        {suggestion.detail && !told && suggestion.current === 0 && !opensCity && <p className={`advisor-detail${canAsk && more ? ' told' : ''}`}>{suggestion.detail}</p>}
      </div>
      {step && <div className="advisor-step">{suggestion.steps.length > 1 && <span className="advisor-count">Step {suggestion.current + 1} of {suggestion.steps.length}</span>}
        <strong>{stepInstruction(step, effectiveAnchorKind)}</strong>{step.key && <Kbd>{step.key}</Kbd>}{modal && <span className="advisor-dialog-why">{keepTurns(suggestion.why)}</span>}
      </div>}
      <div className="advisor-actions">
        {/* The bubble's own parts are always here, so the card can be measured as one (`besideHim`): the styles show each where it belongs. */}
        {!compact && !inPlacement && !modal && step?.target?.kind === 'tile' && <button type="button" className="btn primary advisor-show" data-testid="advisor-show" onClick={() => showTile(step.target)}>Show me</button>}
        {reply}
        {foot && <button className="advisor-link" aria-expanded={foot.expanded}
          onClick={() => setFoot({ ...foot, expanded: !foot.expanded })}>Why?</button>}
        {shortened && !beside && !modal && !inPlacement && <button className="advisor-link" aria-expanded={cut.open} onClick={() => setCut({ open: !cut.open })}>Why?</button>}
        {welcome ? <button className="btn primary" onClick={() => markSeen('welcome')}>Continue {!touch && <Kbd>Return</Kbd>}</button>
          : suggestion.tip ? (suggestion.steps.some((st) => st.target)
              // A ring is the call to action; dismissing it stays a quiet link.
              ? <button className="advisor-link" onClick={() => skip(suggestion.id, view!.turn)}>Not now</button>
              : <button className="btn primary" onClick={() => skip(suggestion.id, view!.turn)}>Got it</button>)
            : lesson && !inPlacement ? <button className="btn primary" onClick={() => markSeen(suggestion.id, view!.turn)}>Got it</button>
            : <button className="advisor-link" onClick={() => skip(suggestion.id, view!.turn)}>Not now</button>}
        {!compact && <button className="advisor-link advisor-fewer" onClick={() => setImportantOnly(!importantOnly)}>{importantOnly ? 'Show all tips' : 'Only important tips'}</button>}
      </div>
    </aside>
  </>;
  return modal ? createPortal(content, modal) : <>{figure}{content}</>;
}

export function AdvisorSettings({ inGame }: { inGame: boolean }) {
  const { enabled, setEnabled, importantOnly, setImportantOnly, practice, resetPractice } = useAdvisor();
  const { session, advisorEnabled, savingAdvisor, advisorSaveFailed } = useAccount();
  const practised = Object.values(practice).some((n) => (n ?? 0) > 0);
  const [reset, setReset] = useState(false);
  useEffect(() => { if (!reset) return; const t = window.setTimeout(() => setReset(false), 2500); return () => window.clearTimeout(t); }, [reset]);
  return <div className="hint-settings" onKeyDown={(e) => { if (e.key !== 'Escape') e.stopPropagation(); }}>
    {inGame && <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Show the advisor in this game</label>}
    {inGame && enabled && <label><input type="checkbox" checked={importantOnly} onChange={(e) => setImportantOnly(e.target.checked)} />Only important tips in this game</label>}
    {accountsEnabled() && session && advisorEnabled !== undefined &&
      <label><input type="checkbox" checked={advisorEnabled} aria-disabled={savingAdvisor}
        onChange={(e) => void saveAdvisorDefault(e.target.checked)} />Show the advisor in new games</label>}
    <div className="hint-settings-foot">
      {savingAdvisor ? <span role="status">Saving…</span>
        : advisorSaveFailed ? <span role="alert">Couldn’t save your choice. Try again.</span>
        : <span>{inGame && enabled && importantOnly ? 'The advisor speaks up only about something important you may have missed.' : 'The advisor stops explaining steps you already know.'}</span>}
      {practised ? <button onClick={() => { resetPractice(); setReset(true); }}>Show every step again</button>
        : reset && <span role="status">Every step will show again.</span>}</div>
  </div>;
}
