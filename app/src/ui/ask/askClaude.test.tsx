// @vitest-environment happy-dom
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.hoisted(() => { vi.stubEnv('VITE_LEGATUM_ASK_URL', 'https://ask.example/'); });
import rules from '../../rules.generated.json';
import { useGame } from '../../store';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';
import { CommandBar } from '../CommandBar';
import { useAskClaude } from './askClaude';
import { NO_CHAT, useChat } from './askState';
import { AskSettings } from './AskSettings';
import { SettingsPage } from '../../mobile/pages/SettingsPage';

const openMenu = vi.fn();

const fetched = vi.fn();
const reply = (body: unknown, status = 200) => fetched.mockImplementation(async () => Response.json(body, { status }));
const start = (change = {}) => {
  const view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false], ...change });
  render(<CommandBar close={vi.fn()} places={{ menu: openMenu, sidebar: vi.fn() }} />);
  return view;
};
/** The choice as saved by an earlier visit. */
const choose = (allowed: boolean | null) => {
  if (allowed === null) localStorage.removeItem('legatum.askClaude'); else localStorage.setItem('legatum.askClaude', allowed ? 'on' : 'off');
  useAskClaude.setState({ allowed });
};
const type = (text: string) => userEvent.type(screen.getByRole('combobox'), text);
const status = () => screen.getByRole('status').textContent;

beforeEach(() => {
  localStorage.clear();
  useChat.setState(NO_CHAT, true);
  fetched.mockReset();
  vi.stubGlobal('fetch', fetched);
  choose(true);
  reply({ answer: 'Units with Siege.', show: 'win', next: ['gold', 'nope'] });
});
afterEach(cleanup);

it('asks before anything is sent, and Enter alone is not a yes', async () => {
  choose(null);
  start();
  await type('why do my spearmen lose?{Enter}{Enter}');
  expect(status()).toContain('Anthropic');
  expect(fetched).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('option', { name: /Yes/ }));
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(status()).toContain('Answered by Claude');
  expect(localStorage.getItem('legatum.askClaude')).toBe('on');
  expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Show me the Victory race', 'How do I get more Gold?Ask']);
});

it('takes no for an answer, then gives the written one and does not ask again', async () => {
  choose(null);
  start();
  await type('how do my units heal?{Enter}');
  await userEvent.click(screen.getByRole('option', { name: /^No/ }));
  expect(status()).toContain('Leave the unit alone');
  await type('how do my units heal?');
  expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
  expect(fetched).not.toHaveBeenCalled();
});

