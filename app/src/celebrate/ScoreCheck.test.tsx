// @vitest-environment happy-dom
// The Age score check (user, 2026-11-22): every player tallies up when a World Age begins. The track shows who is ahead,
// the sheet shows each way to score as boxes with how to win the next point, and it plays after the opener's era-up.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { withScoreCheck, withV2, withWorldAges } from '../test/vpV2Fixture';
import { momentsForTurn, planMoments } from './moments';
import { scoreCheckFor } from './scoreCheckCards';
import { ageEra } from '../test/ageCardFixture';
import { cardRule } from './ageCardText';
import { ScoreCheck } from './ScoreCheck';
import { EraUpTakeover } from './EraUpTakeover';
import type { PlayerView } from '../types';
import { useAdvisor } from '../ui/advisorModel';
import { meetEveryone } from '../test/meetEveryone';

let host: HTMLElement, root: Root, base: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = meetEveryone(structuredClone(client.view(0)));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

describe('the score check model', () => {
  it('puts every empire on the track at its VP and says where you stand', () => {
    const view = meetEveryone(withScoreCheck(base));
    const card = scoreCheckFor(view, 3, view.me);
    expect(card.track).toHaveLength(11);
    expect(card.track[5].pieces.map((p) => p.faction)).toEqual(['Mongols']);
    expect(card.track[5].pieces.map((p) => p.name)).toEqual(['Mongols']);
    expect(card.track[3].pieces.some((p) => p.isMine)).toBe(true);
    expect(card.standing).toBe('You: 3 VP, tied 2nd with the Celts and Switzerland.');
    expect(card.leader).toBe('Leader: the Mongols, 5 VP.');
    expect(card.opener).toBe('You reached the Medieval era first.');
    expect(card.hold).toBeNull();
  });

  it('with targets that differ, the lead is progress toward each own target, and never a negative gap', () => {
    const view = withScoreCheck(base);
    const rival = view.players.find((p) => p.faction === 'Mongols')!.team;
    const score = (mine: [number, number], theirs: [number, number]) => {
      const of = (t: number) => (t === view.team ? mine : t === rival ? theirs : [0, 10]) as [number, number];
      const met = meetEveryone({ ...view, standings: view.standings.map((s) => ({ ...s, vp: of(s.team)[0], target: of(s.team)[1] })) });
      const { standing, leader } = scoreCheckFor(met, 3, met.me);
      return `${standing} ${leader}`;
    };
    expect(score([6, 10], [11, 20])).toMatch(/^You: 6 VP, 1st of \d+\. You lead\.$/);
    expect(score([11, 20], [6, 10])).toMatch(/^You: 11 VP, 2nd of \d+\. Leader: the Mongols, 6 of 10 VP\.$/);
    expect(score([5, 10], [3, 10])).toMatch(/You lead by 2 VP\.$/);
  });

  it('only a team at its own target stands on Win, and a piece tells its own VP and target (#2883)', () => {
    const view = withScoreCheck(base);
    const rival = view.players.find((p) => p.faction === 'Mongols')!;
    const stands = (mine: [number, number], theirs: [number, number]) => {
      const met = meetEveryone({ ...view, standings: view.standings.map((s) => { const [vp, target] = s.team === view.team ? mine : s.team === rival.team ? theirs : [0, 10]; return { ...s, vp, target }; }) });
      const space = scoreCheckFor(met, 3, met.me).track.find((s) => s.pieces.some((p) => p.id === rival.id))!;
      const piece = space.pieces.find((p) => p.id === rival.id)!;
      return [space.vp, piece.vp, piece.target];
    };
    expect(stands([3, 10], [11, 20])).toEqual([5, 11, 20]);
    expect(stands([3, 10], [20, 20])).toEqual([10, 20, 20]);
    expect(stands([11, 20], [6, 10])).toEqual([12, 6, 10]);
    expect(stands([11, 20], [10, 10])).toEqual([20, 10, 10]);
    expect(stands([3, 10], [12, 10])).toEqual([10, 12, 10]);
    expect(stands([3, 10], [19, 20])).toEqual([9, 19, 20]);
  });

  it('places teams in rank order, and tags a score out of another target (#2883)', () => {
    const view = withScoreCheck(base);
    const met = meetEveryone({ ...view, standings: view.standings.map((s) => ({ ...s, ...(s.team === view.team ? { vp: 11, target: 20 } : { vp: 6, target: 10 }) })) });
    const { track, standing } = scoreCheckFor(met, 3, met.me);
    const rivals = met.standings.length - 1;
    expect(standing).toBe(`You: 11 VP, ${rivals + 1}th of ${rivals + 1}.`);
    expect(track[11].pieces.map((p) => [p.isMine, p.tag])).toEqual([[true, undefined]]);
    // Said once for the pile, on its last crest.
    expect(track[12].pieces.map((p) => p.tag)).toEqual([...Array<undefined>(rivals - 1).fill(undefined), '6/10']);
    const start = { ...met, standings: met.standings.map((s) => ({ ...s, vp: 0 })) };
    expect(scoreCheckFor(start, 3, met.me).track[0].pieces.some((p) => p.tag)).toBe(false);
  });

  it('an empire you have not met is an unnamed "?" piece, and the lines name it as unknown', () => {
    const view = withScoreCheck(base);
    const celts = view.players.find((p) => p.faction === 'Celts')!;
    view.diplomacy = { ...view.diplomacy, met: [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team && t !== celts.team), relations: view.diplomacy.relations.filter((r) => r.state !== 'War') };
    const card = scoreCheckFor(view, 3, celts.id);
    const piece = card.track.flatMap((s) => s.pieces).find((p) => p.id === celts.id)!;
    expect(piece).toMatchObject({ unmet: true, name: 'Unknown empire' });
    expect(card.standing).toBe('You: 3 VP, tied 2nd with Switzerland and an unknown empire.');
    expect(card.opener).toBe('An unknown empire reached the Medieval era first.');
  });

  it('fills your sheet: the scored Age, the new card, the capitals and the held wonder', () => {
    const view = withScoreCheck(base);
    const card = scoreCheckFor(view, 3, view.me);
    const ages = card.lines.find((l) => l.key === 'ages')!;
    expect(ages.boxes.slice(0, 3).map((b) => b.state)).toEqual(['kept', 'new', 'later']);
    // A box still to come names its Age, as the heading does; the row terms are just the VP.
    expect(ages.boxes[2].title).toBe('Renaissance: not begun yet');
    expect(ages.terms).toBe('1 VP each');
    // The new card is named with its price and where you stand with it.
    expect(ages.how.startsWith(`New card: ${view.eras.find((e) => e.era === 3)!.objectives[0].name}: `)).toBe(true);
    expect(ages.fresh).toBe(true);
    expect(ages.open).toBe(1);
    const capitals = card.lines.find((l) => l.key === 'capitals')!;
    expect(capitals.boxes.every((b) => b.state === 'open')).toBe(true);
    expect(capitals.boxes).toHaveLength(view.players.filter((p) => p.team !== view.team).length);
    expect(capitals.how).toBe('Take a rival’s original capital');
    const wonders = card.lines.find((l) => l.key === 'wonders')!;
    // One box per wonder, one cell wide (1 VP), drawing the wonder's icon; capitals draw their star.
    const held = wonders.boxes.filter((b) => b.state === 'held');
    expect(held).toHaveLength(1);
    expect(held[0]).toMatchObject({ span: 1, icon: expect.stringMatching(/^building-/) });
    expect(capitals.boxes.every((b) => b.star)).toBe(true);
    const goal = card.lines.find((l) => l.key === 'goal')!;
    expect(goal.boxes.reduce((n, b) => n + (b.span ?? 1), 0)).toBe(2);
    expect(goal.boxes[0].icon).toBeTruthy();
    expect(wonders.detail).toContain('Library of Alexandria');
  });

  it('names a rival holding its target, and how soon it wins', () => {
    const view = withScoreCheck(base);
    const mongols = view.standings.find((s) => view.players.find((p) => p.id === s.members[0])?.faction === 'Mongols')!;
    mongols.vp = 10;
    mongols.victory_hold = { turns_held: 6, turns_needed: 10 };
    const card = scoreCheckFor(view, 3, view.me);
    expect(card.hold).toBe('The Mongols hold 10 VP and win in 4 turns unless someone stops them.');
    expect(card.track[10].pieces.map((p) => p.faction)).toEqual(['Mongols']);
    mongols.victory_hold = { turns_held: 10, turns_needed: 10 };
    expect(scoreCheckFor(view, 3, view.me).hold).toBe('The Mongols hold 10 VP and win this turn unless someone stops them.');
  });

  it('counts the empires you have not met, and names no leaders when you are one of them (#2883)', () => {
    const view = withScoreCheck(base);
    view.diplomacy = { ...view.diplomacy, met: [view.team], relations: view.diplomacy.relations.filter((r) => r.state !== 'War') };
    expect(scoreCheckFor(view, 3, view.me).standing).toBe('You: 3 VP, tied 2nd with 2 unknown empires.');
    for (const s of view.standings) if (s.team !== view.team) s.vp = 5;
    expect(scoreCheckFor(view, 3, view.me).leader).toBe(`Leaders: ${view.standings.length - 1} unknown empires, 5 VP each.`);
    for (const s of view.standings) s.vp = 5;
    const tied = scoreCheckFor(view, 3, view.me);
    expect(tied.standing).toBe(`You: 5 VP, tied 1st with ${view.standings.length - 1} unknown empires.`);
    expect(tied.leader).toBe('');
  });
});

