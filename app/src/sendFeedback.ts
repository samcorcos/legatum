// Send feedback: what a player writes becomes a public GitHub issue, through infra/feedback, and they get its link.
// The desktop dialog (ui/FeedbackDialog.tsx) and the phone page (mobile/pages/FeedbackPage.tsx) are two looks at this.
import { useState } from 'react';
import { aiLevel } from './aiLevel';
import { buildLabel } from './buildLabel';
import { factionName } from './data';
import { MAP_SIZES } from './lobby';
import { RULES_VERSION } from './platform/online';
import { useGame, type State } from './store';

/** scripts/build-web.sh bakes the address in; in other builds it is empty and nothing offers Send feedback. */
export const FEEDBACK_URL: string = String(import.meta.env.VITE_LEGATUM_FEEDBACK_URL ?? '').replace(/\/+$/, '');
export const canSendFeedback = (): boolean => FEEDBACK_URL !== '';
/** The server refuses longer text (infra/feedback/src/issue.ts). */
export const MAX_FEEDBACK = 4000;

export const FEEDBACK_PUBLIC = 'This will be public.';
export const FEEDBACK_NOTE = 'Everything you write here, and the game details below, is posted as a GitHub issue that anyone can read. Leave out private details.';

/** Each detail that goes with the feedback: its key on the server, its name, and its value. */
export type Detail = [key: string, label: string, value: string];

function browserName(nav: Pick<Navigator, 'userAgent' | 'maxTouchPoints'>): string {
  const agent = nav.userAgent;
  const browser = /Edg\//.test(agent) ? 'Edge' : /Firefox\/|FxiOS\//.test(agent) ? 'Firefox' : /Chrom(e|ium)\/|CriOS\//.test(agent) ? 'Chrome' : /Safari\//.test(agent) ? 'Safari' : 'Other browser';
  const system = /iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && nav.maxTouchPoints > 1) ? 'iOS' : /Android/.test(agent) ? 'Android' : /Windows/.test(agent) ? 'Windows' : /Macintosh/.test(agent) ? 'Mac' : /Linux|CrOS/.test(agent) ? 'Linux' : 'other system';
  return `${browser} on ${system}`;
}

/** The game's id in the uploaded games. An online game's own id is another one, which finds no record, so it is left out. */
function gameId(client: State['client']): string | null {
  if (client?.kind === 'remote' || !client?.archive) return null;
  try { return (JSON.parse(client.archive()) as { metadata: { game_id: string } }).metadata.game_id; } catch { return null; }
}

export function feedbackDetails(s: Pick<State, 'views' | 'seat' | 'client' | 'net' | 'observer'>): Detail[] {
  const view = s.views?.[s.seat];
  const out: Detail[] = [];
  if (view) {
    const id = gameId(s.client);
    const ais = view.players.filter((p) => !p.is_human), people = view.players.length - ais.length;
    const online = s.client?.kind === 'remote' || !!s.net;
    const me = view.players.find((p) => p.id === view.me);
    const size = Object.entries(MAP_SIZES).find(([, m]) => m.width === view.width && m.height === view.height)?.[0];
    out.push(['turn', 'Turn', String(view.turn)]);
    if (s.observer.active) out.push(['playing', 'Playing', 'Watching AI empires']);
    else if (me) out.push(['playing', 'Playing', factionName(me.faction)]);
    out.push(['kind', 'Game', `${online ? `Online, ${people} ${people === 1 ? 'player' : 'players'}` : 'Single player'}, ${ais.length} AI ${ais.length === 1 ? 'empire' : 'empires'}`]);
    if (ais.length) out.push(['ai', 'AI level', [...new Set(ais.map(aiLevel))].join(', ')]);
    out.push(['map', 'Map', size ?? `${view.width} by ${view.height}`]);
    if (id) out.push(['game', 'Game id', id]);
  }
  out.push(['version', 'Version', `${buildLabel}, rules ${RULES_VERSION}`], ['browser', 'Browser', browserName(navigator)], ['window', 'Window', `${window.innerWidth}x${window.innerHeight}`]);
  return out;
}

const FAILED = 'Your feedback could not be sent. It is still here: try again in a minute.';
const TROUBLE: Record<string, string> = {
  today: 'No more feedback can be sent today. It is still here: try again tomorrow.',
  off: 'Feedback is turned off for now.',
};

export async function sendFeedback(text: string, details: Detail[]): Promise<{ url: string } | { trouble: string }> {
  try {
    const response = await fetch(`${FEEDBACK_URL}/v1/feedback`, {
      method: 'POST', credentials: 'omit', signal: AbortSignal.timeout(30_000), headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ text, details: Object.fromEntries(details.map(([key, , value]) => [key, value])) }),
    });
    const r = await response.json() as { number?: unknown; error?: unknown };
    if (response.ok && Number.isSafeInteger(r.number)) return { url: `https://github.com/samcorcos/legatum/issues/${r.number as number}` };
    return { trouble: (Object.hasOwn(TROUBLE, String(r.error)) && TROUBLE[String(r.error)]) || FAILED };
  } catch {
    return { trouble: navigator.onLine ? FAILED : 'You’re offline. Your feedback is still here: send it when you’re back online.' };
  }
}

/** What was written and not sent stays while the page is open, so closing the form loses nothing. */
let draft = '';

export function useFeedbackForm() {
  const [text, setText] = useState(draft);
  // As it stood when the form opened: the turn the player is writing about.
  const [details] = useState(() => feedbackDetails(useGame.getState()));
  const [sending, setSending] = useState(false);
  const [trouble, setTrouble] = useState<string | null>(null);
  const [url, setUrl] = useState<string | null>(null);
  const write = (to: string) => { draft = to; setText(to); };
  const send = async () => {
    if (sending || !text.trim()) return;
    setSending(true);
    setTrouble(null);
    const r = await sendFeedback(text, details);
    setSending(false);
    if ('trouble' in r) return setTrouble(r.trouble);
    draft = '';
    setUrl(r.url);
  };
  return { text, write, details, sending, trouble, url, send };
}
