import { itemName } from '../data';
import { dealsOn } from '../deals';
import { empireTitle, isTeamAlive } from '../empires';
import type { DismissibleOverlay } from '../gameplayKeys';
import { LENSES, LENS_NAMES } from '../map/lenses';
import { OVERLAYS, OVERLAY_NAMES, toggleOverlay } from '../map/overlays';
import { hiddenEmpire } from '../offerStatus';
import { accountsEnabled } from '../platform/accounts';
import type { State } from '../store';
import { pendingDecisions } from '../turnFlow';
import { topics } from './commandTopics';
import { GUIDE_SECTIONS, useGuide } from './guideState';
import { missionsOn } from '../missions/model';

export type MenuPage = 'menu' | 'settings' | 'account' | 'earlier';
/**
 * `stays`: the bar and any open screen stay up when it is chosen. Its label then changes, so `name` is what a search
 * ranks: the row must keep its place under the highlight.
 */
export interface Destination { label: string; detail: string; aliases: string; name?: string; stays?: boolean; go(): void;
  /** Something to look up, listed once the player types. */
  topic?: boolean;
  /** What it is, shown while it is highlighted. */
  text?: string[];
  /** A part of the Guide: its paragraphs. One that holds the searched words is found by them, and shown. */
  body?: string[] }
const row = (label: string, detail: string, aliases: string, go: () => void): Destination => ({ label, detail, aliases, go });
const normalize = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/[‘’]/g, "'").replace(/[‐-―]/g, '-').trim();

