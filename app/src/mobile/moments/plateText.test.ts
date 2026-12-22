import { describe, expect, it } from 'vitest';
import type { EraUpCard } from '../../celebrate/eraUp';
import type { Moment } from '../../celebrate/moments';
import type { ScoreCheckCard, SheetLine } from '../../celebrate/scoreCheckCards';
import { eraBrings, eraProgress, eraTitle, naturalWonderLines, phoneDraws, unitLines, vpBoxes, wonderKicker } from './plateText';

const moment = (extra: Partial<Moment>): Moment => ({ id: 'm', eventIndex: 0, tier: 'major', owner: 0, faction: 'Rome', partner: false, at: null, title: 'T', effect: '', lore: '', details: [], deltas: [], ...extra });

describe('phone moment plates', () => {
  it('draws every card the lane shows, and leaves a minor one to the counters', () => {
    expect(phoneDraws(moment({ wonder: 'GreatLibrary' }))).toBe(true);
    expect(phoneDraws(moment({ naturalWonder: 'MountFuji', noReward: true }))).toBe(true);
    expect(phoneDraws(moment({ unitIntro: { id: 'knight', kind: 'Knight', faction: 'Rome' } }))).toBe(true);
    expect(phoneDraws(moment({ kicker: 'Treaty', treaty: { kind: 'Alliance', ours: { id: 0, faction: 'Rome' }, theirs: { id: 1, faction: 'Egypt' } } }))).toBe(true);
    expect(phoneDraws(moment({ vp: { how: 'x', total: 1, target: 10 } as Moment['vp'] }))).toBe(true);
    expect(phoneDraws(moment({ tier: 'minor', title: 'A city grows' }))).toBe(false);
  });

  it('a wonder kicker names the event, the city and the VP, never the yield', () => {
    expect(wonderKicker(moment({ kicker: 'World wonder built', place: 'Bern', effect: '+1 VP while you hold it · +2 Science in Bern · only one in the world' })))
      .toBe('World wonder built · Bern · +1 VP while you hold it');
  });

  it('a natural wonder leads with what was gained, then at most two more lines', () => {
    expect(naturalWonderLines(moment({ effect: '+40 Gold', gains: [{ icon: 'yield-gold', text: '+40 Gold' }], details: ['Bonus.', 'Found.', 'Extra.'] }))).toEqual(['+40 Gold', 'Bonus.', 'Found.']);
  });

  it('VP boxes: kept, then held, then the new card outlined, padded to the target; a 2 VP card is one wide box', () => {
    const line = (boxes: SheetLine['boxes']): SheetLine => ({ key: 'ages', name: '', terms: '', boxes, how: '', detail: '', open: 0 });
    const card = {
      target: 10, board: { priceEra: 6, fresh: { paid: false }, unpaid: [], paid: [] },
      lines: [line([{ state: 'kept', mark: 'II', title: '' }, { state: 'new', mark: 'VI', span: 2, title: '' }, { state: 'later', mark: 'VII', span: 2, title: '' }]),
        { ...line([{ state: 'held', star: true, title: '' }, { state: 'open', title: '' }]), key: 'capitals' }],
    } as unknown as ScoreCheckCard;
    const boxes = vpBoxes(card);
    expect(boxes.map((b) => `${b.state}${b.span}`)).toEqual(['kept1', 'held1', 'new2', 'open1', 'open1', 'open1', 'open1', 'open1', 'open1']);
    expect(boxes.reduce((n, b) => n + b.span, 0)).toBe(10);
  });

  it('an era title never says "Age Era"', () => {
    expect(eraTitle('Industrial')).toBe('The Industrial Era');
    expect(eraTitle('Machine Age')).toBe('The Machine Age');
    expect(eraTitle('World War')).toBe('The World War Era');
  });

  it('an era names at most three new pieces and counts the rest', () => {
    const card = { techs: [{ known: false }, { known: true }], brings: ['Knight', 'Castle', 'Pikeman', 'Trebuchet'].map((name) => ({ name })) } as unknown as EraUpCard;
    expect(eraBrings(card)).toBe('New: Knight, Castle, Pikeman and 1 more.');
    expect(eraProgress(card)).toBe('1 of its 2 technologies still to research.');
    expect(eraBrings({ ...card, brings: card.brings.slice(0, 2) })).toBe('New: Knight and Castle.');
  });
});

describe('a first unit\'s lines', () => {
  it('drops a clause the description already says, and names the era', () => {
    expect(unitLines('Holds ground and takes cities; beats mounted units.', 'The rifle line of the Industrial era. +40% strength against mounted units.'))
      .toBe('Holds ground and takes cities. The rifle line of the Industrial Era. +40% strength against mounted units.');
    expect(unitLines('Fast; scouts ahead', 'The Machine age tank.')).toBe('Fast; scouts ahead. The Machine Age tank.');
    expect(unitLines('Founds a city', '')).toBe('Founds a city.');
  });
});