describe('when it plays', () => {
  it('every player gets it when an Age begins, right after the opener’s own era-up', () => {
    const view = withScoreCheck(base);
    // The turn before had the same score: no point was gained, so nothing leads the era-up.
    const before = { ...view, turn: view.turn - 1 };
    const moments = momentsForTurn([{ type: 'EraEntered', player: view.me, era: 3, first: true }, { type: 'AgeBegan', era: 3, first: view.me }], view.me, before, view);
    const { shown } = planMoments(moments);
    expect(shown.map((m) => (m.eraUp ? 'era-up' : m.scoreCheck ? 'score-check' : m.title))).toEqual(['era-up', 'score-check']);
    // A rival opened the Age: the score check alone, first.
    const rival = view.players.find((p) => p.team !== view.team)!.id;
    const theirs = planMoments(momentsForTurn([{ type: 'AgeBegan', era: 3, first: rival }], view.me, before, view)).shown;
    expect(theirs).toHaveLength(1);
    expect(theirs[0].scoreCheck?.opener).toBe('The Mongols reached the Medieval era first.');
  });

  it('pairs both live checks with their era-ups and prices each card from the resolved turn', () => {
    const view = withWorldAges(base);
    const { shown } = planMoments(momentsForTurn([
      { type: 'EraEntered', player: view.me, era: 2, first: true },
      { type: 'AgeBegan', era: 2, first: view.me },
      { type: 'EraEntered', player: view.me, era: 3, first: true },
      { type: 'AgeBegan', era: 3, first: view.me },
    ], view.me, base, view));
    expect(shown.map((m) => m.scoreCheck?.era ?? m.eraUp?.eraName)).toEqual(['Classical', 2, 'Medieval', 3]);
    const [, classical, , medieval] = shown;
    act(() => root.render(<ScoreCheck moment={classical} dismiss={vi.fn()} />));
    const fresh = () => host.querySelector('[data-testid=age-new-card]')!;
    expect(fresh().textContent).toContain('New card · Classical Age');
    expect(fresh().querySelector('h3')?.textContent).toBe('Tribute');
    expect(fresh().querySelector('p')?.textContent).toBe('Pay 450 Gold.');
    expect(fresh().querySelector('.sc-rise')?.textContent).toBe('Costs 600 Gold in the Renaissance Age.');
    expect(host.querySelector('[data-testid=age-older] [data-era]')).toBeNull();
    act(() => root.render(<ScoreCheck moment={medieval} dismiss={vi.fn()} />));
    expect(fresh().textContent).toContain('New card · Medieval Age');
    expect(fresh().querySelector('h3')?.textContent).toBe('Triumph');
    expect(fresh().querySelector('p')?.textContent).toBe('Retire a unit with 3 promotions.');
    expect(host.querySelector('[data-testid=age-older] [data-era="2"] .sc-price b')?.textContent).toBe('450 Gold');
  });

  it('points to the Victory race for extra unpaid cards without claiming G opens it', () => {
    const view = withV2(base, { era: 7 });
    const [m] = momentsForTurn([{ type: 'AgeBegan', era: 7, first: view.me }], view.me, base, view);
    act(() => root.render(<ScoreCheck moment={m} dismiss={vi.fn()} />));
    expect(host.querySelector('.sc-older-foot')?.textContent).toContain('2 more unpaid cards in the Victory race.');
  });

  it('the era-up no longer repeats the points in a World Ages game', () => {
    const view = withWorldAges(base);
    useGame.setState({ views: [view], seat: 0 });
    const m = momentsForTurn([{ type: 'EraEntered', player: 0, era: 2, first: false }], 0, base, view)[0];
    act(() => root.render(<EraUpTakeover moment={m} dismiss={vi.fn()} />));
    expect(host.querySelector('[data-testid=era-up-objectives]')).toBeNull();
    expect(host.textContent).not.toContain('Victory points open now');
  });
});

