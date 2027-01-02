// Typed questions go to Claude Haiku through infra/ask, only after the player says yes.
// The request holds the question, the chat so far, the rules version and facts already on the player's screen, never the game itself.
import { create } from 'zustand';
import { TECH_NAME, factionName, itemName, pluralUnit } from '../../data';
import { empireOfPlayer } from '../../empires';
import { cannotBegin, deedProgressText, demandWords, giftLeft, missionGiftOptions, missionsOpen, ownNodes, targetWords, type MissionNode } from '../../missions/model';
import { inDesktopApp } from '../../platform/app';
import { CHOICE, forgetTyped, noWaits, saveChoice, savedChoice, YES } from '../../platform/askedQuestions';
import { RULES_VERSION } from '../../platform/online';
import { useGame, type State } from '../../store';
import { topics } from '../commandTopics';
import { chatOf, useChat } from './askState';
import { QUESTIONS, buildingNow, type AskContext } from './questions';

/** scripts/build-web.sh bakes the address in; other builds leave it empty, and typed questions stay on this device.
 *  The installed apps never have it: only the website can be switched off with one deploy. */
export const ASK_URL: string = inDesktopApp() ? '' : String(import.meta.env.VITE_LEGATUM_ASK_URL ?? '').replace(/\/+$/, '');
export const MAX_QUESTION = 200;

/** What a switch that turns this on says about it. */
export const ASK_NOTE = 'In solo and online games, Anthropic gets your typed questions, the chat so far and game facts, including city names, units and Gold. In solo games and games you host, we may save your typed questions and answers to improve the game. Leave out private details.';

/** What the player reads when the browser would not store their choice. */
export const UNSAVED = {
  yes: 'Your browser couldn’t save this choice, so Claude is still off. Allow this site to store data, then try again.',
  no: 'Your browser couldn’t save this choice. Claude is off until you close this page.',
};
/** `allowed`: null until the player has chosen. A yes that could not be saved is never shown as made; a no holds while the page is open. `unsaved` says which of the two happened.
 * `changes` counts each time it changed: off and on again is not the yes that was there before. `withdrawals` counts those that took a yes back or said no. */
export const useAskClaude = create<{ allowed: boolean | null; unsaved: keyof typeof UNSAVED | null; changes: number; withdrawals: number; allow(on: boolean): void }>(() => ({
  allowed: savedChoice(), unsaved: null, changes: 0, withdrawals: 0,
  allow: (on) => {
    choiceNow();
    const unsaved = saveChoice(on) ? null : on ? 'yes' : 'no';
    choose(savedChoice(), !on);
    useAskClaude.setState({ unsaved });
  },
}));
/** What is never sent (`Said.kept`), whatever the player chooses later. */
export const keep = (past: readonly Said[]) => past.map((p) => ({ ...p, kept: true }));
/** Every change of the choice comes through here. A no, or a yes taken back in any way, keeps the chat so far on this device. */
function choose(allowed: boolean | null, no = false) {
  const was = useAskClaude.getState(), withdrawn = no || allowed !== was.allowed && (allowed === false || was.allowed === true);
  if (!withdrawn && allowed === was.allowed) return;
  useAskClaude.setState({ allowed, changes: was.changes + 1, withdrawals: was.withdrawals + Number(withdrawn) });
  if (!withdrawn) return;
  useChat.setState((c) => ({ past: keep(c.past), kept: true }));
  forgetTyped();
}
/** The saved choice, read again: another tab, or cleared site data, may have changed it. */
export const choiceNow = () => {
  choose(savedChoice());
  // Stored since, here or in another tab.
  const { allowed, unsaved } = useAskClaude.getState();
  if (unsaved === 'yes' ? allowed : unsaved === 'no' && !noWaits()) useAskClaude.setState({ unsaved: null });
  return useAskClaude.getState();
};
globalThis.addEventListener?.('storage', (e) => {
  if (e.key !== CHOICE && e.key !== null) return;
  // A no or a cleared choice counts even if a yes has followed it by the time this tab hears.
  if (e.newValue !== YES) choose(e.newValue === 'off' ? false : null, true);
  choiceNow();
});

