import { useAdvisorQuotes } from './dealQuotes';
import { keepTurns } from '../format';
import { warForecast } from '../map/targetTags';
import { canQuoteDeal, dealPrice } from '../quickTrade';
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useCelebration } from '../celebrate/MomentLane';
import { useLossesShown } from '../celebrate/LossesCard';
import { useMissionsUi } from '../missions/state';
import { useCombatFx } from '../feel';
import { hexToPixel, pixelToHex } from '../hex';
import { mapViewport, slideMap, type MapViewport } from '../map/camera';
import { worldToScreen } from '../map/view';
import { HEX_SIZE } from '../map/grid';
import { useForecastAim } from '../map/forecastAim';
import { useMapTouch } from '../map/mapTouch';
import { tileOnScreen } from '../map/screenPos';
import { perkName } from '../promotion';
import { currentCampaign, hasHeldReportRequest, useGame } from '../store';
import { isPaused } from '../pause';
import type { GameClient } from '../client';
import type { Hex, PlayerView, VeteranPerk } from '../types';
import { loadWasmModule, loadedWasmModule } from '../wasmClient';
import { FactionMark } from './bits';
import { Kbd } from './index';
import { useGuide } from './guideState';
import { useOverlays } from '../map/overlays';
import { isNormal, useStance } from '../map/stance';
import type { Stance } from '../map/view';
import { discoveriesUsed } from './advisorDiscovery';
import { researchChosen } from '../orders';
import { WONDER_LIST } from '../missions/model';
import { useAsk } from './ask/askState';
import { advisorSuggestion, eraEntryFromReport, isNewGameScope, itemsForTurn, practiceKind, useAdvisor, type AdvisorStep, type AdvisorTarget, type PracticeKind } from './advisorModel';
import { useCoarsePointer } from './useCoarsePointer';
import { useFightsPlaying } from '../celebrate/FightStrip';

/** The phone-native shell is on screen (GameScreen marks its game `.mobile-game`). */
const inShell = () => !!document.querySelector('.game.mobile-game');

/** Open the shell's city page for the lifetime of a ring (mobile/trays/CityTray.tsx). A later choice belongs to the player. */
export function expandForAdvisor() {
  const host = document.querySelector('[data-advisor-expand]');
  if (!host) return;
  host.dispatchEvent(new Event('advisor-expand'));
  return () => { host.dispatchEvent(new Event('advisor-release')); };
}
import './Advisor.css';

/** The build the step names among `selector`'s matches: the exact item, else a free tile for its improvement or wonder. */
function productionCard(value?: string, selector = '.city-panel .production-choice', shown = !selector.startsWith('.city-panel')): HTMLElement | null {
  if (!value) return null;
  const cards = [...document.querySelectorAll<HTMLElement>(selector)].filter((e) => !shown || (e.getClientRects().length && !e.closest('[hidden]')));
  const exact = cards.find((e) => e.dataset.item === value);
  if (exact) return exact;
  const available = cards.filter((e) => !e.dataset.unavailable);
  if (value.startsWith('i:')) {
    const kind = value.split(':')[1];
    if (kind) return available.find((e) => e.dataset.terrainPlace === kind) ?? available.find((e) => e.dataset.item?.startsWith(`i:${kind}:`)) ?? null;
  }
  if (value.startsWith('w:')) {
    const building = value.split(':')[1];
    if (building) return available.find((e) => e.dataset.item?.startsWith(`w:${building}:`)) ?? null;
  }
  return null;
}

/** On the phone's Research page (mobile/pages/research/ResearchPage.tsx), a technology's card, or once it is open, its button. */
function phoneTech(tech: string | undefined, ...buttons: string[]): HTMLElement | null {
  const card = tech ? document.querySelector<HTMLElement>(`.m-rp .m-tc[data-tech="${tech}"]`) : null;
  if (!card) return null;
  for (const b of buttons) { const el = card.querySelector<HTMLElement>(`.m-tc-body ${b}`); if (el) return el; }
  return card.querySelector<HTMLElement>('.m-tc-hd');
}

