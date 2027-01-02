// @vitest-environment happy-dom
// Online PeaceTable verdict states: asking, yes, no + one-click fix, timeout + Ask again retry,
// unsupported older host, and async "What else can I get in payment?" fill (#5382, #5383).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { RemoteClient } from '../remote';
import { useGame } from '../store';
import type { CityId, ClaimView, PlayerView, SettlementFill, WarFront } from '../types';
import { PeaceTalks } from './PeaceTalks';

const SETTLEMENT_TIMEOUT_MS = 8000;

let container: HTMLDivElement, root: Root, view: PlayerView, socket: FakeSocket;
const THEM = 2;
const tired = { total: 40, turns: 40, units: 0, cities: 0 };
const city = (id: number, legal: number, holder: number, name = `City ${id}`): ClaimView => ({ city: id, name, legal, holder, points: 400 });
const payments = (payer: number, recipient: number) => [{ payer, recipient, elsewhere: { Coal: 8 }, cities: [], owed: {} }] as unknown as WarFront['payments'];

beforeEach(async () => {
  vi.useFakeTimers();
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

async function openOnline(opts: { settlementQuotes?: boolean; front?: Partial<WarFront>; ask?: CityId | null; cities?: boolean } = {}) {
  const local = new FixtureClient();
  await local.newGame(await local.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(local.debugState());
  view = local.view(0);
  for (const p of view.players) { p.gold = 340; if (p.id === THEM) p.is_human = false; }
  view.diplomacy.spare_supply = { [THEM]: { Coal: 50 } };
  view.diplomacy.relations = [{ a: 0, b: 1, state: 'War', effective_turn: 1, guarantee_until: 0, version: 0, war_id: 1, declarers: [0] }];
  view.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' }, effective_turn: 3, blocked_reason: null } as never];
  view.diplomacy.proposals = [];
  view.diplomacy.limited = {
    target: 1200, memory: 20, gold_percent: 0, conquests: [],
    wars: [{
      enemy: 1, mine: tired, theirs: tired, joiners: [], enemy_joiners: [],
      cities: [city(10, THEM, THEM, 'Chalco')],
      ...opts.front,
    }],
  };

  socket = new FakeSocket('ws://host/ws');
  const remote = new RemoteClient(0, 'Ada', socket.url, () => socket);
  remote.on({ forecast: () => useGame.setState((s) => ({ forecastTick: s.forecastTick + 1 })) });
  remote.connect();
  socket.open();
  socket.push({ type: 'seat_token', seat: 0, game_id: 'g1', token: 'tok' });
  socket.push({
    type: 'welcome', seat: 0, game_id: 'g1', orders: [],
    settlement_quotes: opts.settlementQuotes ?? true,
  });
  socket.push({ type: 'view', view });

  useGame.setState({
    client: remote, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0,
    diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace', cities: opts.cities ?? true, ...(opts.ask === null ? {} : { ask: opts.ask ?? 10 }) },
  });
  act(() => root.render(<PeaceTalks />));
  return remote;
}

const verdict = () => container.querySelector<HTMLElement>('[data-testid="deal-verdict"]');
const tid = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
const lastSent = (type: string) => [...socket.sent].reverse().find((m) => m.type === type) as { type: string; req_id: number; [k: string]: unknown } | undefined;

it('shows Asking while waiting, then yes when the host accepts demanding Chalco', async () => {
  await openOnline();
  expect(verdict()?.textContent).toContain('Asking');
  const req = lastSent('settlement_answer')!;
  expect(req).toMatchObject({ type: 'settlement_answer', to: THEM, cities: [10] });

  act(() => { socket.push({ type: 'settlement_answer', req_id: req.req_id, answer: true }); });
  expect(verdict()?.textContent).toContain('would sign this now');
});

it('shows refusal, waits for the one-click Drop Chalco probe, and never claims no Peace will sign prematurely', async () => {
  await openOnline();
  const req1 = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: req1.req_id, answer: false }); });

  // First probe for Drop Chalco (cities: []) is now in flight; show clear waiting copy and never claim "won't sign any Peace".
  expect(verdict()?.textContent).toContain('won’t sign this now');
  expect(verdict()?.textContent).toContain('Looking for terms they would sign…');
  expect(verdict()?.textContent).not.toContain('No reply yet.');
  expect(verdict()?.textContent).not.toContain('won’t sign any Peace this turn');
  const req2 = lastSent('settlement_answer')!;
  expect(req2.req_id).not.toBe(req1.req_id);
  expect(req2).toMatchObject({ type: 'settlement_answer', to: THEM, cities: [] });

  // Timeout during fix search after refusal shows non-contradictory copy + Ask again, and recovers on retry.
  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(verdict()?.textContent).toContain('won’t sign this now');
  expect(verdict()?.textContent).toContain('Couldn’t find terms they would sign.');
  expect(verdict()?.textContent).not.toContain('No reply yet.');
  const retryBtn = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Ask again')!;
  expect(retryBtn).toBeDefined();
  act(() => { retryBtn.click(); });
  expect(verdict()?.textContent).toContain('Looking for terms they would sign…');
  const req3 = lastSent('settlement_answer')!;
  expect(req3.req_id).not.toBe(req2.req_id);

  act(() => { socket.push({ type: 'settlement_answer', req_id: req3.req_id, answer: true }); });
  expect(verdict()?.textContent).toContain('They won’t give up Chalco.');
  expect(tid('settle-fix')?.textContent).toBe('Drop Chalco');
});

