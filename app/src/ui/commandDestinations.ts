import { empireLockText, empireOpenIn, empireSwitchOn } from '../empireUnlock';
import { showEmpire, showRelations, showTrade } from '../map/empireOpen';
import { goTo, useEmpire } from '../map/empire';
import { openPanel } from '../map/empirePanelShown';
import { isNoGoldPlayer, itemName } from '../data';
import { dealsOn } from '../deals';
import { empireTitle, isTeamAlive } from '../empires';
import type { DismissibleOverlay } from '../gameplayKeys';
import { toggleWholeMap } from '../map/camera';
import { LENSES, LENS_NAMES } from '../map/lenses';
import { OVERLAYS, OVERLAY_NAMES, toggleOverlay } from '../map/overlays';
import { useWholeMap } from '../map/wholeMap';
import { hiddenEmpire } from '../offerStatus';
import { accountsEnabled } from '../platform/accounts';
import type { State } from '../store';
import { pendingDecisions } from '../turnFlow';
import { isQuestion } from './ask/questions';
import { topics } from './commandTopics';
import { GUIDE_SECTIONS, useGuide } from './guideState';

export type MenuPage = 'menu' | 'settings' | 'account' | 'earlier' | 'feedback' | 'endGame';
/**
 * `stays`: the bar and any open screen stay up when it is chosen. Its label then changes, so `name` is what a search
 * ranks: the row must keep its place under the highlight.
 */
export interface Destination { label: string; detail: string; aliases: string; name?: string; stays?: boolean; go(): void;
  /** For things that can read the same, such as two Fighters in one city. */
  id?: string;
  /** It does something at once: see `mustPick`. */
  order?: boolean;
  /** Not an order given by name, or too much to lose for typing alone: it always waits for the player to pick it. */
  pick?: boolean;
  /** Something to look up, listed once the player types. */
  topic?: boolean;
  /** What it is, shown while it is highlighted. */
  text?: string[];
  /** A part of the Guide: its paragraphs. One that holds the searched words is found by them, and shown. */
  body?: string[];
  /** Found only by words in one of those paragraphs. */
  mention?: boolean }
const row = (label: string, detail: string, aliases: string, go: () => void): Destination => ({ label, detail, aliases, go });
const normalize = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/[‘’]/g, "'").replace(/[‐-―]/g, '-').trim();