it('says before the yes that it covers later questions, then does not ask again', async () => {
  choose(null);
  start();
  await type('why am I poor?{Enter}');
  expect(status()).toContain('this and future typed questions');
  expect(status()).toContain('city names');
  await userEvent.click(screen.getByRole('option', { name: 'Yes, turn on and ask' }));
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  cleanup();
  start();
  await type('why is my army weak?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fetched).toHaveBeenCalledTimes(2);
});

it('turns on only through Settings, and off from the bar', async () => {
  for (const allowed of [null, false]) {
    openMenu.mockReset();
    choose(allowed);
    start();
    await type('claude{Enter}');
    expect(openMenu).toHaveBeenCalledWith('settings');
    expect(useAskClaude.getState().allowed).toBe(allowed);
    cleanup();
  }
  choose(true);
  start();
  await type('claude');
  await userEvent.click(screen.getByRole('option', { name: /Turn off Claude/ }));
  expect(useAskClaude.getState().allowed).toBe(false);
  expect(fetched).not.toHaveBeenCalled();
});

it.each([['gets a second player', { humans: [0, 1] }], ['moves to another turn', null]])(
  'drops the prompt when the game %s, and sends nothing', async (_, change) => {
    choose(null);
    const view = start();
    await type('why am I poor?{Enter}');
    const yes = screen.getByRole('option', { name: /^Yes/ });
    // The press lands on the row drawn before the change.
    act(() => { useGame.setState(change ?? { views: [{ ...view, turn: view.turn + 1 }] }); yes.click(); });
    await waitFor(() => expect(screen.queryByRole('option', { name: /^Yes/ })).toBeNull());
    expect(status()).not.toContain('Anthropic');
    expect(useAskClaude.getState().allowed).toBeNull();
    expect(fetched).not.toHaveBeenCalled();
  });

it('does not send from a row drawn before a second player shared the screen', async () => {
  start();
  await type('why am I poor?');
  const row = screen.getByRole('option', { name: /Claude/ });
  act(() => { useGame.setState({ humans: [0, 1] }); row.click(); });
  expect(fetched).not.toHaveBeenCalled();
});

it('comes after a thing asked for by name, and before the Guide where it only mentions the words', async () => {
  start();
  const rows = () => screen.getAllByRole('option').map((o) => o.textContent!);
  await type('what is a granary?');
  await waitFor(() => expect(rows()[0]).toMatch(/^Granary/));
  expect(rows()).toContain('Ask “what is a granary?”Claude');
  await userEvent.clear(screen.getByRole('combobox'));
  await type('end turn');
  expect(rows().join()).not.toContain('Claude');
  await userEvent.clear(screen.getByRole('combobox'));
  await type('soldiers hungry');
  expect(rows()[0]).toBe('Ask “soldiers hungry”Claude');
  expect(fetched).not.toHaveBeenCalled();
});

/** Another tab turns Claude off: its row goes, and the rest move up. */
const off = () => act(() => { localStorage.setItem('legatum.askClaude', 'off'); window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });

it('gives no order when the rows move between a press and its release', async () => {
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Heal</button>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  const user = userEvent.setup();
  start();
  await type('how do I heal?');
  const rows = () => screen.getAllByRole('option');
  expect(rows()[1]!.textContent).toBe('How do I heal my units?Ask');
  await user.pointer({ keys: '[MouseLeft>]', target: rows()[1]! });
  off();
  expect(rows()[1]!.textContent).toMatch(/^Heal/);
  await user.pointer({ keys: '[/MouseLeft]', target: rows()[1]! });
  expect(pressed).not.toHaveBeenCalled();
  // A press and release on the row itself still does.
  await user.click(rows()[1]!);
  expect(pressed).toHaveBeenCalledOnce();
  card.remove();
});

it('takes the unit that was picked, of two that read the same', async () => {
  const view = viewFromFixture(citiesFixture(), 0), unit = view.units.find((u) => u.owner === view.me)!;
  start({ views: [{ ...view, units: [{ ...unit, id: 901, name: 'Boudica' }, { ...unit, id: 902, name: 'Boudica' }] }] });
  await type('how is boudica?');
  const rows = screen.getAllByRole('option'), at = rows.findIndex((o) => o.textContent!.startsWith('Boudica'));
  expect(rows[0]!.textContent).toContain('Claude');
  expect(rows[at + 1]!.textContent).toBe(rows[at]!.textContent);
  await userEvent.keyboard('{ArrowDown}'.repeat(at));
  off();
  await userEvent.keyboard('{Enter}');
  expect(useGame.getState().selection).toMatchObject({ kind: 'unit', id: 901 });
});

it('never lets Enter take a row the player did not pick when the rows change under it', async () => {
  const pressed = vi.fn(), card = document.createElement('div');
  card.className = 'unit-panel';
  card.innerHTML = '<button>Heal</button>';
  card.addEventListener('click', pressed);
  document.body.append(card);
  const highlighted = () => screen.queryByRole('option', { selected: true })?.textContent;
  start();
  await type('how do I heal?{ArrowDown}');
  expect(highlighted()).toBe('How do I heal my units?Ask');
  off();
  expect(highlighted()).toBe('How do I heal my units?Ask');
  await userEvent.keyboard('{Enter}');
  expect(status()).toContain('Leave the unit alone');
  cleanup();
  // The picked row itself goes: nothing is highlighted, and Enter does nothing.
  choose(true);
  start();
  await type('how do I heal?{ArrowDown}{ArrowUp}');
  expect(highlighted()).toContain('Claude');
  off();
  expect(highlighted()).toBeUndefined();
  await userEvent.keyboard('{Enter}');
  expect(pressed).not.toHaveBeenCalled();
  expect(fetched).not.toHaveBeenCalled();
  card.remove();
});

it.each(['arrives', 'fails'])('does not send a word on Enter before the Guide %s, but does send a question', async (end) => {
  let settle!: () => void;
  const real = await vi.importActual<typeof import('../guideIndex')>('../guideIndex');
  vi.doMock('../guideIndex', () => new Promise((yes, no) => { settle = () => end === 'arrives' ? yes(real) : no(new Error('offline')); }));
  try {
    start();
    await waitFor(() => expect(settle).toBeTruthy());
    await type('bankruptcy{Enter}');
    expect(fetched).not.toHaveBeenCalled();
    await act(async () => { settle(); await new Promise((r) => setTimeout(r, 20)); });
    if (end === 'arrives') await waitFor(() => expect(screen.getAllByRole('option')[0]!.textContent).toMatch(/^Bankruptcy/));
    else await userEvent.keyboard('{Enter}');
    expect(fetched).not.toHaveBeenCalled();
    await userEvent.clear(screen.getByRole('combobox'));
    await type('why am I poor?{Enter}');
    expect(fetched).toHaveBeenCalledOnce();
  } finally { vi.doUnmock('../guideIndex'); }
});

it('sends the question and the written answers, and nothing else of the game', async () => {
  const view = start();
  await type('why am I poor?{Enter}');
  const [url, init] = fetched.mock.calls[0]!;
  expect(url).toBe('https://ask.example/v1/ask');
  expect(init.credentials).toBe('omit');
  const body = JSON.parse(init.body);
  expect(Object.keys(body)).toEqual(['rules', 'question', 'facts']);
  // The Worker compares it with this file's.
  expect(body.rules).toBe(rules.saveVersion);
  expect(body.question).toBe('why am I poor?');
  for (const f of body.facts) {
    expect(Object.keys(f)).toEqual(['id', 'question', 'text', 'can_show']);
    // The Worker's limits (infra/ask/src/model.ts).
    expect(f.id).toMatch(/^[a-z]{2,16}$/);
    expect(f.question.length).toBeLessThanOrEqual(120);
    expect(f.text.length).toBeGreaterThan(0);
    expect(f.text.length).toBeLessThanOrEqual(2000);
  }
  expect(body.facts.length).toBeLessThanOrEqual(20);
  expect(init.body.length).toBeLessThan(16 * 1024);
  for (const p of view.players) expect(init.body).not.toContain(p.name);
});

it('never sends a name the player typed, or a place they cannot see', async () => {
  const view = viewFromFixture(citiesFixture(), 0);
  const rival = view.cities.find((c) => c.owner !== view.me) ?? view.cities[0]!;
  start({ views: [{ ...view, players: view.players.map((p) => ({ ...p, name: 'SENTINEL' + p.id })),
    cities: [...view.cities, { ...rival, id: 9999, owner: view.players.find((p) => p.id !== view.me)!.id, name: 'HIDDENTOWN', visible: false, detail: undefined }] }] });
  await type('what is going on?{Enter}');
  expect(fetched.mock.calls[0]![1].body).not.toMatch(/SENTINEL|HIDDENTOWN/);
});

it.each([
  [{ error: 'today', retry_after: 17_000 }, 429, 'No questions left for Claude today. Ask again in 5 hours.'],
  [{ error: 'today', retry_after: 60 }, 429, 'Ask again in an hour.'],
  [{ error: 'credit' }, 503, 'Claude’s questions are used up for now.'],
  [{ error: 'busy' }, 503, 'Claude is busy. Try again in a minute.'],
  [{ error: 'answer', why: 'too long' }, 502, 'Claude’s answer failed a check'],
  [{ error: 'rules' }, 409, 'Claude can’t answer for this version of the game.'],
  [{ error: 'off' }, 503, 'turned off for now'],
  [{ error: 'key' }, 503, 'Claude can’t answer right now.'],
  [{ error: 'failed' }, 502, 'Claude can’t answer right now.'],
  [{ error: 'constructor' }, 500, 'Claude can’t answer right now.'],
])('says why when the server gives %o, then the written answer', async (body, code, words) => {
  reply(body, code);
  start();
  await type('how do my units heal?{Enter}');
  await waitFor(() => expect(status()).toContain(words));
  expect(status()).toContain('Leave the unit alone');
});

it.each([['how do i heal my units', 1], ['how do my units heal?', 2]])('heads the written answer to %s with %i question(s)', async (typed, headings) => {
  reply({ error: 'busy' }, 503);
  start();
  await type(typed + '{Enter}');
  await waitFor(() => expect(status()).toContain('Leave the unit alone'));
  expect(document.querySelectorAll('.command-answer h3')).toHaveLength(headings);
});

it.each([
  ['the connection fails', new TypeError('Failed to fetch'), true, 'Claude can’t answer right now.'],
  ['the player is offline', new TypeError('Failed to fetch'), false, 'You’re offline'],
  ['it takes too long', new DOMException('', 'TimeoutError'), true, 'Claude took too long. Try again.'],
])('says so when %s', async (_, error, online, words) => {
  vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(online);
  fetched.mockRejectedValue(error);
  start();
  await type('how do my units heal?{Enter}');
  await waitFor(() => expect(status()).toContain(words));
  expect(status()).toContain('Leave the unit alone');
});

it('says it does not know when Claude does not', async () => {
  reply({ answer: null, show: null, next: [] });
  start();
  await type('who was napoleon?{Enter}');
  await waitFor(() => expect(status()).toContain('don’t know'));
});

it('drops a reply to a game or a question left behind, and keeps one that comes a turn later', async () => {
  let answer!: (r: Response) => void;
  const late = () => fetched.mockImplementation(() => new Promise((r) => { answer = r; }));
  late();
  const view = start();
  await type('how do my units heal?{Enter}');
  expect(status()).toContain('Thinking');
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  answer(Response.json({ answer: 'A turn later.', show: null, next: [] }));
  await waitFor(() => expect(status()).toContain('A turn later.'));
  await type('and then?{Enter}');
  act(() => useGame.setState({ sessionResets: useGame.getState().sessionResets + 1 }));
  answer(Response.json({ answer: 'Late words.', show: null, next: [] }));
  await new Promise((r) => setTimeout(r, 20));
  expect(status()).not.toMatch(/later|Late words/);
  await type('how do my units heal?{Enter}');
  const first = answer;
  await userEvent.keyboard('{Backspace}');
  expect(status()).toBe('');
  await type('why am I poor?{Enter}');
  first(Response.json({ answer: 'Late words.', show: null, next: [] }));
  await new Promise((r) => setTimeout(r, 20));
  expect(status()).toContain('Thinking');
  expect(status()).not.toContain('Late words');
});

const sent = (call: number) => JSON.parse(fetched.mock.calls[call]![1].body) as { question: string; facts: { id: string; question: string; text: string }[] };
const fact = (call: number, id: string) => sent(call).facts.find((f) => f.id === id)?.text;

it('is a chat: a follow-up keeps what was said on show and sends it along', async () => {
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toBeUndefined();
  reply({ answer: 'Horsemen too.', show: null, next: [] });
  // Not a question, and the name of a place: in a chat both still go to Claude.
  await type('and cities');
  expect(status()).toContain('Units with Siege.');
  expect(screen.getAllByRole('option')[0]!.textContent).toBe('Ask “and cities”Claude');
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(status()).toContain('Horsemen too.'));
  expect(status()).toMatch(/why am I poor\?.*Units with Siege\..*and cities.*Horsemen too\./);
  expect(sent(1).question).toBe('and cities');
  expect(fact(1, 'chat')).toBe('Player: why am I poor?\nYou: Units with Siege.');
});