/** Each player on their own device, online or not: what is sent is only what that player can see. A game that ended or that the player was taken out of has no view. */
export const canAskClaude = (s: Pick<State, 'humans' | 'views' | 'seat'>) => ASK_URL !== '' && s.humans.length === 1 && !!s.views?.[s.seat];

/** `can_show`: the Worker refuses a whole answer that points at a fact without it, so facts with no place of their own have it too: the page drops a `show` it has no place for. */
export interface Fact { id: string; question: string; text: string; can_show: boolean }

/** One question of the chat with its answer, Claude's or a written one. `told`: the answer without players' names, for a question the bar wrote; that question loses them too. `kept`: asked before or while the player had Claude off, so it is never sent. */
export interface Said { question: string; answer: string; told?: string; claude: boolean; kept?: boolean }

/** The same game with no name a player typed for themselves: two empires of one people are told apart by seat. */
export const unnamed = (c: AskContext): AskContext => ({ ...c, view: { ...c.view, players: c.view.players.map((p) => ({ ...p, name: `Player ${p.id + 1}` })) } });

/** Words already written for the player, such as the advisor's, with those names taken out. `anyCase`: also as a player may type them. */
export const withoutNames = (text: string, v: AskContext['view'], anyCase = false) => {
  // All at once, the longest first: "Ann Smith" before "Ann".
  const named = v.players.filter((p) => p.name.trim()).sort((a, b) => b.name.length - a.name.length);
  const any = named.map((p) => `(${p.name.trim().normalize('NFC').replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`).join('|');
  return any ? text.normalize('NFC').replace(new RegExp(`(?<![\\p{L}\\p{N}])(?:${any})(?![\\p{L}\\p{N}])`, anyCase ? 'giu' : 'gu'),
    (_, ...groups) => `Player ${named[groups.findIndex((g) => g !== undefined)]!.id + 1}`) : text;
};

/** A cut can fall inside an emoji, which leaves half a character at that end. */
const whole = (text: string) => text.replace(/^[\uDC00-\uDFFF]|[\uD800-\uDBFF]$/g, '');
const clip = (text: string, most: number) => text.length > most ? whole(text.slice(0, most - 1)) + '…' : text;
const plain = (text: string) => ` ${(text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').match(/[\p{L}\p{N}]+/gu) ?? []).join(' ')} `;

/** The cards of the things these words name: "what are munitions for" sends the bar's own lines on Munitions. */
function named(texts: string[], limit = 4): Fact[] {
  if (limit <= 0) return [];
  const rows = topics(useGame.getState()).map((r) => ({ r, names: [r.label, pluralUnit(r.label), r.label.replace(/s$/, '')].map(plain) }));
  const found = texts.map(plain).flatMap((text) => rows.filter(({ names }) => names.some((n) => n.trim() && text.includes(n)))
    .sort((a, b) => b.r.label.length - a.r.label.length));
  return [...new Set(found)].slice(0, limit).map(({ r }, i) =>
    ({ id: 'thing' + 'abcd'[i], question: clip(`What is ${r.label} (${r.detail})?`, 120), text: clip(r.text!.join(' '), 700), can_show: true }));
}

function giftNote(c: AskContext, node: MissionNode, active: boolean): string | null {
  if (node.text.gift === undefined) return null;
  const { rule, targets, reason } = missionGiftOptions(c.view, node, c.orders, c.errors);
  if (!active) return `${rule} Gifts count only after the mission begins.`;
  const left = giftLeft(node);
  if (left <= 0) return null;
  const who = targets.length ? `Eligible right now: ${targets.map((t) => empireOfPlayer(c.view, t.to)).join(', ')}.` : reason!;
  return `${left.toLocaleString('en-US')} Gold still to go. ${rule} ${who}`;
}