it('shows No reply yet. with Ask again after timeout, and recovers on retry', async () => {
  await openOnline();
  const req1 = lastSent('settlement_answer')!;
  expect(verdict()?.textContent).toContain('Asking');

  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(verdict()?.textContent).toContain('No reply yet.');
  const retryBtn = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Ask again')!;
  expect(retryBtn).toBeDefined();

  act(() => { retryBtn.click(); });
  expect(verdict()?.textContent).toContain('Asking');
  const req2 = lastSent('settlement_answer')!;
  expect(req2.req_id).not.toBe(req1.req_id);

  act(() => { socket.push({ type: 'settlement_answer', req_id: req2.req_id, answer: true }); });
  expect(verdict()?.textContent).toContain('would sign this now');
});

it('shows an explicit muted message when the host does not advertise settlement_quotes', async () => {
  await openOnline({ settlementQuotes: false });
  expect(verdict()?.textContent).toContain('Live answers aren’t available');
  expect(socket.sent.some((m) => m.type === 'settlement_answer')).toBe(false);
});

it('handles online "What else can I get in payment?" fill asynchronously', async () => {
  await openOnline({
    front: { cities: [city(10, THEM, 0, 'Chalco')], payments: payments(THEM, 0) },
    cities: false,
    ask: null,
  });
  const ansReq = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ansReq.req_id, answer: true }); });

  expect(tid('settle-ask')).not.toBeNull();
  act(() => { tid('settle-ask')!.click(); });
  expect(verdict()?.textContent).toContain('Asking');
  const fillReq = lastSent('settlement_fill')!;
  expect(fillReq).toMatchObject({ type: 'settlement_fill' });

  const filled: SettlementFill = {
    kind: 'filled',
    concession: { payer: THEM, recipient: 0, gold: 80, gold_per_turn: 0, resource: null, at_once: false },
  };
  act(() => { socket.push({ type: 'settlement_fill', req_id: fillReq.req_id, fill: filled }); });
  // Follow-up settlement_answer for the newly filled terms arrives after debounce.
  act(() => { vi.advanceTimersByTime(300); });
  const ans2 = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ans2.req_id, answer: true }); });
  expect(verdict()?.textContent).toContain('80 Gold added.');
});

it('never hides unknown when a client returns done(null)', async () => {
  await openOnline();
  const req = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: req.req_id, answer: null }); });
  expect(verdict()?.textContent).toContain('Couldn’t check whether');
});

it('retries a timed-out payment fill when pressing the main payment button again', async () => {
  await openOnline({
    front: { cities: [city(10, THEM, 0, 'Chalco')], payments: payments(THEM, 0) },
    cities: false,
    ask: null,
  });
  const ansReq = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ansReq.req_id, answer: true }); });

  act(() => { tid('settle-ask')!.click(); });
  const fill1 = lastSent('settlement_fill')!;
  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(verdict()?.textContent).toContain('No reply yet.');

  // Pressing the enabled "What else can I get in payment?" button retries instead of sticking on cached no_reply.
  act(() => { tid('settle-ask')!.click(); });
  const fill2 = lastSent('settlement_fill')!;
  expect(fill2.req_id).not.toBe(fill1.req_id);
  expect(verdict()?.textContent).toContain('Asking');

  const filled: SettlementFill = {
    kind: 'filled',
    concession: { payer: THEM, recipient: 0, gold: 60, gold_per_turn: 0, resource: null, at_once: false },
  };
  act(() => { socket.push({ type: 'settlement_fill', req_id: fill2.req_id, fill: filled }); });
  act(() => { vi.advanceTimersByTime(300); });
  const ans2 = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ans2.req_id, answer: true }); });
  expect(verdict()?.textContent).toContain('60 Gold added.');
});