describe('shown again from the report', () => {
  it('marks the newest Age begun as new and says the sheet is the score now', () => {
    const view = withScoreCheck(base);
    // Replaying the Classical Age (II) on turn 92, after the Medieval Age (III) has begun.
    const [m] = momentsForTurn([{ type: 'AgeBegan', era: 2, first: view.me }], view.me, null, view, 'replay');
    const card = m.scoreCheck!;
    const ages = card.lines.find((l) => l.key === 'ages')!;
    expect(ages.boxes.slice(0, 3).map((b) => b.state)).toEqual(['kept', 'new', 'later']);
    expect(ages.how.startsWith(`New card: ${view.eras.find((e) => e.era === 3)!.objectives[0].name}: `)).toBe(true);
    act(() => root.render(<ScoreCheck moment={m} dismiss={vi.fn()} />));
    expect(host.querySelector('.sc-kicker')?.textContent).toBe('The score now · Turn 92');
    expect(host.querySelector('.sc-title')?.textContent).toBe('The Classical Age');
    expect(host.querySelector('[data-testid=age-new-card] .sc-nc-eyebrow')?.textContent).toContain('Newest card · Medieval Age');
  });

  it.each(['Science', 'Food'] as const)('keeps an active %s price on replay and after the next Age', (price) => {
    const view = withWorldAges(base);
    const kind = price === 'Science' ? 'Treatise' : 'Tribute';
    const payment = { era: 2, price: 320, paid: 150 };
    const me = view.players.find((p) => p.id === view.me)!;
    if (price === 'Science') me.treatise = payment;
    else me.food_tribute = payment;
    const medieval = view.eras.find((e) => e.era === 3)!;
    view.eras = [ageEra(2, 'Classical', kind, kind, `${kind}: pay 320 ${price}`, { price, amount: 320 }, { price, amount: 450 })];
    const [m] = momentsForTurn([{ type: 'AgeBegan', era: 2, first: view.me }], view.me, null, view, 'replay');
    act(() => root.render(<ScoreCheck moment={m} dismiss={vi.fn()} />));
    expect(host.querySelector('.sc-nc-price')?.textContent).toBe(`150 of 320 ${price} paid`);
    expect(host.querySelector('.sc-rise')).toBeNull();

    const before = structuredClone(view);
    view.eras[0].objectives[0].price = { price, amount: 450 };
    view.eras.push(medieval);
    expect(scoreCheckFor(view, 3, view.me, before).board.unpaid[0]).toMatchObject({
      price: `320 ${price}`, status: `150 of 320 ${price} paid`, later: null, was: null,
    });
  });

  it('never says an older card is open when none is', () => {
    const card = scoreCheckFor(withScoreCheck(base), 3, 0);
    const ages = card.lines.find((l) => l.key === 'ages')!;
    expect(ages.detail).toBe('A card never expires. Its price can rise until you start paying.');
  });
});