function missionLine(c: AskContext, node: MissionNode, active: boolean): string {
  const deeds = node.words.mine.map((word, i) => {
    const d = active ? node.view?.deeds?.[i] : undefined;
    if (!d) return word;
    if (d.done) return `${word} (done)`;
    const count = deedProgressText(d, {
      saving: i === node.text.treasury,
      treasury: i === node.text.treasury ? node.treasury : undefined,
      grow: i === node.text.grow,
    });
    return count ? `${word} (${count})` : word;
  });
  const extra: string[] = [];
  if (active && node.view?.targets?.length) {
    extra.push(`Targets: ${node.view.targets.map((t) => `${t.name} (${targetWords(t, node.text.terms, c.view.turn)})`).join(', ')}.`);
  }
  if (active && node.view?.demand) extra.push(`${demandWords(c.view, node.view.demand)}.`);
  const gift = giftNote(c, node, active);
  if (gift) extra.push(gift);
  if (!active) {
    const why = cannotBegin(c.view, node, c.orders);
    if (why) extra.push(`Cannot begin yet: ${why}.`);
  }
  const city = active && node.view?.city_name ? ` (in ${node.view.city_name})` : '';
  return `${node.text.name}${city}: ${deeds.join('; ')}.${extra.length ? ` ${extra.join(' ')}` : ''}`;
}

function missions(c: AskContext): string | null {
  if (!missionsOpen(c.view)) return null;
  const nodes = ownNodes(c.view, c.orders);
  const active = nodes.filter((n) => n.state === 'active');
  const open = nodes.filter((n) => n.state === 'available' || n.state === 'lost');
  const parts: string[] = [];
  if (active.length) parts.push(`Active missions: ${active.map((n) => missionLine(c, n, true)).join(' ')}`);
  if (open.length) parts.push(`Open missions: ${open.map((n) => missionLine(c, n, false)).join(' ')}`);
  return parts.length ? parts.join(' ') : null;
}

function empire(c: AskContext, faction: Parameters<typeof itemName>[1]): string {
  const v = c.view;
  const cities = v.cities.filter((city) => city.owner === v.me && city.detail).map((city) => {
    const item = buildingNow(c, city);
    return `${city.name} (population ${city.population}, building ${item ? itemName(item, faction) : 'nothing'})`;
  });
  const units = new Map<string, number>();
  for (const u of [...v.units, ...(v.aircraft ?? [])]) if (u.owner === v.me) {
    const kind = itemName({ kind: 'Unit', unit: u.kind }, faction);
    units.set(kind, (units.get(kind) ?? 0) + 1);
  }
  return `Your cities: ${cities.join(', ') || 'none'}. Your units: ${[...units].map(([kind, n]) => `${n} ${n === 1 ? kind : pluralUnit(kind)}`).join(', ') || 'none'}.`;
}

/** What Claude is told: where the game stands, your missions and their progress, the bar's written answers, the things the question names and the chat so far. All of it is on this player's screen already. */
export function factsFor(shown: AskContext, question: string, chat: readonly Said[]): Fact[] {
  const c = unnamed(shown), past = chat.filter((p) => !p.kept);
  const { view: v } = c, faction = v.players.find((p) => p.id === v.me)?.faction;
  const known = v.research.known.filter((t) => !v.research.skipped?.includes(t)).map((t) => TECH_NAME[t]).join(', ');
  const missionText = missions(c);
  const base: Fact[] = [
    { id: 'game', question: 'Where does my game stand?', text: `${faction ? `You play ${factionName(faction)}. ` : ''}It is turn ${v.turn}. Industry is ${v.industry ? 'on' : 'off'} in this game. You know these technologies: ${known || 'none yet'}.`, can_show: true },
    { id: 'empire', question: 'What do I have?', text: clip(empire(c, faction), 2000), can_show: true },
    ...(missionText ? [{ id: 'missions', question: 'What are my missions?', text: clip(missionText, 2000), can_show: true }] : []),
    // The advisor's own suggestion goes with the chat, once the player has asked about it: the Worker takes 20 facts at most.
    ...QUESTIONS.filter((q) => q.id !== 'advice').map((q) => { const a = q.answer(c); return { id: q.id, question: q.ask(c), text: a.text.join(' '), can_show: !!a.show }; }),
  ];
  // A fact like the others, so the Worker needs nothing new. The end of a long chat is what a follow-up is about.
  const chatFact: Fact[] = past.length ? [{ id: 'chat', question: 'What have we said so far? The new question may follow on from this.',
    text: whole(past.slice(-4).map((p) => `Player: ${p.told === undefined ? p.question : withoutNames(p.question, shown.view)}\nYou: ${p.told ?? p.answer}`).join('\n').slice(-2000)), can_show: true }] : [];
  const room = Math.max(0, 20 - base.length - chatFact.length);
  return [...base, ...named([question, past.at(-1)?.question ?? ''], Math.min(4, room)), ...chatFact];
}