/** The words of a question that don't say what it is about. "Works" is not one: it is in Munitions Works. */
const FILLER = new Set("a an the of what whats what's is are does do how i my to can for use used good with why need get make work mean you".split(' '));
const tokens = (text: string) => text.split(/[^\p{L}\p{N}'-]+/u).filter(Boolean);
// Keep hyphenated words and their parts so “Bosch” finds “Haber-Bosch”.
const wordStarts = (text: string) => tokens(text).flatMap(token => token.includes('-') ? [token, ...token.split('-')] : [token]);
/** Each word starts a word of the text: "orders" is not "Borders". */
const hasWords = (starts: string[], words: string[]) =>
  !!words.length && words.every(word => starts.some(start => start.startsWith(word)));

// The Guide keeps its paragraphs until the game view changes. Split them only once as the player types.
const paragraphWords = new WeakMap<string[], string[][]>();
function matchingParagraph(body: string[], words: string[]) {
  let index = paragraphWords.get(body);
  if (!index) {
    index = body.map(paragraph => wordStarts(normalize(paragraph)));
    paragraphWords.set(body, index);
  }
  return body[index.findIndex(starts => hasWords(starts, words))];
}

/** Keep "units" meaningful in other searches, and never turn a question into an order. */
const supplyAsked = (q: string) => /^(?:what|which)\s+units?\s+(?:needs?|uses?|requires?)\s+(?:the\s+)?(.+?)\s*[?.!]*$/.exec(q)?.[1];
const supplyTopic = (entry: Destination, name: string) =>
  (entry.detail === 'Industry good' || entry.detail === 'Strategic resource') && (normalize(entry.label) === name
    || (entry.label === 'Microchips' && /^(?:micro)?chips?$/.test(name)));

/** "What is Siege?" and "what are Munitions for" ask for the thing of that name, not for a question that shares the word. */
export const asksWhatIs = (query: string, entry?: Destination) => {
  if (!entry) return false;
  const q = normalize(query), supply = supplyAsked(q);
  if (supply) return supplyTopic(entry, supply);
  return q.replace(/^(what|who)('s| is| are| do| does) (an? |the )?|( (used |good )?for| do| mean)?\s*\?*$/g, '').trim() === normalize(entry.label);
};

/**
 * Finding is generous; doing is not. Enter at once does something only when its own name was typed, in whole or its first
 * letters, and no other action begins so: "skip", "end turn". Reached any other way ("how do I quit?", "buy spearman" for
 * Cancel buying Spearman), the player picks the row first.
 */
export function mustPick(query: string, [entry, ...rest]: Destination[]): boolean {
  if (!entry?.order) return false;
  const q = normalize(query);
  const names = (e: Destination) => e.order ? [e.label, e.name ?? e.label].map(normalize) : [];
  const typed = names(entry).includes(q) ? (e: Destination) => names(e).includes(q) : (e: Destination) => q.length > 2 && names(e).some((n) => n.startsWith(q));
  return !!entry.pick || isQuestion(query) || !typed(entry) || rest.some(typed);
}

export function searchDestinations(rows: Destination[], query: string): Destination[] {
  const q = normalize(query);
  if (!q) return rows.filter((entry) => !entry.topic);
  const supply = supplyAsked(q);
  const answer = supply && rows.find((entry) => supplyTopic(entry, supply));
  if (answer) return [answer];
  let found = ranked(rows, q);
  // "What is steel?" looks up steel, unless something is named that way.
  if (!found.some(({ rank }) => rank < 4)) {
    const words = tokens(q), asked = words.filter((word) => !FILLER.has(word));
    if (asked.length && asked.length < words.length) found = ranked(rows, asked.join(' '));
  }
  // Of equal matches, a place comes before a thing to look up.
  return found.sort((a, b) => a.rank - b.rank || Number(!!a.entry.topic) - Number(!!b.entry.topic)).map(({ entry }) => entry);
}

/** 0 the exact name, then an alias, the start of the name, part of it, any words, and 5 for words in a Guide paragraph. */
function ranked(rows: Destination[], q: string) {
  const words = q.split(/\s+/), looked = tokens(q);
  return rows.flatMap((entry) => {
    const name = normalize(entry.name ?? entry.label);
    const aliases = normalize(entry.aliases);
    const text = name + ' ' + aliases + ' ' + normalize(entry.detail);
    // The name as shown always matches, even "?".
    if (name !== q && !(entry.topic ? hasWords(wordStarts(text), looked) : words.every((word) => text.includes(word)))) {
      const found = q.length < 3 || !entry.body ? undefined : matchingParagraph(entry.body, looked);
      return found ? [{ entry: { ...entry, text: [found], mention: true }, rank: 5 }] : [];
    }
    const rank = name === q ? 0 : aliases.split(' ').includes(q) ? 1 : name.startsWith(q) ? 2 : name.includes(q) || aliases.includes(q) ? 3 : 4;
    // A place of that name or alias comes before a thing to look up: "scout" is your Scout, "war" is Diplomacy.
    // So does one whose first words are those: "buy" is Buy resources, before an order that can't be given now. An action that
    // must be picked gives way: "archer" is what an Archer is, not a strike on one.
    return [{ entry, rank: entry.topic && rank < 2 ? 1.5 + rank / 10 : !entry.topic && !entry.pick && rank === 2 && name.startsWith(q + ' ') ? 1.4 : rank }];
  });
}

/** Only the current seat's view supplies names. What the player can do is in `commandActions.ts`. */
export function destinations(s: State, menu: (page: MenuPage) => void, sidebar: (page: 'turn' | 'race') => void) {
  const view = s.views?.[s.seat];
  if (!view) return [];
  const orders = s.orders[s.seat] ?? [], errors = s.errors[s.seat] ?? [];
  const overview = (citiesTab: State['citiesTab']) => () => { if (!openPanel(citiesTab === 'army' ? 'Army' : 'Cities')) s.set({ citiesOpen: true, citiesTab }); };
  const diplomacy = (diplomacyTab: State['diplomacyTab'], diplomacyTeam: number | null = null, dealsTab: State['dealsTab'] = 'treaties') =>
    () => {
      // In the panel treaties and their prices are in Diplomacy, materials in Trade.
      const inPanel = diplomacyTab === 'relations' ? showRelations() : diplomacyTab === 'inbox' || (diplomacyTab === 'trade' && dealsTab === 'treaties') ? showEmpire(diplomacyTeam)
        : showTrade(diplomacyTab === 'market' || dealsTab === 'treaties' ? undefined : dealsTab);
      if (!inPanel) s.set({ diplomacyOpen: true, diplomacyTab, diplomacyTeam, dealsTab });
    };
  const report = (reportTurn: number | null) => () => s.set({ reportOpen: true, reportTurn, reportFocus: undefined, reportArrow: null });
  const trade = !view.diplomacy.legacy && dealsOn(view);
  const cityTabs = {
    cities: row('Cities', 'Overview', 'production buildings population economy change production', overview('cities')),
    army: row('Army', 'Overview', 'military units upgrades aircraft', overview('army')),
  } satisfies Record<State['citiesTab'], Destination>;
  // The Trade section calls them materials; the old window's rows say resources.
  const traded = empireSwitchOn() ? { name: 'materials', group: 'Trade', also: true } : { name: 'resources', group: 'Quick deals', also: false };
  const deals = {
    treaties: row('Quick deals', 'Diplomacy', 'trade trading treaties gold', diplomacy('trade')),
    buy: row(`Buy ${traded.name}`, traded.group, `${traded.also ? 'buy resources ' : ''}trade imports`, diplomacy('trade', null, 'buy')),
    sell: row(`Sell ${traded.name}`, traded.group, `${traded.also ? 'sell resources ' : ''}trade exports`, diplomacy('trade', null, 'sell')),
  } satisfies Record<State['dealsTab'], Destination>;
  const diplomacyTabs = {
    inbox: [row('Diplomacy', 'Empires', 'inbox offers peace allies declare war make peace treaty alliance gift send give gold borders' + (trade ? '' : ' trade deals treaties'), diplomacy('inbox'))],
    trade: trade ? Object.values(deals) : [],
    market: view.market?.length && !isNoGoldPlayer(view) ? [row('World market', 'Diplomacy', 'buy sell resources materials goods trade prices', diplomacy('market'))] : [],
    relations: [row('Relations', 'Diplomacy', 'alliances wars', diplomacy('relations'))],
  } satisfies Record<State['diplomacyTab'], Destination[]>;
  const screens = {
    cities: Object.values(cityTabs),
    research: [row('Research', 'Technology tree', 'tech technologies science', () => s.set({ techOpen: true }))],
    diplomacy: Object.values(diplomacyTabs).flat(),
    victory: [row('Victory race', 'Missions', 'vp points goals', () => s.set({ vpExpanded: true }))],
    report: s.report ? [row('Turn report', 'Last turn', 'history events battles log', report(null))] : [],
    guide: [row('How to Play', 'Guide', 'help rules guide tutorial', () => useGuide.getState().show())],
  } satisfies Record<Exclude<DismissibleOverlay, 'panel'>, Destination[]>;
  const rows = Object.values(screens).flat();
  rows.push(
    row('This Turn', 'Pending orders', 'orders decisions tasks', () => sidebar('turn')),
    row('Rivals', 'Victory race', 'standings leaderboard rankings stats statistics demographics compare', () => sidebar('race')),
    row('Settings', 'Menu', 'options audio music effects volume graphics preferences', () => menu('settings')),
    row('Menu', 'Settings and files', 'game file', () => menu('menu')),
    row('Map', 'Return to map', 'world', () => s.select(null)));
  // Once the Empire view is open it is the whole map, so each place has one row. A whole map shown before that still has its way back.
  const { ready, empire } = useEmpire.getState(), flat = empireSwitchOn() && ready, open = flat && empireOpenIn(s), { on } = useWholeMap.getState();
  if (!s.observer.active && on && !(open && empire)) rows.push(row('Go back on the map', 'Map', 'whole map return close', toggleWholeMap));
  else if (!s.observer.active && !open) rows.push(row('Whole map', 'Map', 'see all explored overview world fit', toggleWholeMap));
  if (open) rows.push(empire ? row('Tactical view', 'Map', 'close map zoom in units whole map go back return', () => goTo(false))
    : row('Empire view', 'Map', 'zoom out flat map strategy whole map see all explored overview world fit', () => goTo(true)));
  // Locked, it is still found, and says when it opens.
  else if (flat) rows.push({ ...row('Empire view', 'Map', 'zoom out flat map strategy', () => {}), stays: true, text: [empireLockText(view)] });
  if (accountsEnabled()) rows.push(row('Account', 'Menu', 'sign in', () => menu('account')));
  if (s.client?.kind === 'wasm' && view.turn > 1) rows.push(row('Earlier turns', 'Menu', 'autosaves undo turn go back rewind retry replay', () => menu('earlier')));
  if (!s.ready[s.seat] && pendingDecisions(view, orders, errors, s).length)
    rows.push(row('Next decision', 'This Turn', 'idle pending next unit next city', () => s.nextDecision()));
  for (const lens of LENSES) rows.push(row(LENS_NAMES[lens] + ' lens', 'Map', lens === 'settle' ? 'settlement sites' : '', () =>
    window.dispatchEvent(new CustomEvent('legatum:choose-lens', { detail: lens }))));
  for (const overlay of OVERLAYS) rows.push(row(OVERLAY_NAMES[overlay], 'Toggle map overlay', 'tiles', () => toggleOverlay(overlay)));
  for (const section of GUIDE_SECTIONS) rows.push(row(section.label, 'Guide', section.id === 'controls' ? 'keyboard shortcuts hotkeys keys zoom' : '',
    () => useGuide.getState().show(section.id)));
  for (const city of view.cities) rows.push(row(city.name, (city.owner === view.me ? 'Your city' : 'City') + ' · ' + city.pos.q + ', ' + city.pos.r,
    city.is_capital ? 'capital' : '', () => s.select({ kind: 'city', id: city.id }, true)));
  for (const { team } of view.standings) {
    if (view.diplomacy.legacy || team === view.team || !isTeamAlive(view, team) || hiddenEmpire(view, team)) continue;
    rows.push(row(empireTitle(view, team), 'Empire · Diplomacy', 'civilization faction', diplomacy('inbox', team)));
  }
  rows.push(...topics(s));
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  for (const u of [...view.units, ...(view.aircraft ?? [])]) {
    if (u.owner !== view.me) continue;
    const type = itemName({ kind: 'Unit', unit: u.kind }, faction);
    const location = 'pos' in u ? u.pos.q + ', ' + u.pos.r : view.cities.find((c) => c.id === u.city)?.name;
    const kind = 'pos' in u ? 'unit' : 'air';
    rows.push({ ...row(u.name || type, (u.name ? type : 'Unit') + ' · ' + (location ?? 'Aircraft'), type,
      () => s.select({ kind, id: u.id }, true)), id: `${kind} ${u.id}` });
  }
  for (const r of [...s.reportHistory].reverse()) if (r.turn !== s.report?.turn)
    rows.push(row('Turn ' + r.turn, 'Turn report', 'history', report(r.turn)));
  return rows;
}