describe('the takeover', () => {
  it('shows the track, your sheet and one primary that closes it', () => {
    const view = withScoreCheck(base);
    const m = momentsForTurn([{ type: 'AgeBegan', era: 3, first: view.me }], view.me, base, view)[0];
    const dismiss = vi.fn();
    act(() => root.render(<ScoreCheck moment={m} dismiss={dismiss} />));
    const t = host.querySelector('[data-testid=score-check]')!;
    expect(t.querySelector('.sc-kicker')?.textContent).toBe('A new Age · Turn 92');
    expect(t.querySelector('.sc-title')?.textContent).toBe('The Medieval Age begins');
    // The new card leads, with its VP and its rule; the Age cards have their own board, not a row of the sheet.
    const fresh = t.querySelector('[data-testid=age-new-card]')!;
    expect(fresh.getAttribute('data-era')).toBe('3');
    const drawn = view.eras.find((e) => e.era === 3)!.objectives[0];
    expect(fresh.querySelector('h3')?.textContent).toBe(drawn.name);
    expect(fresh.querySelector('.sc-nc-eyebrow')?.textContent).toBe('New card · Medieval Age1 VP');
    expect(fresh.querySelector('p')?.textContent).toBe(cardRule(drawn.text));
    expect(t.querySelector('[data-testid=age-paid]')?.textContent).toContain('1 VP kept for good.');
    expect(t.querySelectorAll('[data-testid=score-track] li')).toHaveLength(11);
    expect(t.querySelector('.sc-piece[data-vp="5"]')?.getAttribute('title')).toBe('Mongols: 5 of 10 VP');
    expect([...t.querySelectorAll('.sc-row[data-line] .sc-name b')].map((b) => b.textContent)).toEqual(['Rival capitals', 'World wonders', 'Faction goal']);
    // The boxes draw the thing that scores: the wonder's icon, the capital's star.
    expect(t.querySelector('.sc-row[data-line=wonders] .sc-box.held .mask-icon')).not.toBeNull();
    expect(t.querySelector('.sc-row[data-line=capitals] .sc-box svg path')).not.toBeNull();
    expect(t.querySelector('.sc-row[data-line=wonders] .sc-box.held')?.getAttribute('data-span')).toBe('1');
    expect(t.querySelectorAll('[data-primary-action]')).toHaveLength(1);
    act(() => t.querySelector<HTMLButtonElement>('[data-primary-action]')!.click());
    expect(dismiss).toHaveBeenCalledOnce();
  });
});