/** The Worker refuses a longer request (infra/ask/src). */
export const MAX_BYTES = 16 * 1024;
const bytes = (value: unknown) => new TextEncoder().encode(JSON.stringify(value)).length;
/** The request as sent. Letters outside English take up to 3 bytes and some signs 6, so what the player has, their missions, the cards and the chat are cut, the longest first, until it fits. */
export function requestFor(c: AskContext, question: string, past: readonly Said[]): string {
  const body = { rules: RULES_VERSION, question: whole(question.trim().slice(0, MAX_QUESTION)), facts: factsFor(c, question, past) };
  while (bytes(body) > MAX_BYTES) {
    const extra = body.facts.filter((f) => /^(empire|missions|chat|thing.)$/.test(f.id) && f.text.length > 40);
    const longest = (extra.length ? extra : body.facts).reduce((a, b) => bytes(b.text) > bytes(a.text) ? b : a);
    const keep = Math.floor(longest.text.length * 0.8);
    // The end of the chat is what the question follows on from.
    longest.text = longest.id === 'chat' ? whole(longest.text.slice(-keep)) : clip(longest.text, keep);
  }
  return JSON.stringify(body);
}

export interface Reply { answer: string | null; show: string | null; next: string[] }

/** What the player reads for each `error` the Worker gives (infra/ask/src). A written answer follows, if one is close. */
const NO_ANSWER = 'Claude can’t answer right now.';
const TROUBLE: Record<string, string> = {
  credit: 'Claude’s questions are used up for now.',
  busy: 'Claude is busy. Try again in a minute.',
  answer: 'Claude’s answer failed a check, so it isn’t shown. Try other words.',
  rules: 'Claude can’t answer for this version of the game.',
  off: 'Claude’s answers are turned off for now.',
};
const troubleOf = (error: unknown, retryAfter: unknown) => {
  if (error !== 'today') return (Object.hasOwn(TROUBLE, String(error)) && TROUBLE[String(error)]) || NO_ANSWER;
  const hours = Math.ceil(Number(retryAfter) / 3600);
  return `No questions left for Claude today. Ask again in ${hours > 1 ? `${hours} hours` : 'an hour'}.`;
};

/** What a request is sent under: this player, this game and this yes, or null if there is none now. */
const permit = () => { const s = useGame.getState(), { allowed, changes } = choiceNow(); return allowed && canAskClaude(s) ? `${chatOf(s)}/${changes}` : null; };
/** Claude's answer, or why there is none. Null when the player no longer allows it. */
export async function askClaude(question: string, c: AskContext, past: readonly Said[] = []): Promise<Reply | { trouble: string } | null> {
  const under = permit();
  return under === null ? null : post(requestFor(c, question, past), under);
}
/** `again`: the `permit` it may be sent once more under. The same request, never one made anew: another player's game may be open by then. */
async function post(body: string, again: string | null): Promise<Reply | { trouble: string } | null> {
  try {
    const response = await fetch(`${ASK_URL}/v1/ask`, {
      method: 'POST', credentials: 'omit', signal: AbortSignal.timeout(15_000),
      headers: { 'Content-Type': 'application/json' }, body,
    });
    const r = await response.json() as Partial<Reply> & { error?: string; retry_after?: number };
    // The Worker refuses an answer that fails its check; the next one is nearly always sound.
    if (r.error === 'answer' && again) return again === permit() ? await post(body, null) : null;
    if (!response.ok) return { trouble: troubleOf(r.error, r.retry_after) };
    if (r.answer !== null && typeof r.answer !== 'string') return { trouble: NO_ANSWER };
    const ids = new Set(QUESTIONS.map((q) => q.id));
    return { answer: r.answer, show: r.show && ids.has(r.show) ? r.show : null, next: Array.isArray(r.next) ? r.next.filter((id) => ids.has(id)) : [] };
  } catch (e) {
    return { trouble: !navigator.onLine ? 'You’re offline, so Claude can’t answer.' : e instanceof DOMException && e.name === 'TimeoutError' ? 'Claude took too long. Try again.' : NO_ANSWER };
  }
}