/** Look up mounted controls afresh: a panel can open or move without changing the suggestion. */
export function targetElement(target: Exclude<NonNullable<AdvisorTarget>, { kind: 'tile' }>): HTMLElement | null {
  const first = (...selectors: string[]) => selectors.map((s) => document.querySelector<HTMLElement>(s)).find((e) => e && e.getClientRects().length && !e.closest('[hidden]')) ?? null;
  const action = (label: RegExp) => [...document.querySelectorAll<HTMLElement>('.unit-panel button, [data-advisor-actions] button')]
    .find((e) => label.test(e.getAttribute('aria-label') ?? e.textContent?.trim() ?? '') && e.getClientRects().length) ?? null;
  // The phone shell's unit tray names its orbs shortly ("Explore", "Upgrade") and keeps the rest behind More.
  const orb = (key: string) => first(`[data-advisor-actions] [data-advisor-action="${key}"]`);
  const unitAction = (label: RegExp, key: string) => action(label) ?? orb(key) ?? orb('more');
  // The phone shell's race and diplomacy pages stack (race, an empire's page, the deal table, a plate): only the
  // topmost can be tapped, so a control on a page below it is no target.
  const pages = [...document.querySelectorAll<HTMLElement>('.m-rpage')];
  const top = pages[pages.length - 1] ?? null;
  const onTop = (selector: string) => { const e = top?.querySelector<HTMLElement>(selector); return e && e.getClientRects().length ? e : null; };
  switch (target.name) {
    case 'menu': return first('.game .menu > .icon-btn');
    case 'ask': return first('.game .menu > .ask-top');
    case 'research': return first('.topbar .research-chip', '[data-advisor-target="research"]');
    // An Age card in the Victory race: its Pay button, else the card, else the race itself (the card may be folded away).
    case 'ageCardPay':
    case 'ageCard': {
      const card = target.value ? `[data-advisor="age-card"][data-era="${target.value}"]` : null;
      // A named card never falls back to another card's Pay button: only to that card, then the race.
      const pay = target.name === 'ageCardPay' ? (card ? [`${card} [data-advisor="age-card-pay"]`] : ['[data-advisor="age-card-pay"]']) : [];
      return first(...pay, ...(card ? [card] : ['[data-advisor="age-card"]']), '.game .panel.vp .leader-ribbon', '.game .panel.vp .rivals', '[data-advisor-target="race"]');
    }
    case 'turn': return target.value === 'end'
      ? first('.seatbar .cta', '[data-advisor-target="turn-end"]')
      : first('.seatbar .cta', '[data-advisor-target="turn-next"]', '[data-advisor-target="turn-end"]');
    // The phone's race page open: its Missions tab, else its tabs, never the pill under the page.
    case 'race': return onTop('[data-testid="race-tab-missions"]') ?? onTop('.m-vr-seg') ?? first('.game .panel.vp .leader-ribbon', '.game .panel.vp .rivals', '[data-advisor-target="race"]');
    case 'diplomacy': return onTop('[data-advisor-target="quick-deals"]') ?? first('.game .panel.vp .rivals-foot button', '.game .panel.vp [data-testid="leader-ribbon-toggle"]', '[data-advisor-target="race"]');
    case 'coalition': return onTop('[data-advisor-target="coalition"]') ?? first('.game .panel.vp [data-testid="pledge-coalition"]', '.game .panel.vp [data-testid="join-coalition"]', '.game .panel.vp [data-testid="coalition-strip"]', '[data-advisor-target="race"]');
    // The phone shell's empire page: its Make a deal or Give Gold, once that empire's page is the one on top; else its row.
    case 'makeDeal':
    case 'giveGold': {
      const page = top?.matches('.m-empire') ? top : null;
      const control = page && page.dataset.team === target.value ? onTop(`[data-advisor-target="${target.name === 'makeDeal' ? 'make-deal' : 'give-gold'}"]`) : null;
      return control ?? targetElement({ kind: 'control', name: 'rivalRow', value: target.value });
    }
    case 'rivalRow': {
      // The shell: the row on the Victory race when it is the top page; another empire's page on top, its back control.
      if (top) return onTop(`.m-vr-row[data-rival-team="${target.value ?? ''}"]`) ?? onTop('.m-vr-row[data-rival-team]') ?? onTop('.m-ep-back')
        ?? first('[data-advisor-target="race"]');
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
        ? [...document.querySelectorAll<HTMLElement>('.game .panel.vp .rivals button.rv-row, .game .panel.vp .leader-ribbon button[data-rival-team]')]
          .find((e) => e.dataset.rivalTeam === target.value && visibleInTrack(e)) ?? null
        : null;
      return exact ?? first('.game .panel.vp .rivals button.rv-row', '.game .panel.vp .rivals-foot button', '.game .panel.vp [data-testid="leader-ribbon-toggle"]', '[data-advisor-target="race"]');
    }
    case 'found': return unitAction(/^Found City/i, 'found');
    case 'pillage': return unitAction(/^Pillage/i, 'pillage');
    // The phone shell's promotion tray is the picker: the named perk's card (or the cards) until a perk is picked,
    // then Choose. The unit tray's Promote orb opens it. Naming a unit is on its full card or the phone's unit page,
    // behind the tray's More.
    case 'promote': {
      const tray = first('[data-testid="promotion-tray"]');
      if (tray) {
        const picked = tray.querySelector<HTMLElement>('.m-perks [aria-pressed="true"]');
        const named = target.value ? tray.querySelector<HTMLElement>(`[data-testid="promo-choice-${target.value}"]`) : null;
        if (picked && (!named || picked === named)) return tray.querySelector<HTMLElement>('[data-testid="promo-choose"]') ?? picked;
        return named ?? tray.querySelector<HTMLElement>('.m-perks') ?? tray;
      }
      return first('[data-testid="veteran-promotion-picker"]', '[data-advisor-target="promote"]') ?? orb('promote');
    }
    case 'renameVeteran': return first('[data-testid="unit-rename-btn"]') ?? orb('more');
    case 'fortify': return unitAction(/^(Fortify|Sleep)/i, 'fortify');
    case 'skip': return unitAction(/^Skip/i, 'skip');
    case 'move': return unitAction(/^Move/i, 'move');
    case 'explore': return unitAction(/^Auto-explore/i, 'explore');
    case 'heal': return unitAction(/^Heal/i, 'heal');
    case 'upgrade': return unitAction(/^Upgrade to /i, 'upgrade');
    case 'siege': return unitAction(/^Siege/i, 'siege');
    case 'cities': return first('[data-testid="cities-button"]');
    case 'mapYields': return first('.map-lenses [data-overlay="yields"]', '.map-lenses .lens-toggle');
    // Reset view shows only once the player has leaned or turned the 3D map.
    case 'tableView': return first('.table-controls .table-reset', '.table-controls');
    case 'airRecon': return unitAction(/^Recon/i, 'recon');
    case 'ping': return first('[data-testid="ping-button"]');
    case 'autoFire': return unitAction(/^Auto-fire from city/i, 'autoFire');
    case 'automate': return first('.city-panel [data-advisor="automate"]', '[data-advisor-target="automate"]');
    case 'provinceOverride': return first('.city-panel [data-advisor="provinceOverride"]', '[data-advisor-target="provinceOverride"]');
    case 'provinceProgramme': return first('.city-panel [data-advisor="provinceProgramme"]', '[data-advisor-target="provinceProgramme"]');
    case 'conquestDisposition': return first('.city-panel [data-advisor="conquestDisposition"]', '[data-testid="city-page"] [data-advisor-target="conquestDisposition"]', '[data-testid="city-disposition-prompt"] button');
    case 'openCity': return first('[data-testid="unit-open-city"] button');
    // A one-time faction act: its button in the faction goal; on the phone shell its row in This turn (or the goal's
    // decision row, which stands in for it), else the This turn plaque while the sheet is closed; else the VP chip.
    case 'goalAction': return first('[data-goal-action] .goal-action-btn', '[data-testid="goal-row"] button.m-row', '[data-goal-decision] button.m-row', '.m-turn', '[data-testid="point-ready"]');
    // The sidebar's line for a mission that can begin; on the phone shell its row in This turn, else the turn plaque.
    case 'missions': return first('[data-testid="mission-ready"]', '[data-testid="sidebar-missions"]', '[data-testid="turn-missions"]', '.m-turn');
    // The first lesson names See all, so it rings that, not the line for a mission that can begin.
    case 'missionTree': return first('[data-testid="open-missions"]', '[data-testid="sidebar-missions"]');
    // One mission under way: its line beside the map; on the phone shell its row in This turn, else the turn plaque.
    case 'mission': return first(`[data-testid="side-mission-${target.value}"]`, `[data-testid="turn-mission-${target.value}"]`, '[data-testid="sidebar-missions"]', '.m-turn');
    // The world wonders a city can build, for the player to choose among (MissionCard.tsx::chooseWonder shows the same place).
    case 'wonders': return first(...WONDER_LIST);
    case 'egyptGrow': return first('.city-panel [data-testid="egypt-grow-instead"]', '.city-panel .production-choice[data-item="p:Grow"] button.prod', '[data-advisor-target="egyptGrow"]');
    case 'ranged': return unitAction(/^Ranged attack/i, 'ranged');
    // The phone shell's forecast strip: its one button gives the attack it shows.
    case 'stripOrder': return first('[data-testid="strip-order"]');
    case 'build':
    case 'buyItem':
    case 'queueBuild': {
      // The phone shell: a build's open detail offers the step's button (Build when it has no Buy); a detail open on
      // another build goes back first; otherwise the city tray's card, or the city page's row.
      const detail = first('[data-advisor-detail]');
      if (detail) {
        if (productionCard(target.value, '[data-advisor-detail]') !== detail) return detail.querySelector<HTMLElement>('[data-testid="build-detail-back"]');
        return detail.querySelector<HTMLElement>(`[data-advisor-action="${target.name}"]`) ?? detail.querySelector<HTMLElement>('[data-advisor-action="build"]');
      }
      const shell = productionCard(target.value, '[data-advisor-build]');
      if (shell) return shell;
      // The city page folds each kind to its best few rows (and an older unit under its line): its All row first.
      const fold = productionCard(target.value, '[data-advisor-fold] [data-advisor-build]', false)?.closest('[data-advisor-fold]');
      const unfold = fold?.querySelector<HTMLElement>('[data-advisor-unfold]');
      if (unfold?.getClientRects().length) return unfold;
      const card = productionCard(target.value);
      const tray = card?.querySelector<HTMLElement>('.build-card');
      if (tray) return tray;
      // Reach an older unit through “Also” before opening its own phone row.
      const folded = card?.closest('details.unit-line:not([open])') ?? card?.closest('.prod-picker-row:not([open])');
      if (folded) return folded.querySelector<HTMLElement>('summary');
      if (target.name === 'buyItem') return card?.querySelector<HTMLElement>('button.btn-buy') ?? null;
      // A touch screen queues with + Queue. A mouse queues with Shift+click on Build.
      const queue = target.name === 'queueBuild' && card?.querySelector<HTMLElement>('button.queue-add, button.upgrade-queue');
      return queue || card?.querySelector<HTMLElement>('button.prod') || null;
    }
    case 'buyTile': return [...document.querySelectorAll<HTMLElement>('.city-panel button')].find((e) => /^Buy a tile/.test(e.textContent?.trim() ?? '') && e.getClientRects().length) ?? first('[data-advisor-target="buyTile"]');
    case 'buyConfirm': return first('[data-testid="aim-confirm"]');
    case 'buyCity': return first('[data-testid="buy-city-offer"]');
    case 'closeResearch': return first('dialog.tech-modal[open] .tree-done', 'dialog.tech-modal[open] button[aria-label="Close research"]', '.m-rp [data-testid="research-done"]');
    case 'researchQueue': return first('dialog.tech-modal[open] .tree-node.available')
      ?? first('dialog.tech-modal[open] .tree-node.researching') ?? first('.m-rp .m-tc.available .m-tc-hd');
    case 'queueTech': {
      // The phone's Research page: a card opens in place first, then its + Queue (or Research, with nothing queued).
      const page = phoneTech(target.value, '[data-queue-tech]', '[data-research-now]');
      if (page) return page;
      const modal = document.querySelector<HTMLElement>('dialog.tech-modal[open]');
      // Ring the + button, not the card: a plain click on the card replaces the research path, so a player who clicks
      // the ringed card loses the queue and the step asks again. With a mouse the ring keeps the + shown (research.css).
      const add = [...(modal?.querySelectorAll<HTMLElement>('button.tn-add-queue') ?? [])].find((el) => el.dataset.techAdd === target.value);
      if (add) return add;
      const node = [...(modal?.querySelectorAll<HTMLElement>('.tree-node') ?? [])].find((el) => el.dataset.tech === target.value);
      return node ?? null;
    }
    case 'tech': {
      const page = phoneTech(target.value, '[data-research-first]', '[data-research-now]');
      if (page) return page;
      const modal = document.querySelector<HTMLElement>('dialog.tech-modal[open]');
      const node = [...(modal?.querySelectorAll<HTMLElement>('.tree-node') ?? [])].find((el) => el.dataset.tech === target.value);
      return node ?? null;
    }
  }
}

