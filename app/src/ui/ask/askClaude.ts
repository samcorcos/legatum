// Typed questions go to Claude Haiku through infra/ask, only after the player says yes, and only in a game played alone.
// The request holds the question, the rules version and what the bar's own written answers say, never the game itself.
import { create } from 'zustand';
import { TECH_NAME, factionName } from '../../data';
import { inDesktopApp } from '../../platform/app';
import { RULES_VERSION } from '../../platform/online';
import { inNativeApp } from '../../platform/phone';
import { localGet, localSet, safeRemoveItem } from '../../platform/storage';
import type { State } from '../../store';
import { QUESTIONS, type AskContext } from './questions';

/** scripts/build-web.sh bakes the address in; other builds leave it empty, and typed questions stay on this device.
 *  The installed apps never have it: only the website can be switched off with one deploy. */
export const ASK_URL: string = inDesktopApp() || inNativeApp() ? '' : String(import.meta.env.VITE_LEGATUM_ASK_URL ?? '').replace(/\/+$/, '');
const KEY = 'legatum.askClaude';
export const MAX_QUESTION = 200;

/** What a switch that turns this on says about it, on a computer and a phone. */
export const ASK_NOTE = 'In solo games, Anthropic gets your typed questions and game facts, including city names, units and Gold. Leave out private details.';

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

/** Online and shared games keep to the written answers. */
export const canAskClaude = (s: Pick<State, 'net' | 'humans'>) => ASK_URL !== '' && !s.net && s.humans.length === 1;

export interface Fact { id: string; question: string; text: string; can_show: boolean }

/** What Claude is told about the game: the bar's written answers, all on this player's screen already, and a line on where the game stands. */
export function factsFor(c: AskContext): Fact[] {
  const { view: v } = c, faction = v.players.find((p) => p.id === v.me)?.faction;
  const known = v.research.known.filter((t) => !v.research.skipped?.includes(t)).map((t) => TECH_NAME[t]).join(', ');
  return [
    { id: 'game', question: 'Where does my game stand?', text: `${faction ? `You play ${factionName(faction)}. ` : ''}It is turn ${v.turn}. You know these technologies: ${known || 'none yet'}.`, can_show: false },
    ...QUESTIONS.map((q) => { const a = q.answer(c); return { id: q.id, question: q.ask(c), text: a.text.join(' '), can_show: !!a.show }; }),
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
export async function askClaude(question: string, c: AskContext): Promise<Reply | { trouble: string } | null> {
  if (!reread()) return null;
  try {
    const response = await fetch(`${ASK_URL}/v1/ask`, {
      method: 'POST', credentials: 'omit', signal: AbortSignal.timeout(15_000),
      headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ rules: RULES_VERSION, question: question.trim().slice(0, MAX_QUESTION), facts: factsFor(c) }),
    });
    const r = await response.json() as Partial<Reply> & { error?: string; retry_after?: number };
    if (!response.ok) return { trouble: troubleOf(r.error, r.retry_after) };
    if (r.answer !== null && typeof r.answer !== 'string') return { trouble: NO_ANSWER };
    const ids = new Set(QUESTIONS.map((q) => q.id));
    return { answer: r.answer, show: r.show && ids.has(r.show) ? r.show : null, next: Array.isArray(r.next) ? r.next.filter((id) => ids.has(id)) : [] };
  } catch (e) {
    return { trouble: !navigator.onLine ? 'You’re offline, so Claude can’t answer.' : e instanceof DOMException && e.name === 'TimeoutError' ? 'Claude took too long. Try again.' : NO_ANSWER };
  }
}