const FILLER = new Set('a an the of what whats what\'s is are does do how i my to can'.split(' '));
const hasWords = (text: string, words: string[]) => {
  const starts = text.split(/[^\p{L}\p{N}'-]+/u);
  return words.every((word) => starts.some((start) => start.startsWith(word)));
};

export function searchDestinations(rows: Destination[], query: string) {
  const q = normalize(query);
  if (!q) return rows.filter((entry) => !entry.topic);
  // "What is steel?" looks up steel.
  const typed = q.replace(/\?/g, '').split(/\s+/).filter(Boolean), asked = typed.filter((word) => !FILLER.has(word));
  const words = asked.length ? asked : typed;
  if (words.length < typed.length) return searchDestinations(rows, words.join(' '));
  return rows.flatMap((entry) => {
    const name = normalize(entry.name ?? entry.label);
    const aliases = normalize(entry.aliases);
    const text = name + ' ' + aliases + ' ' + normalize(entry.detail);
    // Something to look up matches from the start of a word: "orders" is not "Borders".
    if (!(entry.topic ? hasWords(text, words) : words.every((word) => text.includes(word)))) {
      const found = q.length < 3 ? undefined : entry.body?.find((paragraph) => hasWords(normalize(paragraph), words));
      return found ? [{ entry: { ...entry, text: [found] }, rank: 5 }] : [];
    }
    const rank = name === q ? 0 : aliases.split(' ').includes(q) ? 1 : name.startsWith(q) ? 2 : name.includes(q) || aliases.includes(q) ? 3 : 4;
    return [{ entry, rank }];
  }).sort((a, b) => a.rank - b.rank).map(({ entry }) => entry);
}

/** Only the current seat's view supplies names. No entry may issue an order. */
export function destinations(s: State, menu: (page: MenuPage) => void, sidebar: (page: 'turn' | 'race') => void) {
  const view = s.views?.[s.seat];
  if (!view) return [];
  const orders = s.orders[s.seat] ?? [], errors = s.errors[s.seat] ?? [];
  const overview = (citiesTab: State['citiesTab']) => () => s.set({ citiesOpen: true, citiesTab });
  const diplomacy = (diplomacyTab: State['diplomacyTab'], diplomacyTeam: number | null = null, dealsTab: State['dealsTab'] = 'treaties') =>
    () => s.set({ diplomacyOpen: true, diplomacyTab, diplomacyTeam, dealsTab });
  const report = (reportTurn: number | null) => () => s.set({ reportOpen: true, reportTurn, reportFocus: undefined, reportArrow: null });
  const trade = !view.diplomacy.legacy && dealsOn(view);
  const cityTabs = {
    cities: row('Cities', 'Overview', 'production buildings population economy', overview('cities')),
    army: row('Army', 'Overview', 'military units upgrades aircraft', overview('army')),
  } satisfies Record<State['citiesTab'], Destination>;
  const deals = {
    treaties: row('Quick deals', 'Diplomacy', 'trade trading treaties gold', diplomacy('trade')),
    buy: row('Buy resources', 'Quick deals', 'trade imports', diplomacy('trade', null, 'buy')),
    sell: row('Sell resources', 'Quick deals', 'trade exports', diplomacy('trade', null, 'sell')),
  } satisfies Record<State['dealsTab'], Destination>;
  const diplomacyTabs = {
    inbox: [row('Diplomacy', 'Empires', 'inbox offers peace allies war' + (trade ? '' : ' trade deals treaties'), diplomacy('inbox'))],
    trade: trade ? Object.values(deals) : [],
    relations: [row('Relations', 'Diplomacy', 'alliances wars', diplomacy('relations'))],
  } satisfies Record<State['diplomacyTab'], Destination[]>;
  const screens = {
    cities: Object.values(cityTabs),
    research: [row('Research', 'Technology tree', 'tech technologies science', () => s.set({ techOpen: true }))],
    diplomacy: Object.values(diplomacyTabs).flat(),
    victory: [row('Victory race', missionsOn(view) ? 'Missions' : 'Score ledger', 'vp points goals', () => s.set({ vpExpanded: true }))],
    report: s.report ? [row('Turn report', 'Last turn', 'history events battles log', report(null))] : [],
    guide: [row('How to Play', 'Guide', 'help rules guide', () => useGuide.getState().show())],
  } satisfies Record<DismissibleOverlay, Destination[]>;
  const rows = Object.values(screens).flat();
  rows.push(
    row('This Turn', 'Pending orders', 'decisions tasks', () => sidebar('turn')),
    row('Rivals', 'Victory race', 'standings leaderboard rankings', () => sidebar('race')),
    row('Settings', 'Menu', 'options audio music effects volume graphics preferences', () => menu('settings')),
    row('Menu', 'Settings and files', 'game save file pause resume', () => menu('menu')),
    row('Map', 'Return to map', 'world', () => s.select(null)));
  if (accountsEnabled()) rows.push(row('Account', 'Menu', 'sign in', () => menu('account')));
  if (s.client?.kind === 'wasm' && view.turn > 1) rows.push(row('Earlier turns', 'Menu', 'autosaves', () => menu('earlier')));
  if (!s.ready[s.seat] && pendingDecisions(view, orders, errors, s).length)
    rows.push(row('Next decision', 'This Turn', 'idle pending', () => s.nextDecision()));
  for (const lens of LENSES) rows.push(row(LENS_NAMES[lens] + ' lens', 'Map', lens === 'settle' ? 'settlement sites' : '', () =>
    window.dispatchEvent(new CustomEvent('legatum:choose-lens', { detail: lens }))));
  for (const overlay of OVERLAYS) rows.push(row(OVERLAY_NAMES[overlay], 'Toggle map overlay', 'tiles', () => toggleOverlay(overlay)));
  for (const section of GUIDE_SECTIONS) rows.push(row(section.label, 'Guide', section.id === 'controls' ? 'keyboard shortcuts hotkeys' : '',
    () => useGuide.getState().show(section.id)));
  for (const city of view.cities) rows.push(row(city.name, (city.owner === view.me ? 'Your city' : 'City') + ' · ' + city.pos.q + ', ' + city.pos.r,
    city.is_capital ? 'capital' : '', () => s.select({ kind: 'city', id: city.id }, true)));
  for (const { team } of view.standings) {
    if (view.diplomacy.legacy || team === view.team || !isTeamAlive(view, team) || hiddenEmpire(view, team, orders, errors)) continue;
    rows.push(row(empireTitle(view, team), 'Empire · Diplomacy', 'civilization faction', diplomacy('inbox', team)));
  }
  rows.push(...topics(s));
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  for (const u of [...view.units, ...(view.aircraft ?? [])]) {
    if (u.owner !== view.me) continue;
    const type = itemName({ kind: 'Unit', unit: u.kind }, faction);
    const location = 'pos' in u ? u.pos.q + ', ' + u.pos.r : view.cities.find((c) => c.id === u.city)?.name;
    rows.push(row(u.name || type, (u.name ? type : 'Unit') + ' · ' + (location ?? 'Aircraft'), type,
      () => s.select({ kind: 'pos' in u ? 'unit' : 'air', id: u.id }, true)));
  }
  for (const r of [...s.reportHistory].reverse()) if (r.turn !== s.report?.turn)
    rows.push(row('Turn ' + r.turn, 'Turn report', 'history', report(r.turn)));
  return rows;
}