it('holds refit and fix search while an online locked-terms probe is asking or timed out', async () => {
  await openOnline({
    front: { cities: [city(10, THEM, 0, 'Chalco')], payments: payments(THEM, 0) },
    cities: false,
    ask: null,
  });
  const initialAns = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: initialAns.req_id, answer: true }); });

  // Lock 160 Gold, and add 2 Coal unlocked.
  const goldInput = container.querySelector<HTMLInputElement>('[data-testid="pay-gold"] input')!;
  act(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    setter.call(goldInput, '160');
    goldInput.dispatchEvent(new Event('input', { bubbles: true }));
    goldInput.dispatchEvent(new Event('change', { bubbles: true }));
  });
  act(() => { tid('pay-coal')!.click(); });
  act(() => { tid('lock-resource')!.click(); }); // unlock Coal
  act(() => { vi.advanceTimersByTime(300); });

  // Main draft (160 Gold + Coal) is refused -> table must probe locked-only (160 Gold).
  const draftReq = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: draftReq.req_id, answer: false }); });

  // While the locked-terms probe is in flight: show clear post-refusal waiting copy and never offer settle-ask.
  expect(verdict()?.textContent).toContain('Looking for terms they would sign…');
  expect(verdict()?.textContent).not.toContain('Asking can change what you did not lock.');
  expect(tid('settle-ask')).toBeNull();
  const lockedReq1 = lastSent('settlement_answer')!;
  expect(lockedReq1.req_id).not.toBe(draftReq.req_id);

  // If the locked-terms probe times out, show non-contradictory copy + Ask again (still no false settle-ask).
  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(verdict()?.textContent).toContain('Couldn’t find terms they would sign.');
  expect(verdict()?.textContent).not.toContain('No reply yet.');
  expect(verdict()?.textContent).not.toContain('Asking can change what you did not lock.');
  expect(tid('settle-ask')).toBeNull();

  // Retry via Ask again -> late reply says locked 160 Gold is refused, and cities alone are already cached as yes.
  const retryBtn = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Ask again')!;
  act(() => { retryBtn.click(); });
  const lockedReq2 = lastSent('settlement_answer')!;
  expect(lockedReq2.req_id).not.toBe(lockedReq1.req_id);
  act(() => { socket.push({ type: 'settlement_answer', req_id: lockedReq2.req_id, answer: false }); });
  expect(verdict()?.textContent).toContain('Your locked terms are already too much');
});

it('returns keyboard focus cleanly when "What else can I get in payment?" re-enables or finishes online', async () => {
  await openOnline({
    front: { cities: [city(10, THEM, 0, 'Chalco')], payments: payments(THEM, 0) },
    cities: false,
    ask: null,
  });
  const ansReq = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ansReq.req_id, answer: true }); });

  // 1. Timeout re-enables the payment button: focus returns cleanly from Close/body to settle-ask.
  const askBtn = tid('settle-ask')!;
  askBtn.focus();
  act(() => { askBtn.click(); });
  expect(askBtn.disabled).toBe(true);
  // Real browsers blur a button when it becomes disabled, parking focus on Close or body.
  const closeBtn = container.querySelector<HTMLButtonElement>('.nt-close')!;
  closeBtn.focus();
  expect(document.activeElement).toBe(closeBtn);

  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(tid('settle-ask')!.disabled).toBe(false);
  expect(document.activeElement).toBe(tid('settle-ask'));

  // 2. Successful fill replaces settle-ask with the send button: focus moves cleanly to settlement-propose.
  act(() => { tid('settle-ask')!.click(); });
  closeBtn.focus();
  const fillReq = lastSent('settlement_fill')!;
  const filled: SettlementFill = {
    kind: 'filled',
    concession: { payer: THEM, recipient: 0, gold: 80, gold_per_turn: 0, resource: null, at_once: false },
  };
  act(() => { socket.push({ type: 'settlement_fill', req_id: fillReq.req_id, fill: filled }); });
  expect(document.activeElement).toBe(tid('settlement-propose'));
});

it('does not steal keyboard focus if the player moved to another control while payment fill is in flight', async () => {
  await openOnline({
    front: { cities: [city(10, THEM, 0, 'Chalco')], payments: payments(THEM, 0) },
    cities: false,
    ask: null,
  });
  const ansReq = lastSent('settlement_answer')!;
  act(() => { socket.push({ type: 'settlement_answer', req_id: ansReq.req_id, answer: true }); });

  const askBtn = tid('settle-ask')!;
  askBtn.focus();
  act(() => { askBtn.click(); });

  const goldInput = container.querySelector<HTMLInputElement>('[data-testid="pay-gold"] input')!;
  goldInput.focus();
  expect(document.activeElement).toBe(goldInput);

  act(() => { vi.advanceTimersByTime(SETTLEMENT_TIMEOUT_MS + 10); });
  expect(document.activeElement).toBe(goldInput);
});