describe('the advisor on the score check', () => {
  const show = (view: PlayerView) => {
    const m = momentsForTurn([{ type: 'AgeBegan', era: 3, first: view.me }], view.me, base, view)[0];
    act(() => root.render(<ScoreCheck key={Math.random()} moment={m} dismiss={vi.fn()} />));
    return host.querySelector('[data-testid=score-coach]');
  };
  afterEach(() => useAdvisor.setState({ enabled: true, seen: [] }));

  it('says how to win on the first two score checks, then lets the sheet speak', () => {
    useAdvisor.setState({ enabled: true, seen: ['welcome'] });
    const view = withScoreCheck(base);
    const coach = show(view);
    expect(coach?.textContent).toContain('On your sheet, each small square is 1 victory point (VP); a wide one is 2. Filled ones are yours.');
    expect(coach?.textContent).toContain('The new Age card is a price. Pay it in the Victory race to score its VP.');
    expect(coach?.textContent).toContain('Hold 10 VP for 10 turns to win. If nobody does by turn 500, the most VP then wins.');
    // The header's win line is not repeated while the note says it.
    expect(host.querySelector('.sc-rule')?.textContent).not.toContain('to win');
    // The one primary is still Continue; showing the note counts it, however the check is closed.
    expect(host.querySelectorAll('[data-primary-action]')).toHaveLength(1);
    expect(useAdvisor.getState().seen).toContain('scoreHelp1');
    expect(show(view)).not.toBeNull();
    expect(useAdvisor.getState().seen).toContain('scoreHelp2');
    expect(show(view)).toBeNull();
  });

  it('stays off with the advisor off', () => {
    useAdvisor.setState({ enabled: false, seen: [] });
    expect(show(withScoreCheck(base))).toBeNull();
  });
});
