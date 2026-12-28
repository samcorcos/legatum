// @vitest-environment happy-dom
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.hoisted(() => { vi.stubEnv('VITE_LEGATUM_FEEDBACK_URL', 'https://feedback.example/'); });
import { parse } from '../../../infra/feedback/src/issue';
import type { GameClient } from '../client';
import { factionName } from '../data';
import { FeedbackPage } from '../mobile/pages/FeedbackPage';
import { feedbackDetails } from '../sendFeedback';
import { useGame } from '../store';
import { citiesFixture } from '../test/citiesFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import { FeedbackDialog } from './FeedbackDialog';
import { GameMenu } from './GameMenu';

const GAME = 'web-1766900000000-0123456789abcdef-0123456789abcdef';
const fetched = vi.fn();
const client = { kind: 'wasm', archive: () => JSON.stringify({ metadata: { game_id: GAME } }) } as unknown as GameClient;
beforeEach(() => {
  fetched.mockReset();
  fetched.mockImplementation(async () => Response.json({ number: 42 }, { status: 201 }));
  vi.stubGlobal('fetch', fetched);
  const view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), client, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
});
afterEach(cleanup);
const box = () => screen.getByRole('textbox') as HTMLTextAreaElement;
const post = () => screen.getByRole('button', { name: 'Post publicly' });
const facts = () => Object.fromEntries(feedbackDetails(useGame.getState()).map(([key, , value]) => [key, value]));

it.each([['the dialog', FeedbackDialog], ['the phone page', FeedbackPage]])('%s says it is public, shows all it sends, and links to the issue in a new tab', async (_name, Form) => {
  const { container } = render(<Form onClose={vi.fn()} />);
  expect(container.textContent).toContain('This will be public.');
  expect((post() as HTMLButtonElement).disabled).toBe(true);
  await userEvent.type(box(), 'More maps please');
  await userEvent.click(post());
  const link = await screen.findByRole('link', { name: 'Open your issue' });
  expect([link.getAttribute('href'), link.getAttribute('target')]).toEqual(['https://github.com/samcorcos/legatum/issues/42', '_blank']);
  const [url, init] = fetched.mock.calls[0]!;
  const sent = JSON.parse(init.body);
  expect(url).toBe('https://feedback.example/v1/feedback');
  expect(sent).toEqual({ text: 'More maps please', details: facts() });
  expect(sent.details.game).toBe(GAME);
});

it('everything sent is shown first', () => {
  const { container } = render(<FeedbackDialog onClose={vi.fn()} />);
  for (const value of Object.values(facts())) expect(container.querySelector('dl')!.textContent).toContain(value);
});

it('keeps the words when sending fails, also after closing', async () => {
  fetched.mockImplementation(async () => Response.json({ error: 'today' }, { status: 429 }));
  const { unmount } = render(<FeedbackDialog onClose={vi.fn()} />);
  await userEvent.type(box(), 'Lost?');
  await userEvent.click(post());
  await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('try again tomorrow'));
  expect(box().value).toBe('Lost?');
  unmount();
  render(<FeedbackDialog onClose={vi.fn()} />);
  expect(box().value).toBe('Lost?');
});

it('the server takes the details of every people, map and kind of game', () => {
  const view = useGame.getState().views![0]!;
  for (const faction of new Set([...view.players.map((p) => p.faction), 'Byzantium', 'Switzerland', 'Sparta', 'Mongols', 'Inca'] as typeof view.players[number]['faction'][])) {
    useGame.setState({ views: [{ ...view, players: view.players.map((p) => p.id === view.me ? { ...p, faction } : p) }] });
    expect(facts().playing).toBe(factionName(faction));
    expect(parse({ text: 'hi', details: facts() })?.details).toEqual(facts());
  }
  useGame.setState({ views: [{ ...view, width: 31, height: 17 }], client: { kind: 'remote', gameId: 'secret-room' } as unknown as GameClient });
  expect(parse({ text: 'hi', details: facts() })?.details).toEqual(facts());
  expect(facts().kind).toMatch(/^Online/);
  expect(JSON.stringify(facts())).not.toContain('secret-room');
  useGame.setState({ views: null, client: null });
  expect(parse({ text: 'hi', details: facts() })?.details).toEqual(facts());
});

it('is in the game menu', async () => {
  render(<GameMenu />);
  await userEvent.click(screen.getByRole('button', { name: 'Menu' }));
  await userEvent.click(screen.getByRole('button', { name: 'Send feedback…' }));
  expect(screen.getByTestId('feedback-dialog')).toBeTruthy();
});

it.each(['feedback', 'suggestion', 'report a bug'])('the command bar finds it by "%s"', async (words) => {
  render(<GameMenu />);
  await userEvent.keyboard('{Control>}k{/Control}');
  await userEvent.type(screen.getByRole('combobox'), words);
  await userEvent.click(screen.getByRole('option', { name: /Send feedback/ }));
  expect(screen.getByTestId('feedback-dialog')).toBeTruthy();
});