export type TargetAnchorKind = 'production-card' | 'city-card' | 'city-fold' | 'build-back' | 'build-button' | 'production-row' | 'portrait' | 'drawer-row' | 'rivals-toggle' | 'rivals-diplomacy' | 'tray-orb' | 'tray-more' | 'promo-perk' | 'promo-choose' | 'strip-faces' | 'tech-card' | 'tech-research' | 'tech-first' | 'tech-queue' | 'race-pill' | 'race-page' | 'empire-page' | 'default';

/** The words a shell anchor's instruction names: the build on a card, row or folded list, or a detail button's own label. */
export function anchorLabel(target: AdvisorTarget | undefined, el: HTMLElement | null): string | undefined {
  if (!el) return undefined;
  if (el.matches('[data-advisor-detail] [data-advisor-action]')) {
    const words = el.textContent?.replace(/\s+/g, ' ').trim() ?? '';
    return el.dataset.advisorAction === 'buyItem' ? 'Buy' : words || undefined;
  }
  if (el.matches('[data-advisor-build]')) return el.dataset.name;
  if (el.matches('[data-advisor-unfold]') && target?.kind === 'control') return productionCard(target.value, '[data-advisor-fold] [data-advisor-build]', false)?.dataset.name;
  return undefined;
}

/** Classify the live DOM anchor resolved by targetElement so the ring and card instruction stay in lockstep. */
export function targetAnchorKind(el: HTMLElement | null): TargetAnchorKind {
  if (!el) return 'default';
  if (el.matches('.build-card')) return 'production-card';
  // The phone shell's city surface (mobile/trays): a card or page row, a folded list, a build's detail.
  if (el.matches('[data-advisor-build]')) return 'city-card';
  if (el.matches('[data-advisor-unfold]')) return 'city-fold';
  if (el.matches('[data-testid="build-detail-back"]')) return 'build-back';
  if (el.matches('[data-advisor-detail] [data-advisor-action]')) return 'build-button';
  if (el.closest('.m-promo')) return el.dataset.testid === 'promo-choose' ? 'promo-choose' : 'promo-perk';
  if (el.matches('[data-advisor-actions] [data-advisor-action]')) return el.dataset.advisorAction === 'more' ? 'tray-more' : 'tray-orb';
  if (el.matches('.m-rp .m-tc-hd')) return 'tech-card';
  if (el.closest('.m-rp .m-tc-body')) return el.matches('[data-queue-tech]') ? 'tech-queue' : el.matches('[data-research-first]') ? 'tech-first' : 'tech-research';
  if (el.matches('.prod-disclosure, .unit-line > summary')) return 'production-row';
  // The desktop frame's faces in the strip: they open the Victory race in the rail, where the control itself is.
  if (el.matches('.d-faces')) return 'strip-faces';
  // The phone shell: the race pill opens the Victory race page, where an empire's row and the coalition's button are.
  if (el.matches('.m-race')) return 'race-pill';
  if (el.closest('.m-empire')) return 'empire-page';
  if (el.closest('.m-rpage')) return 'race-page';
  if (el.dataset.testid === 'leader-ribbon-toggle') return 'rivals-toggle';
  if (el.closest('.rivals')) return 'drawer-row';
  if (el.closest('.leader-ribbon')) return 'portrait';
  if (el.closest('.rivals-foot')) return 'rivals-diplomacy';
  return 'default';
}

/** Match the instruction to the control the player can currently reach. The verb follows the pointer: the phone
 *  shell's wording below says Tap, and a step written for a mouse (a narrow window gets the shell too) keeps Click. */
export function stepInstruction(
  step: { instruction: string; target?: AdvisorTarget },
  resolved: TargetAnchorKind | HTMLElement | null,
  label = typeof resolved === 'string' ? undefined : anchorLabel(step.target, resolved),
): string {
  const mouse = /\b[Cc]lick\b/.test(step.instruction) && !/\b[Tt]ap\b/.test(step.instruction);
  if (!mouse) return reachableInstruction(step, resolved, label);
  const out = reachableInstruction({ ...step, instruction: step.instruction.replace(/\bClick\b/g, 'Tap').replace(/\bclick\b/g, 'tap') }, resolved, label);
  return out.replace(/\bTap\b/g, 'Click').replace(/\btap\b/g, 'click');
}