it('follows on from a written answer', async () => {
  start();
  await userEvent.click(screen.getByRole('option', { name: /^How do I get more Gold/ }));
  expect(fetched).not.toHaveBeenCalled();
  await type('is that a lot?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(fact(0, 'chat')).toMatch(/^Player: How do I get more Gold\?\nYou: .+/);
});

it('is one row away when the bar opens again, but a new question there starts a new chat', async () => {
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  cleanup();
  render(<CommandBar close={vi.fn()} places={{ menu: openMenu, sidebar: vi.fn() }} />);
  expect(status()).toBe('');
  await userEvent.click(screen.getByRole('option', { name: 'Back to your chat' }));
  expect(status()).toContain('Units with Siege.');
  await userEvent.keyboard('{Backspace}');
  await type('why is my army weak?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
  expect(status()).not.toContain('poor');
  expect(fact(1, 'chat')).toBeUndefined();
});

it('keeps a long chat within the server’s limits', async () => {
  useChat.setState({ game: useGame.getInitialState().sessionResets, asked: 'win', typed: null,
    past: Array.from({ length: 30 }, (_, i) => ({ question: 'q'.repeat(200) + i, answer: 'a'.repeat(700), claude: true })) });
  start({ sessionResets: useGame.getInitialState().sessionResets });
  await userEvent.click(screen.getByRole('option', { name: 'Back to your chat' }));
  await type('what are granaries, spearmen, archers, walls and barracks for?{Enter}');
  const { facts } = sent(0);
  expect(facts.length).toBeLessThanOrEqual(20);
  for (const f of facts) { expect(f.id).toMatch(/^[a-z]{2,16}$/); expect(f.text.length).toBeLessThanOrEqual(2000); expect(f.question.length).toBeLessThanOrEqual(120); }
  expect(fetched.mock.calls[0]![1].body.length).toBeLessThan(16 * 1024);
});

it('tells Claude what the player has, and the card of a thing the question names', async () => {
  const view = viewFromFixture(citiesFixture(), 0);
  start({ views: [{ ...view, industry: {} as never }] });
  await type('why do I need munitions?{Enter}');
  const facts = sent(0).facts;
  expect(facts.find((f) => f.question.startsWith('What is Munitions'))!.text).toMatch(/Riflemen.*each use 1/);
  expect(fact(0, 'empire')).toContain(view.cities.find((c) => c.owner === view.me)!.name);
  expect(fact(0, 'game')).toContain('Industry (Beta) is on');
});

it('tries once more when an answer fails the check', async () => {
  reply({ answer: 'Second try.', show: null, next: [] });
  fetched.mockImplementationOnce(async () => Response.json({ error: 'answer', why: 'unknown place' }, { status: 502 }));
  start();
  await type('why am I poor?{Enter}');
  await waitFor(() => expect(status()).toContain('Second try.'));
  expect(fetched).toHaveBeenCalledTimes(2);
});

it('answers in an online game, where each player has their own device', async () => {
  start({ net: {} as never });
  await type('what are my units for?{Enter}');
  await waitFor(() => expect(status()).toContain('Units with Siege.'));
});

it('keeps to the written answers when two players share the screen', async () => {
  start({ humans: [0, 1] });
  await type('how do my units heal?');
  expect(screen.queryByRole('option', { name: /Claude/ })).toBeNull();
});

it.each([['turns it off', 'off'], ['clears the site data', null]])('sends nothing once another tab %s', async (_, value) => {
  start();
  await type('how do my units heal?');
  if (value) localStorage.setItem('legatum.askClaude', value); else localStorage.removeItem('legatum.askClaude');
  await userEvent.keyboard('{Enter}');
  await waitFor(() => expect(status()).toContain('Leave the unit alone'));
  expect(status()).not.toContain('Claude');
  expect(fetched).not.toHaveBeenCalled();
});

it('follows a choice made in another tab', () => {
  localStorage.setItem('legatum.askClaude', 'off');
  act(() => { window.dispatchEvent(new StorageEvent('storage', { key: 'legatum.askClaude' })); });
  expect(useAskClaude.getState().allowed).toBe(false);
});

it('a no that full storage refuses still ends the saved yes', () => {
  let kept: string | null = 'on';
  vi.stubGlobal('localStorage', { getItem: () => kept, setItem: () => { throw new DOMException('', 'QuotaExceededError'); }, removeItem: () => { kept = null; } });
  useAskClaude.getState().allow(false);
  vi.unstubAllGlobals();
  expect(kept).toBeNull();
  expect(useAskClaude.getState().allowed).toBeNull();
});

it('says what is sent beside the switch, on a computer and a phone', () => {
  for (const screenOf of [<AskSettings />, <SettingsPage onClose={vi.fn()} onAccount={vi.fn()} />]) {
    const { container } = render(screenOf);
    expect(container.textContent).toContain('Let Claude answer typed questions');
    expect(container.textContent).toContain('Anthropic gets your typed questions, the chat so far and game facts, including city names');
    cleanup();
  }
});
