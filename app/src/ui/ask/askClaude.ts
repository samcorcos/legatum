// Typed questions go to Claude Haiku through infra/ask, only after the player says yes.
// The request holds the question, the chat so far, the rules version and facts already on the player's screen, never the game itself.
import { create } from 'zustand';
import { TECH_NAME, factionName, itemName, pluralUnit } from '../../data';
import { inDesktopApp } from '../../platform/app';
import { RULES_VERSION } from '../../platform/online';
import { inNativeApp } from '../../platform/phone';
import { localGet, localSet, safeRemoveItem } from '../../platform/storage';
import { useGame, type State } from '../../store';
import { topics } from '../commandTopics';
import { QUESTIONS, type AskContext } from './questions';

/** scripts/build-web.sh bakes the address in; other builds leave it empty, and typed questions stay on this device.
 *  The installed apps never have it: only the website can be switched off with one deploy. */
export const ASK_URL: string = inDesktopApp() || inNativeApp() ? '' : String(import.meta.env.VITE_LEGATUM_ASK_URL ?? '').replace(/\/+$/, '');
const KEY = 'legatum.askClaude';
export const MAX_QUESTION = 200;

/** What a switch that turns this on says about it, on a computer and a phone. */
export const ASK_NOTE = 'Anthropic gets your typed questions, the chat so far and game facts, including city names, units and Gold. Leave out private details.';

const saved = (): boolean | null => ({ on: true, off: false })[localGet(KEY) ?? ''] ?? null;
/** `allowed`: null until the player has chosen. It says what is saved, so a choice that could not be saved is never shown as made. */
export const useAskClaude = create<{ allowed: boolean | null; allow(on: boolean): void }>((set) => ({
  allowed: saved(),
  allow: (on) => {
    localSet(KEY, on ? 'on' : 'off');
    // Full storage may refuse the no but still let the old yes go.
    if (!on && saved()) safeRemoveItem('local', KEY);
    set({ allowed: saved() });
  },
}));
/** The saved choice, read again: another tab, or cleared site data, may have taken the yes back. */
const reread = () => { useAskClaude.setState({ allowed: saved() }); return useAskClaude.getState().allowed === true; };
globalThis.addEventListener?.('storage', (e) => { if (e.key === KEY || e.key === null) reread(); });

/** Each player on their own device, online or not: what is sent is only what that player can see. */
export const canAskClaude = (s: Pick<State, 'humans'>) => ASK_URL !== '' && s.humans.length === 1;

/** `can_show`: the Worker refuses a whole answer that points at a fact without it, so facts with no place of their own have it too: the page drops a `show` it has no place for. */
export interface Fact { id: string; question: string; text: string; can_show: boolean }

/** One question of the chat with its answer, Claude's or a written one. */
export interface Said { question: string; answer: string; claude: boolean }

const clip = (text: string, most: number) => text.length > most ? text.slice(0, most - 1) + '…' : text;
const plain = (text: string) => ` ${(text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').match(/[\p{L}\p{N}]+/gu) ?? []).join(' ')} `;

/** The cards of the things these words name: "what are munitions for" sends the bar's own lines on Munitions. */
function named(texts: string[]): Fact[] {
  const rows = topics(useGame.getState()).map((r) => ({ r, names: [r.label, pluralUnit(r.label), r.label.replace(/s$/, '')].map(plain) }));
  const found = texts.map(plain).flatMap((text) => rows.filter(({ names }) => names.some((n) => n.trim() && text.includes(n)))
    .sort((a, b) => b.r.label.length - a.r.label.length));
  return [...new Set(found)].slice(0, 4).map(({ r }, i) =>
    ({ id: 'thing' + 'abcd'[i], question: clip(`What is ${r.label} (${r.detail})?`, 120), text: clip(r.text!.join(' '), 700), can_show: true }));
}

function empire({ view: v }: AskContext, faction: Parameters<typeof itemName>[1]): string {
  const cities = v.cities.filter((city) => city.owner === v.me && city.detail).map((city) =>
    `${city.name} (population ${city.population}, building ${city.detail!.producing ? itemName(city.detail!.producing, faction) : 'nothing'})`);
  const units = new Map<string, number>();
  for (const u of [...v.units, ...(v.aircraft ?? [])]) if (u.owner === v.me) {
    const kind = itemName({ kind: 'Unit', unit: u.kind }, faction);
    units.set(kind, (units.get(kind) ?? 0) + 1);
  }
  return `Your cities: ${cities.join(', ') || 'none'}. Your units: ${[...units].map(([kind, n]) => `${n} ${n === 1 ? kind : pluralUnit(kind)}`).join(', ') || 'none'}.`;
}

/** What Claude is told: where the game stands, the bar's written answers, the things the question names and the chat so far. All of it is on this player's screen already. */
export function factsFor(c: AskContext, question: string, past: readonly Said[]): Fact[] {
  const { view: v } = c, faction = v.players.find((p) => p.id === v.me)?.faction;
  const known = v.research.known.filter((t) => !v.research.skipped?.includes(t)).map((t) => TECH_NAME[t]).join(', ');
  return [
    { id: 'game', question: 'Where does my game stand?', text: `${faction ? `You play ${factionName(faction)}. ` : ''}It is turn ${v.turn}. Industry (Beta) is ${v.industry ? 'on' : 'off'} in this game. You know these technologies: ${known || 'none yet'}.`, can_show: true },
    { id: 'empire', question: 'What do I have?', text: clip(empire(c, faction), 2000), can_show: true },
    ...QUESTIONS.map((q) => { const a = q.answer(c); return { id: q.id, question: q.ask(c), text: a.text.join(' '), can_show: !!a.show }; }),
    ...named([question, past.at(-1)?.question ?? '']),
    // A fact like the others, so the Worker needs nothing new. The end of a long chat is what a follow-up is about.
    ...(past.length ? [{ id: 'chat', question: 'What have we said so far? The new question may follow on from this.',
      text: past.slice(-4).map((p) => `Player: ${p.question}\nYou: ${p.answer}`).join('\n').slice(-2000), can_show: true }] : []),
  ];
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

/** Claude's answer, or why there is none. Null when the player no longer allows it. */
export async function askClaude(question: string, c: AskContext, past: readonly Said[] = [], again = true): Promise<Reply | { trouble: string } | null> {
  if (!reread()) return null;
  try {
    const response = await fetch(`${ASK_URL}/v1/ask`, {
      method: 'POST', credentials: 'omit', signal: AbortSignal.timeout(15_000),
      headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ rules: RULES_VERSION, question: question.trim().slice(0, MAX_QUESTION), facts: factsFor(c, question, past) }),
    });
    const r = await response.json() as Partial<Reply> & { error?: string; retry_after?: number };
    // The Worker refuses an answer that fails its check; the next one is nearly always sound.
    if (r.error === 'answer' && again) return await askClaude(question, c, past, false);
    if (!response.ok) return { trouble: troubleOf(r.error, r.retry_after) };
    if (r.answer !== null && typeof r.answer !== 'string') return { trouble: NO_ANSWER };
    const ids = new Set(QUESTIONS.map((q) => q.id));
    return { answer: r.answer, show: r.show && ids.has(r.show) ? r.show : null, next: Array.isArray(r.next) ? r.next.filter((id) => ids.has(id)) : [] };
  } catch (e) {
    return { trouble: !navigator.onLine ? 'You’re offline, so Claude can’t answer.' : e instanceof DOMException && e.name === 'TimeoutError' ? 'Claude took too long. Try again.' : NO_ANSWER };
  }
}