function reachableInstruction(
  step: { instruction: string; target?: AdvisorTarget },
  resolved: TargetAnchorKind | HTMLElement | null,
  label: string | undefined,
): string {
  const kind: TargetAnchorKind = typeof resolved === 'string' ? resolved : targetAnchorKind(resolved);
  if (kind === 'production-card') return 'Tap the highlighted card to see the build options.';
  // The phone shell's city: the build's card or row opens its detail, whose button does it. A sentence after the
  // first ("It appears beside Bern.") still holds.
  if (kind === 'city-card' && step.target?.kind === 'control' && step.target.name === 'wonders') return 'Tap a world wonder to see it.';
  if (kind === 'city-card') return label ? `Tap ${label} to see it.` : 'Tap the highlighted card to see it.';
  if (kind === 'city-fold') return label ? `Open the highlighted list, then tap ${label}.` : 'Open the highlighted list.';
  if (kind === 'build-back') return 'Tap the back arrow, then the highlighted card.';
  if (kind === 'build-button') return `Tap ${label ?? 'the highlighted button'}.${step.instruction.replace(/^[^.]*\./, '')}`;
  if (kind === 'production-row') return 'Open the highlighted row to see the build options.';
  // The phone's Research page: a card opens in place, and its buttons commit.
  if (kind === 'tech-research') return 'Tap Research to start it.';
  if (kind === 'tech-first') return 'Tap Research first.';
  if (kind === 'tech-queue') return 'Tap + Queue.';
  if (kind === 'tech-card' && step.target?.kind === 'control' && step.target.name === 'queueTech') return step.instruction.replace(/^Tap \+ on (.+?) to queue it next\.$/, 'Tap $1, then + Queue.');
  // The phone shell's tray: an orb carries the short name, and what has no orb is on the unit's full card, behind More.
  if (kind === 'tray-more') return step.instruction.replace(/^Tap /, 'Tap More, then ');
  // The phone's promotion tray: a perk's card, then Choose (the picker's words are the desktop card's).
  if ((kind === 'promo-perk' || kind === 'promo-choose') && step.target?.kind === 'control' && step.target.name === 'promote') {
    if (kind === 'promo-choose') return 'Tap Choose.';
    return step.target.value ? `Tap ${perkName(step.target.value as VeteranPerk)}, then tap Choose.` : 'Tap a perk, then tap Choose.';
  }
  if (kind === 'tray-orb') return step.target?.kind === 'control' && step.target.name === 'promote' ? step.instruction.replace(/^Tap /, 'Tap Promote, then ')
    : step.instruction.replace(/^Tap Auto-explore/, 'Tap Explore').replace(/^Tap Upgrade to [^,.]+/, 'Tap Upgrade')
      .replace(/^Tap Recon…/, 'Tap Recon').replace(/tap Skip this turn/, 'tap Skip turn');
  // The phone shell's Victory race page: a rival's row opens its page (no Diplomacy button), the coalition is its dock.
  if (kind === 'race-pill' || kind === 'race-page' || kind === 'empire-page') {
    // A treaty tip's first step names its goal (the phone hides the card's title); past the race pill it is the empire's row.
    const goal = /^(Peace|Alliance|Gold) (?:with|for) (.+): tap the Victory race\.$/.exec(step.instruction);
    if (goal && kind !== 'race-pill') {
      const [, what, name] = goal;
      return kind === 'empire-page' ? `Tap back, then tap ${name}.` : `Tap ${name} to ${what === 'Peace' ? 'make Peace' : what === 'Alliance' ? 'ally' : 'give Gold'}.`;
    }
    const shell = step.instruction.replace('Diplomacy on any empire, then Quick deals', 'then Quick deals').replace(/\bDiplomacy on /, '');
    if (kind === 'race-pill') return shell;
    // Another empire's page is on top: its back control returns to the race, where the row is.
    if (kind === 'empire-page') return shell.replace(/^(?:Open|Tap) the Victory race(?: and tap|, then tap|, then|,) /, 'Tap back, then tap ');
    return shell.replace(/^Tap the Victory race to see (?:the score|your missions)\. /, '').replace(/^(?:Open|Tap) the Victory race(?: and tap|, then tap|, then|,) /, 'Tap ');
  }
  if (kind === 'strip-faces' && step.target?.kind === 'control' && step.target.name !== 'race') return `${/\b[Tt]ap\b/.test(step.instruction) ? 'Tap' : 'Click'} the faces at the top right. ${step.instruction}`;
  if (step.target?.kind === 'control' && step.target.name === 'rivalRow') {
    if (kind === 'rivals-toggle') {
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
  if (step.target?.kind === 'control' && step.target.name === 'diplomacy') {
    if (kind === 'rivals-toggle') {
      return step.instruction.replace(/^Make Peace /, 'Open Rivals, then make Peace ');
    }
    if (kind === 'rivals-diplomacy') {
      return step.instruction.replace(/^Open Rivals in the leader ribbon, (click|tap) Diplomacy/, (_, verb: string) =>
        `${verb.charAt(0).toUpperCase()}${verb.slice(1)} Diplomacy in Rivals`);
    }
  }
  return step.instruction;
}

/** The map's own surface: MapCanvas's canvas, or the Rust map's canvas or bare wrapper, not a card standing on it. */
export function onMapSurface(hit: Element | null): boolean {
  return !!hit && (hit.matches('[data-game-map]') || (hit.matches('canvas.map-canvas') && !!hit.closest('[data-game-map]')));
}

/** The tile's place is inside the map's box, though a panel may stand over it. */
function tileInWindow(hex: Hex): boolean {
  const at = tileOnScreen(hex), map = document.querySelector<HTMLElement>('[data-game-map]')?.getBoundingClientRect();
  return !!at && !!map && at.x >= map.left && at.x <= map.right && at.y >= map.top && at.y <= map.bottom;
}

function targetRect(target: AdvisorTarget): { x: number; y: number; width: number; height: number; tile: boolean; points?: string; inset?: boolean; onFill?: boolean } | null {
  if (!target) return null;
  if (target.kind === 'tile') {
    const at = tileOnScreen(target.hex);
    if (!at || !tileInWindow(target.hex)) return null;
    // The map itself must be on top there: the Rust map's cards stand inside its [data-game-map] wrapper, and a ring on
    // a card would point at the card.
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
  // In the shell the Research medallion touches its neighbours, so its ring is drawn inside it.
  if (target.name === 'research' && inShell()) {
    return { x: r.left, y: r.top, width: r.width, height: r.height, tile: false, inset: true };
  }
  // Improve's rows (Upgrade, Siege) sit right under their heading in a small window: the ring lies on the button's edge.
  if (el?.closest('.improve-row')) return { x: r.left - 2, y: r.top - 2, width: r.width + 4, height: r.height + 4, tile: false, inset: true };
  // An Age card's Pay button fills its card under the card's last line: the ring is drawn on the button, not around it,
  // light on the gilt fill with a gilt line just outside it (#2147).
  if (target.name === 'ageCardPay' && el?.matches('.agc-pay')) return { x: r.left, y: r.top, width: r.width, height: r.height, tile: false, inset: true, onFill: true };
  // The ring stays on screen: a control at the window's edge (a phone's End turn) gets a thinner gap on that side.
  const pad = 6, edge = 3;
  const left = Math.max(edge, r.x - pad), top = Math.max(edge, r.y - pad);
  const right = Math.min(innerWidth - edge, r.right + pad), bottom = Math.min(innerHeight - edge, r.bottom + pad);
  return { x: left, y: top, width: Math.max(right - left, r.width), height: Math.max(bottom - top, r.height), tile: false };
}

/** Controls found only in the full city or unit sheet. */
const UNIT_CARD_CONTROLS = ['ranged', 'pillage', 'heal', 'upgrade', 'siege', 'airRecon', 'autoFire', 'promote', 'renameVeteran'];
const SHELL_BUILDS = new Set(['build', 'buyItem', 'queueBuild']);
const SHEET_CONTROLS = new Set([...UNIT_CARD_CONTROLS, 'automate', 'provinceProgramme', 'buyCity', 'buyTile', 'egyptGrow']);

/** A phone's layers over the map: a tile the advisor names that any of them overlaps is not clear to tap. */
function coveredOnPhone(r: { x: number; y: number; width: number; height: number }): boolean {
  return [...document.querySelectorAll('.advisor-card, .map-lenses, .game .toast, .m-fl, .m-menu-slot')]
    .map((e) => e.getBoundingClientRect()).filter((b) => b.width && b.height)
    .some((b) => r.x < b.right && r.x + r.width > b.left && r.y < b.bottom && r.y + r.height > b.top);
}

/**
 * The tile to bring into view for a step that sends the selected unit to `hex`: the one halfway between them when
 * both fit a phone's clear map, so the unit stays on screen beside the tile; otherwise the tile itself.
 */
export function tileJump(hex: Hex, unit: Hex | null | undefined, map: MapViewport | null, width: number, height: number): Hex {
  if (!unit || !map) return hex;
  const a = hexToPixel(unit, HEX_SIZE), b = hexToPixel(hex, HEX_SIZE), radius = HEX_SIZE * map.zoom;
  // On the 3D table two tiles lie as far apart as its lean and turn make them.
  const from = worldToScreen(map, map.w, map.h, a.x, a.y), to = worldToScreen(map, map.w, map.h, b.x, b.y);
  // Each needs the room the map's own reveal of a selection asks for (MapCanvas): a tile and 20 px from either edge.
  if (Math.abs(from.x - to.x) > width - 2 * (radius + 20) || Math.abs(from.y - to.y) > height / 4) return hex;
  return pixelToHex((a.x + b.x) / 2, (a.y + b.y) / 2, HEX_SIZE);
}

/**
 * The phone shell's tray has no Move orb: the tiles a unit can reach are the control. A tile that holds your own
 * unit selects it instead, so a step that sends a unit there points at Move (an orb on the unit's page, behind More)
 * until the map is waiting for the tile.
 */
export function shellMoveStep(step: AdvisorStep, aiming: boolean): AdvisorStep {
  const onto = /^Tap Move(?: or attack)?, then tap /;
  if (step.target?.kind !== 'tile' || !onto.test(step.instruction)) return step;
  return aiming ? { ...step, instruction: step.instruction.replace(onto, 'Tap ') } : { ...step, target: { kind: 'control', name: 'move' } };
}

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

/** Whether the card covers any of `rects`. */
export function cardCovers(rects: DOMRect[], card: DOMRect): boolean {
  return rects.some((r) => card.left < r.right && card.right > r.left && card.top < r.bottom && card.bottom > r.top);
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
  | { readonly kind: 'phone-slot' }
  | { readonly kind: 'desktop'; readonly top: number | null; readonly left: number | null };

export type AdvisorPlacementMode = AdvisorPlacement['kind'];

export function derivePlacementMode(state: {
  hidden: boolean;
  hasSuggestion: boolean;
  hasModal: boolean;
  inPlacement: boolean;
  shell: boolean;
}): AdvisorPlacementMode {
  if (state.hidden || !state.hasSuggestion) return 'hidden';
  if (state.hasModal) return 'in-dialog';
  if (state.inPlacement) return 'in-placement';
  if (state.shell) return 'phone-slot';
  return 'desktop';
}

export function initialPlacement(mode: AdvisorPlacementMode): AdvisorPlacement {
  switch (mode) {
    case 'hidden': return { kind: 'hidden' };
    case 'in-dialog': return { kind: 'in-dialog', rect: null };
    case 'in-placement': return { kind: 'in-placement', rect: null };
    case 'phone-slot': return { kind: 'phone-slot' };
    case 'desktop': return { kind: 'desktop', top: null, left: null };
  }
}

export function placementEqual(a: AdvisorPlacement, b: AdvisorPlacement): boolean {
  if (a.kind !== b.kind) return false;
  switch (a.kind) {
    case 'hidden':
    case 'phone-slot':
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
      return a.top === bd.top && a.left === bd.left;
    }
  }
}

export function placementStyle(placement: AdvisorPlacement, viewportHeight: number): CSSProperties | undefined {
  switch (placement.kind) {
    case 'hidden':
    case 'phone-slot':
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

export function garrisonCardCity(suggestionId: string, view: PlayerView | undefined) {
  if (suggestionId !== 'garrisonLock' || !view) return null;
  const unit = view.units.find((u) => u.owner === view.me && u.occupation_lock != null);
  return unit ? view.cities.find((c) => c.pos.q === unit.pos.q && c.pos.r === unit.pos.r) ?? null : null;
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
  // Switching wounded units can keep the same Heal target while replacing the keyed phone sheet.
  const sheetSelection = useGame((s) => target?.kind === 'control' && SHEET_CONTROLS.has(target.name)
    ? s.selection : null);
  const onKindRef = useRef(onTargetKind);
  onKindRef.current = onTargetKind;
  useEffect(() => {
    if (!target) { setRect(null); onKindRef.current?.('default'); return; }
    // Null, not '': a new target whose first measure finds nothing (a tile under a panel) must still clear the old ring.
    let frame = 0, last: string | null = null, lastKind: TargetAnchorKind | null = null, marked: HTMLElement | null = null, jumps = 0, jumpedAt = -Infinity;
    let bring: (() => void) | null = null, brings = 0, broughtAt = performance.now();
    let revealed: HTMLElement | null = null;
    const askedAt = performance.now();
    const measure = () => {
      // A control that only shows on hover (a technology's +) stays shown while the advisor points at it.
      // On the phone's Research page the card's filled Research steps back while the ring is on its buttons (research.css).
      const found = target.kind === 'control' && (target.name === 'queueTech' || target.name === 'tech') ? targetElement(target) : null;
      const el = found && (target.kind === 'control' && target.name === 'queueTech' || found.closest('.m-rp')) ? found : null;
      if (el !== marked) { marked?.removeAttribute('data-advisor-target'); el?.setAttribute('data-advisor-target', ''); marked = el; }
      const next = targetRect(target);
      const key = next ? `${next.x},${next.y},${next.width},${next.height},${next.inset},${next.points}` : '';
      if (key !== last) { last = key; setRect(next); }
      // A phone's card, race strip, sheet and turn bar cover much of the map: a tile the step names that is hidden
      // under them (or off screen) is brought into the clear part of the map.
      // The map's own reveal of a new selection can move it back under a layer, so it is tried again after a pause, a few times at most.
      if (target.kind === 'tile' && jumps < 3 && performance.now() - jumpedAt > 900 && inShell() && (!next || coveredOnPhone(next))) {
        jumps++;
        jumpedAt = performance.now();
        // The phone shell's first try keeps the selected unit in view too; a tile still covered after it gets the map alone.
        const s = useGame.getState(), unit = s.selection?.kind === 'unit' ? s.views?.[s.seat]?.units.find((u) => u.id === s.selection!.id) : null;
        s.jumpTo(jumps === 1 ? tileJump(target.hex, unit?.pos, mapViewport(), innerWidth, innerHeight) : target.hex, true);
      }
      // On the desktop a side panel can stand over the tile: bring it out once, as the step arrives, never against a later pan.
      const waited = performance.now() - askedAt;
      if (target.kind === 'tile' && !next && !inShell() && jumps < 1 && waited > 800 && waited < 1500 && tileInWindow(target.hex)) {
        jumps++;
        useGame.getState().jumpTo(target.hex, true);
      }
      // A control still without a ring (its sheet slid in after the first tries, or its row scrolls sideways) is brought into view again, a few times at most.
      // Once it has had its ring, the scroll belongs to the player: opening Raze below it must not be pulled back up.
      if (target.kind === 'control' && bring) {
        const control = targetElement(target);
        if (next) revealed = control;
        else if ((control ? control !== revealed : !revealed) && brings < 6 && performance.now() - broughtAt > 500) { brings++; broughtAt = performance.now(); bring(); }
      }
      const kind = target.kind === 'control' ? targetAnchorKind(targetElement(target)) : 'default';
      if (kind !== lastKind) { lastKind = kind; onKindRef.current?.(kind); }
      // The map camera can glide and pan; follow it on every frame.
      frame = requestAnimationFrame(measure);
    };
    measure();
    // A build card or technology further down its list is brought into view inside its own panel; checked again
    // once a phone's sheet has slid up and has its height.
    const onPhone = inShell();
    // Reveal the recommended action once. Later taps belong to the player.
    if (onPhone && target.kind === 'control') {
      const row = targetElement(target)?.closest<HTMLDetailsElement>('.prod-picker-row');
      if (row) row.open = true;
    }
    let afterExpand = 0;
    let releaseSheet: (() => void) | undefined;
    const bringIntoView = () => {
      if (target.kind !== 'control') return;
      const el = targetElement(target), r = el?.getBoundingClientRect();
      if (el?.closest('.prod-picker-row:not([open])')) return;
      // A lesson can reveal a secondary action (Automate, Heal, Upgrade...) in the full sheet.
      // The phone shell's city tray shows a strip of builds; one not in it (an older unit, a long list) is on the city page.
      if (!el && onPhone && !releaseSheet && (SHEET_CONTROLS.has(target.name) || (SHELL_BUILDS.has(target.name) && document.querySelector('.m-city-host')))) {
        releaseSheet = expandForAdvisor();
        if (releaseSheet) afterExpand = requestAnimationFrame(bringIntoView);
      }
      if (onDockOverflow && el) {
        const area = el.closest<HTMLElement>('.unit-panel-body, .city-panel');
        if (area) {
          if (!revealDockControl(el, area)) onDockOverflow();
          return;
        }
      }
      // A tree node, or a build card in a phone's sheet, can sit cut off at the edge of its own scroll area while still inside the window.
      const box = el?.closest('.tree-scroll, .m-bcards, .m-sheet-body')?.getBoundingClientRect();
      const clipped = !!box && !!r && (r.top < box.top || r.bottom > box.bottom || r.left < box.left || r.right > box.right);
      if (el && r && (r.top < 0 || r.bottom > innerHeight || clipped || !targetRect(target))) el.scrollIntoView({ block: clipped ? 'nearest' : 'center', inline: 'nearest' });
    };
    if (onPhone) bring = bringIntoView;
    const scrolls = (onPhone ? [150, 600] : [150]).map((delay) => window.setTimeout(bringIntoView, delay));
    return () => {
      releaseSheet?.();
      cancelAnimationFrame(afterExpand);
      cancelAnimationFrame(frame);
      scrolls.forEach((t) => window.clearTimeout(t));
      marked?.removeAttribute('data-advisor-target');
    };
  }, [sheetSelection, onDockOverflow, target?.kind, target?.kind === 'tile' ? `${target.hex.q},${target.hex.r}` : target?.kind === 'control' ? `${target.name}:${target.value}` : '']);
  if (!rect) return null;
  return <div className={`advisor-ring${rect.tile ? ' map-target' : ''}${rect.inset ? ' advisor-ring--inset' : ''}${rect.onFill ? ' advisor-ring--on-fill' : ''}${placed ? ' advisor-ring--place' : ''}${still ? ' still' : ''}`} data-testid="advisor-ring" aria-hidden="true"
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
  const citiesOpen = useGame((s) => s.citiesOpen);
  const diplomacyOpen = useGame((s) => s.diplomacyOpen);
  const diplomacyTakeover = useGame((s) => s.diplomacyTakeover);
  const pings = useGame((s) => s.pings);
  const airHealing = useGame((s) => (view ? s.airHeld[view.me]?.healing?.length ?? 0 : 0));
  const overlays = useOverlays();
  const tableView = useStance(tableViewOf), tableMoved = useRef(false);
  const turn = view?.turn;
  useEffect(() => {
    if (!view) return;
    if (citiesOpen) markSeen('cities', view.turn);
    if (diplomacyOpen || diplomacyTakeover) markSeen('diplomacy', view.turn);
    if (overlays.yields) markSeen('mapYields', view.turn);
    if (pings.some((ping) => ping.from === view.me && ping.turn === view.turn)) markSeen('teamPing', view.turn);
    // Heal on an aircraft is a client hold, not an order, so discoveriesUsed cannot see it.
    if (airHealing > 0 && !useAdvisor.getState().seen.includes('airHeal')) markSeen('airHeal', view.turn);
  }, [citiesOpen, diplomacyOpen, diplomacyTakeover, overlays.yields, pings, view, markSeen, airHealing]);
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

/** `shell`: drawn in the phone-native shell (GameScreen passes it), where the card is a one-line toast and a ring is the call. */
export function Advisor({ shell = false }: { shell?: boolean } = {}) {
  const card = useRef<HTMLElement>(null);
  const touch = useCoarsePointer();
  const touchQueue = useCoarsePointer(true) || shell;
  const [liveAnchorKind, setLiveAnchorKind] = useState<TargetAnchorKind | null>(null);
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const selection = useGame((s) => s.selection);
  const diplomacyTeam = useGame((s) => (s.diplomacyOpen ? s.diplomacyTeam : null));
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
  // The phone shell's empire page keeps the card up: a diplomacy tip's second step rings its Make a deal or Give Gold.
  // While pinning, a map click pins a tile, so a lesson that asks for one would mislead.
  const paused = useGame((s) => s.pinMode || !!s.busy || !!s.endTurnConfirmation || (s.reportOpen && !(s.techOpen && hasHeldReportRequest(s))) || (s.diplomacyOpen && !shell) || !!s.ready[s.seat] ||
    (s.client?.kind === 'remote' && s.net?.conn !== 'open'));
  const [blockingOverlay, setBlockingOverlay] = useState(false);
  useEffect(() => {
    const check = () => setBlockingOverlay(!!document.querySelector('[data-game-overlay]:not([data-dismissible])'));
    check();
    const observer = new MutationObserver(check);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-game-overlay', 'data-dismissible'] });
    const unsubscribe = useGame.subscribe(check);
    return () => { observer.disconnect(); unsubscribe(); };
  }, []);
  const place = useGame((s) => s.place);
  const placingTile = place?.intent === 'tile' ? place.city : null;
  const placingBuild = place && place.intent !== 'tile' ? { city: place.city, building: place.building, intent: place.intent, improvement: place.improvement ?? null } : null;
  const guideOpen = useGuide((s) => s.open);
  const { active: celebration, holding } = useCelebration();
  // The turn's Losses card sits where the advisor's card does: it stands down until the card is closed.
  const lossesShown = useLossesShown((s) => s.shown);
  // Choosing a mission's city is a question of its own: the card stands down until it is answered, as the moments do.
  const pickingMission = useMissionsUi((s) => !!s.picking);
  // Your fights playing one at a time (#2097): the card would cover the playback strip and its Skip.
  const fightsPlaying = useFightsPlaying();
  // Before the fights start, while their sprite sheets load, it stands down too, so it never flashes up first.
  const fightsLoading = useGame((s) => !!s.anim?.hold && !!s.anim.plan?.queue && !s.anim.plan.queue.replay);
  const { enabled, seen, turnSkipped, practice, tips, locks, discoveryTurn, gameKey: advisorGame, lastObservedTurn, markSeen, skip, setEnabled, noteTip, observeGame } = useAdvisor();
  // Establish game scope before practice/discovery effects run so switching with restored orders records into the new game.
  const gameKey = advisorGameKey(client);
  const awaitingGameSync = Boolean(view && isNewGameScope({ gameKey: advisorGame, lastObservedTurn, discoveryTurn, tips }, view.turn, gameKey));
  useEffect(() => { if (view) observeGame(view, gameKey); }, [view, gameKey, awaitingGameSync, observeGame]);
  usePractice(gameKey);
  const overlays = useOverlays();
  const tableView = useStance(tableViewOf);
  const stripAim = useForecastAim((s) => s.aim);
  // Touch and phone skip the welcome card; record it seen right away so later lessons and Return ownership stay in sync.
  useEffect(() => {
    if ((touch || shell) && enabled && view?.turn === 1 && !seen.includes('welcome')) markSeen('welcome');
  }, [touch, shell, enabled, view?.turn, seen, markSeen]);
  const [, refreshPlan] = useState(0);
  useEffect(() => {
    if (!view || !enabled || loadedWasmModule()) return;
    let active = true;
    void loadWasmModule().then(() => { if (active) refreshPlan((n) => n + 1); }).catch(() => { /* Basic guidance remains available. */ });
    return () => { active = false; };
  }, [view, enabled]);
  const hidden = paused || blockingOverlay || guideOpen || holding || !!celebration || lossesShown || fightsPlaying || fightsLoading || pickingMission || !enabled || !view || view.finished;
  const turnLabel = document.querySelector<HTMLElement>('.seatbar .cta-label')?.textContent?.trim()
    ?? document.querySelector<HTMLElement>('[data-advisor-target="turn-next"]')?.getAttribute('aria-label')?.replace(/^Next decision: /, '') ?? undefined;
  // A timed game's Turn medallion shows its clock in place of "Turn" (mobile/shell/CommandCluster.tsx).
  const turnClock = !!document.querySelector('.m-turn [role="timer"]');
  // Nothing to plan while the card is hidden (a takeover, the Guide, a paused game) or before observeGame resets a switched game's history.
  const hostQuote = useAdvisorQuotes(view);
  const advice = view && !hidden && !awaitingGameSync ? advisorSuggestion({ view, orders: orders[seat] ?? [], errors: errors[seat], selection,
    humans: humans.length, remote: client?.kind === 'remote', paused: gamePaused, canPing: useGame.getState().canPing(), pingArmed, canSuggestDeal: canQuoteDeal(client), dealPrice: (team, kind) => dealPrice(client, view, orders[seat] ?? [], team, kind, hostQuote), discoveryTurn, yieldsVisible: overlays.yields, tableView, touch, phone: shell, shell, diplomacyTeam, touchQueue, techOpen, mode, turnLabel, turnClock, placingTile, placingBuild, placePreview: place?.preview ?? null, local: useGame.getState(),
    researchQueueDrained: report?.events[seat]?.some((event) => event.type === 'ResearchQueueAdvanced' && event.player === view.me && event.next === null),
    events: report?.turn === view.turn - 1 ? report.events[seat] : [],
    eraUp: eraEntryFromReport(report, view, seat, reportHistory),
    // This turn's surprise wars count (#2099), so the reason line states real odds on the turn War is declared.
    forecast: client ? warForecast(client, view, orders[seat] ?? []).forecast : undefined,
    stripAim: stripAim && shell ? { unit: stripAim.unit.id, target: stripAim.target } : null }, seen,
    itemsForTurn(turnSkipped, view.turn), practice, tips, locks) : null;
  // While map placement is open, only the suggestion guiding that placement keeps showing (its current step rings the tile).
  // On the phone a previewed tile moves it on to the aim tray's button (buyConfirm).
  const placeStep = (a: typeof advice) => { const t = a?.steps[a.current]?.target; return t?.kind === 'tile' || (t?.kind === 'control' && t.name === 'buyConfirm'); };
  const suggestion = placingTile !== null
    ? (advice?.tip && advice.current >= 2 && placeStep(advice) ? advice : null)
    : placingBuild !== null
      ? (advice && (advice.id === `city:${placingBuild.city}` || advice.id === 'tileImprovements') && placeStep(advice) ? advice : null)
      : advice;
  const activeStep = suggestion?.steps[suggestion.current];
  const stepTargetKey = activeStep?.target?.kind === 'control' ? `${activeStep.target.name}:${activeStep.target.value ?? ''}` : activeStep?.target?.kind === 'tile' ? `${activeStep.target.hex.q},${activeStep.target.hex.r}` : '';
  useEffect(() => { setLiveAnchorKind(null); }, [stepTargetKey]);
  const tipKey = !hidden && suggestion?.tip ? suggestion.id.slice('tip:'.length) : null;
  // A support tip's last step points at the city, which the unit panel and the card can cover: bring it to the free map.
  const supportCity = !hidden && suggestion?.id.startsWith('tip:support:') && suggestion.current === 1 ? suggestion.steps[1]?.target : null;
  useEffect(() => { if (supportCity?.kind === 'tile') useGame.getState().jumpTo(supportCity.hex); }, [supportCity?.kind === 'tile' ? `${supportCity.hex.q},${supportCity.hex.r}` : null]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (tipKey && view) noteTip(tipKey, view.turn); }, [tipKey, view?.turn, noteTip]);
  const showing = !hidden && suggestion ? suggestion.id : null;
  const tileTarget = !hidden && activeStep?.target?.kind === 'tile';
  useEffect(() => { useAdvisor.setState({ showing, tileTarget }); return () => useAdvisor.setState({ showing: null, tileTarget: false }); }, [showing, tileTarget]);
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
  // The desktop's placement card. In the phone shell the step docks in the aim tray's foot instead, as for Buy a tile
  // (mobile/shell/shared.css excludes .in-placement from every phone advisor rule).
  const placing = !!placingBuild && !modal;
  const inPlacement = placing && !shell;
  const placementMode = derivePlacementMode({ hidden, hasSuggestion: !!suggestion, hasModal: !!modal, inPlacement, shell });
  const [placement, setPlacement] = useState<AdvisorPlacement>(() => initialPlacement(placementMode));
  // Measure the full card once per layout. Measuring the strip as a new candidate would
  // immediately make the collision disappear and alternate between the two layouts.
  const [foot, setFoot] = useState<{ key: string; rect: PlacementBox; expanded: boolean } | null>(null);
  const showFullCard = useCallback(() => setFoot(null), []);
  const decided = useRef('');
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
    const stepKey = `${placementMode}:${suggestion?.id ?? ''}:${suggestion?.current ?? -1}`;
    if (placementMode !== 'desktop') {
      decided.current = '';
      if (foot) setFoot(null);
    }
    const resetBaseline = lastPlacementKey.current.key !== stepKey || lastPlacementKey.current.modal !== modal;
    lastPlacementKey.current = { key: stepKey, modal };
    if (placementMode === 'hidden' || placementMode === 'phone-slot') {
      // Hidden clears stale geometry; the phone shell keeps its toast in one CSS slot so no RAF loop is needed.
      commit(initialPlacement(placementMode));
      return;
    }
    if (!suggestion) return;
    let activeBaseline: AdvisorPlacement = resetBaseline ? initialPlacement(placementMode) : committedPlacement.current;
    if (activeBaseline.kind !== placementMode) activeBaseline = initialPlacement(placementMode);
    let frame = 0;
    const measure = () => {
      const el = card.current;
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
        let target: DOMRect | null = null;
        if (step?.target?.kind === 'control') target = targetElement(step.target)?.getBoundingClientRect() ?? null;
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
          setFoot(null);
          return;
        }
        if (compact) {
          const line = el.querySelector<HTMLElement>('.advisor-step')!;
          const text = line.querySelector('strong')!;
          // A list control scrolls into the shortened panel once, as usual. A map target cannot.
          const inside = step?.target?.kind === 'control' && panel?.contains(targetElement(step.target));
          if (box.height > 64 || line.scrollWidth > line.clientWidth || text.offsetHeight > 2 * parseFloat(getComputedStyle(text).lineHeight) + 1
              || (target && !inside && cardCovers([target], box))) {
            setFoot(null);
            return;
          }
          frame = requestAnimationFrame(measure);
          return;
        }
        let selectedTile: DOMRect | null = null;
        if (selection) {
          const entity = selection.kind === 'unit' ? view?.units.find((u) => u.id === selection.id) : selection.kind === 'city' ? view?.cities.find((c) => c.id === selection.id) : null;
          const p = entity && tileOnScreen(entity.pos);
          if (p) selectedTile = new DOMRect(p.x - p.radius, p.y - p.radius, 2 * p.radius, 2 * p.radius);
        }
        // The tile an open touch or site card describes. Not the card itself: it makes way for this one, and the two would chase each other.
        const inspected = useMapTouch.getState().touchInfo?.hex;
        const inspectedAt = inspected && tileOnScreen(inspected);
        const inspectedTile = inspectedAt ? new DOMRect(inspectedAt.x - inspectedAt.radius, inspectedAt.y - inspectedAt.radius, 2 * inspectedAt.radius, 2 * inspectedAt.radius) : null;
        // The garrison lesson points at Diplomacy, but its held city must remain visible too.
        const heldCity = garrisonCardCity(suggestion.id, view);
        const heldAt = heldCity && tileOnScreen(heldCity.pos);
        const heldTile = heldAt ? tileCardBlocker(heldAt.x, heldAt.y, heldAt.radius) : null;
        // Also keep clear of the map tools and the player's own cities with their banners (drawn above the tile).
        const selectedControl = selection?.kind === 'city' ? document.querySelector('.city-panel [data-advisor="automate"]')?.getBoundingClientRect() ?? null : null;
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
        const every = [target, ...race, selectedTile, inspectedTile, selectedControl, heldTile, tools, legend, connection, feedback, ...ownCities, ...named].filter((r): r is DOMRect => !!r && r.width > 0);
        const clearOf = (rects: DOMRect[]) => (top: number) => rects.every((r) => top + box.height + 8 <= r.top || top >= r.bottom + 8);
        // Keep the step target, the selection, and an open Settle legend and its controls visible.
        const isMust = (r: DOMRect) => r === target || race.includes(r) || r === selectedTile || r === inspectedTile || r === selectedControl || r === heldTile || r === legend || r === feedback || (legend !== null && r === tools);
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
        // The edges belong to the free map: never slide over the Victory race sidebar, Age cards, This Turn, minimap, an open unit or city panel, or the connection banner.
        const panelElements = [...document.querySelectorAll('.game .leader-ribbon, .game .lr-popover, .game .sidebar-goal, .game .ms-side, .game .age-cards, .game .turn-action-dock, .game .turn-details, .d-rail, .minimap, .unit-panel, .city-panel, .game .conn-banner')];
        const panels = panelElements.map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0);
        const coversPanel = innerWidth <= 960 && cardCovers(panels, fallback);
        let relaxedCities = false;
        // Named units count when an edge can clear them too; otherwise the card places as if they were not named.
        const others = every.filter((r) => !named.includes(r));
        // The card keeps its place while it covers nothing. While the map moves it also stays over a banner or the map
        // tools, never over what the step is about, and is placed afresh once the map rests.
        const view2d = mapViewport(), camera = view2d ? `${view2d.x},${view2d.y},${view2d.zoom},${view2d.table?.lean},${view2d.table?.turn}` : '';
        if (moved.current.camera !== camera) moved.current = { camera, at: moved.current.camera === null ? -Infinity : performance.now() };
        const panning = performance.now() - moved.current.at < 400;
        const inWindow = box.left >= 0 && box.right <= innerWidth && box.top >= 64 && box.top <= floor;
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
          search: for (const rects of passes) for (const beside of underBanner ? [[], panels] : [panels]) {
            for (const edgeTop of edgeTops) {
              const candidate = cardEdgePosition([...rects, ...panels], box.width, box.height, innerWidth, edgeTop, beside);
              if (candidate !== null) {
                nextLeft = candidate;
                next = edgeTop === home ? null : edgeTop;
                relaxedCities = rects === withoutCities;
                break search;
              }
            }
          }
          // A narrow window has no place clear of the side panels too: the control the step rings still wins.
          if (nextLeft === null && target && (step?.target?.kind === 'control' ? cardCovers([target], fallback) : !slotFits([target]))) {
            // A tile gives up the clear ring around it before the tile itself is covered.
            const tight = [[target]];
            if (step?.target?.kind === 'tile') tight.push([new DOMRect(target.x + target.width / 4, target.y + target.height / 4, target.width / 2, target.height / 2)]);
            else if (selectedTile) tight.unshift([target, selectedTile]);
            last: for (const rects of tight) {
              for (const edgeTop of edgeTops) {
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
        nextPlacement = { kind: 'desktop', top: next, left: nextLeft };
        if (layout !== decided.current) {
          decided.current = layout;
          // Keep at least 110px of usable panel, as for a connection banner over the dock.
          if (column && column.height > 110 + 72) {
            const full = new DOMRect((nextLeft ?? innerWidth / 2) - box.width / 2, next ?? home, box.width, box.height);
            const strip = new DOMRect(column.left, bottom - 64, column.width, 64);
            const outside = panelElements.filter((e) => e !== panel).map((e) => e.getBoundingClientRect());
            const needsStrip = relaxedCities || cardCovers(panels, full);
            // A card held during a pan can still need the city retry at rest. Decide again then.
            if (panning && !needsStrip) decided.current = '';
            if (needsStrip && !cardCovers(outside, strip)) {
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
  }, [placementMode, suggestion?.id, suggestion?.current, modal, selection, view, foot, stepTargetKey, touch]);
  if (hidden || !suggestion) return null;
  const asked = suggestion.steps[suggestion.current];
  const step = asked && shell ? shellMoveStep(asked, mode === 'move') : asked;
  const welcome = suggestion.id === 'welcome';
  const lesson = suggestion.acknowledge && !welcome;
  // The player's own seal names the speaker; no eyebrow word.
  const seal = view && <span className="advisor-seal" aria-hidden="true"><FactionMark faction={view.players.find((p) => p.id === view.me)?.faction ?? 'Switzerland'} size={20} /></span>;
  // Never apply stale geometry from another mode even for a single render before useLayoutEffect commits.
  const activePlacement = placement.kind === placementMode ? placement : initialPlacement(placementMode);
  const cardStyle = placementStyle(compact ? { kind: 'in-placement', rect: foot.rect } : activePlacement, innerHeight);
  const resolvedStepTarget = step?.target?.kind === 'control' ? targetElement(step.target) : null;
  const effectiveAnchorKind = liveAnchorKind ?? targetAnchorKind(resolvedStepTarget);
  const content = <>
    {/* Inside a dialog, only ring a control in that dialog: anything behind it can't be clicked. */}
    <AdvisorRing target={pointing || modal && !(step?.target?.kind === 'control' && modal.contains(resolvedStepTarget)) ? null : step?.target ?? null} still={!animationsOn} placed={placing && step?.target?.kind === 'tile'} onTargetKind={setLiveAnchorKind}
      onDockOverflow={compact && step?.target?.kind === 'control' ? showFullCard : undefined} />
    <aside ref={card} className={`advisor-card${welcome ? ' welcome' : ''}${modal ? ' in-dialog' : ''}${compact ? ' in-placement dock-foot' : inPlacement ? ' in-placement' : ''}`}
      style={cardStyle}
      data-overlay-slot="story-hint" data-testid="advisor" data-advisor-id={suggestion.id} data-advisor-control={step?.target?.kind === 'control' ? step.target.name : undefined} aria-label="Advisor" onKeyDown={(e) => e.stopPropagation()}>
      {(modal || inPlacement) && seal}
      <div className="advisor-copy" role="status" aria-live="polite" aria-atomic="true">
        <h3>{seal}<span>{suggestion.title}</span></h3>
        <p>{keepTurns(suggestion.why)}</p>
        {/* The how-it-works line is for reading before acting: step 1 only, so later steps leave the map clear. */}
        {/* Once a unit on the city is in hand (step 1 rings its Open city link) the player has read it: the shorter card
            then fits beside the map's panels instead of over the selection. */}
        {suggestion.detail && suggestion.current === 0 && !(step?.target?.kind === 'control' && step.target.name === 'openCity') && <p className="advisor-detail">{suggestion.detail}</p>}
      </div>
      {step && <div className="advisor-step">{suggestion.steps.length > 1 && <span className="advisor-count">Step {suggestion.current + 1} of {suggestion.steps.length}</span>}
        <strong>{stepInstruction(step, effectiveAnchorKind, anchorLabel(step.target, resolvedStepTarget))}</strong>{step.key && <Kbd>{step.key}</Kbd>}{modal && <span className="advisor-dialog-why">{keepTurns(suggestion.why)}</span>}
      </div>}
      <div className="advisor-actions">
        {foot && <button className="advisor-link" aria-expanded={foot.expanded}
          onClick={() => setFoot({ ...foot, expanded: !foot.expanded })}>Why?</button>}
        {welcome ? <button className="btn primary" onClick={() => markSeen('welcome')}>Continue {!touch && <Kbd>Return</Kbd>}</button>
          : suggestion.tip ? (suggestion.steps.some((st) => st.target)
              // A ring is the call to action; dismissing it stays a quiet link.
              ? <button className="advisor-link" onClick={() => skip(suggestion.id, view!.turn)}>Not now</button>
              : <button className="btn primary" onClick={() => skip(suggestion.id, view!.turn)}>Got it</button>)
            // In the phone shell a ring is the call: Got it stays a quiet link beside it.
            : lesson && !inPlacement ? <button className={shell && step?.target ? 'advisor-link' : 'btn primary'} onClick={() => markSeen(suggestion.id, view!.turn)}>Got it</button>
            : <button className="advisor-link" onClick={() => skip(suggestion.id, view!.turn)}>Not now</button>}
        {!compact && <button className="advisor-link" onClick={() => setEnabled(false)}>Turn off</button>}
      </div>
    </aside>
  </>;
  return modal ? createPortal(content, modal) : content;
}

export function AdvisorSettings() {
  const { enabled, setEnabled, practice, resetPractice } = useAdvisor();
  const practised = Object.values(practice).some((n) => (n ?? 0) > 0);
  const [reset, setReset] = useState(false);
  useEffect(() => { if (!reset) return; const t = window.setTimeout(() => setReset(false), 2500); return () => window.clearTimeout(t); }, [reset]);
  return <div className="hint-settings" onKeyDown={(e) => { if (e.key !== 'Escape') e.stopPropagation(); }}>
    <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Show the advisor</label>
    <div className="hint-settings-foot"><span>On by default. Steps you already know, like moving a unit, stop showing after a few turns.</span>
      {practised ? <button onClick={() => { resetPractice(); setReset(true); }}>Show every step again</button>
        : reset && <span role="status">Every step will show again.</span>}</div>
  </div>;
}
