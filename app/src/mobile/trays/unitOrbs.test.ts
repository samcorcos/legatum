import { describe, expect, it } from 'vitest';
import type { PlayerView, UnitView } from '../../types';
import { MAX_ORBS, pillageGain, shortBlocker, splitOrbs, unitOrbs, type Orb } from './unitOrbs';

const orb = (key: string, extra: Partial<Orb> = {}): Orb => ({ key, label: key, icon: 'mark-move', onClick: () => {}, ...extra });

describe('splitOrbs', () => {
  it('keeps four orders for the tray (More takes the fifth place) and hands the situational ones to the unit page', () => {
    const { shown, rest } = splitOrbs(['upgrade', 'heal', 'pillage', 'rest', 'skip', 'retire'].map((k) => orb(k)));
    expect(shown.map((o) => o.key)).toEqual(['upgrade', 'heal', 'rest', 'skip']);
    expect(rest.map((o) => o.key)).toEqual(['pillage', 'retire']);
    expect(shown.length).toBe(MAX_ORBS - 1);
  });

  it('never pushes Cancel, a red Disband, Fortify or Skip turn off the tray, and keeps their place in the order', () => {
    const { shown, rest } = splitOrbs([orb('disband', { danger: true }), 'upgrade', 'pillage', 'heal', 'rest', 'skip'].map((o) => (typeof o === 'string' ? orb(o) : o)).concat(orb('cancel')));
    expect(shown.map((o) => o.key)).toEqual(['disband', 'rest', 'skip', 'cancel']);
    expect(rest.map((o) => o.key)).toEqual(['upgrade', 'pillage', 'heal']);
  });

  it('leaves a short list alone', () => {
    expect(splitOrbs([orb('rest'), orb('skip')])).toEqual({ shown: [expect.objectContaining({ key: 'rest' }), expect.objectContaining({ key: 'skip' })], rest: [] });
  });
});

describe('shortBlocker', () => {
  it('cuts a blocker sentence to the few words that fit under an orb', () => {
    expect(shortBlocker('Research Gunpowder first')).toBe('Needs Gunpowder');
    expect(shortBlocker('Needs 80 Gold (20 on hand)')).toBe('Needs 80 Gold');
    expect(shortBlocker('No Iron to spare after your queued orders.')).toBe('No spare Iron');
    expect(shortBlocker('Units upgrade only in your territory')).toBe('Not in your territory');
    expect(shortBlocker('Units upgrade only in your own cities')).toBe('Not in a city'); // the core's words too
    expect(shortBlocker("Needs 1 Coal: 4 Coal from Byzantium isn't arriving because the road is blocked.")).toBe('Coal not arriving');
    expect(shortBlocker('Something else entirely.')).toBe('Not now');
  });
});

describe('pillageGain', () => {
  it('says what pillaging pays in the fewest words', () => {
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', gold: 30 } })).toBe('+30 Gold');
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', food: { city: 1, food: 8 } } as never })).toBe('+8 Food');
    expect(pillageGain({ hp: 70, pillage: { improvement: 'Farm', heal: 50 } })).toBe('+30 health');
    expect(pillageGain({ hp: 100, pillage: { improvement: 'Farm', heal: 50 } })).toBeUndefined();
    expect(pillageGain({ hp: 100, pillage: null })).toBeUndefined();
  });
});

describe('unitOrbs', () => {
  // Only what the orbs read of the unit card's model.
  const card = (extra: Record<string, unknown> = {}) => ({ mine: true, over: false, locked: false, doomed: false, campaignCity: null, campaignName: null, pending: undefined,
    orders: [], lead: null, peekSlot: null, canShoot: false, upgrade: null, siegeBlocked: null, canFound: false, healOffered: true, healBlocked: null, exploring: false,
    standing: null, joinCampaign: null, canFortify: true, released: false, veteran: undefined, retiring: false, ...extra }) as never;
  const unit = { id: 1, kind: 'Spearman', pos: { q: 0, r: 0 }, ranged: 0, military: true, hp: 55, pillage: { improvement: 'Farm', heal: 0, gold: 30 },
    siege_offer: { price: { total: 40, lines: [] }, blocker: null } } as unknown as UnitView;
  const view = { me: 0, cities: [], economy: {} } as unknown as PlayerView;

  it('ranks the idle orders above the situational ones, so a busy tray keeps Fortify and Skip turn', () => {
    const all = unitOrbs(card({ joinCampaign: { label: 'Campaign on Sardis', city: 'Sardis', tip: '', run: () => {} } }), unit, view);
    expect(all.find((o) => o.key === 'siege')?.sub).toBe('40 Gold');
    expect(all.find((o) => o.key === 'campaign')).toMatchObject({ label: 'Join', sub: 'Sardis' });
    const { shown, rest } = splitOrbs(all);
    expect(shown.map((o) => o.key)).toEqual(['siege', 'heal', 'rest', 'skip']);
    expect(rest.map((o) => o.key)).toEqual(['pillage', 'explore', 'campaign']);
  });

  it('offers Remove Siege in your own territory only', () => {
    const sieged = { ...unit, owner: 0, pillage: null, siege: true, siege_offer: null } as unknown as UnitView;
    const on = (owner: number | null) => ({ ...view, width: 1, height: 1, tiles: [{ owner }] }) as unknown as PlayerView;
    expect(unitOrbs(card(), sieged, on(0)).find((o) => o.key === 'removeSiege')).toMatchObject({ label: 'Remove Siege', sub: 'Frees 1 Iron' });
    expect(unitOrbs(card(), sieged, on(null)).some((o) => o.key === 'removeSiege')).toBe(false);
  });

  it('keeps Fortify beside Found city for a Roman melee unit, and gives a Settler no idle orb but Skip turn (#2431)', () => {
    const founder = card({ canFound: true, foundLabel: 'Found city', foundBlocked: 'Needs a promotion.' });
    const soldier = { ...unit, pillage: null, siege_offer: null } as unknown as UnitView;
    const shown = (c: typeof founder) => splitOrbs(unitOrbs(c, soldier, view)).shown.map((o) => o.label);
    expect(shown(card({ canFound: true, foundLabel: 'Found city', foundBlocked: null, healOffered: false }))).toEqual(['Found city', 'Explore', 'Fortify', 'Skip turn']);
    // Blocked, it comes after every order the soldier can do now.
    expect(shown(founder)).toEqual(['Heal', 'Explore', 'Fortify', 'Skip turn']);
    const settler = { ...soldier, kind: 'Settler', military: false } as unknown as UnitView;
    expect(unitOrbs(founder, settler, view).map((o) => o.key)).not.toContain('rest');
  });

  it("offers a campaign member Leave campaign, without repeating the city the status line names", () => {
    const o = unitOrbs(card({ campaignCity: 7, campaignName: 'Sardis' }), unit, view).find((o) => o.key === 'campaign');
    expect(o).toMatchObject({ label: 'Leave campaign' });
    expect(o?.sub).toBeUndefined();
  });

  it('fills no orb once an online connection is over, and keeps each in its place: a waiting promotion, a Colonia, a last shot', () => {
    const veteran = { ...unit, pillage: null, siege_offer: null } as unknown as UnitView;
    for (const [key, extra] of [
      ['promote', { lead: 'promote' }],
      ['promote', { lead: 'promote', campaignCity: 7, campaignName: 'Sardis' }],
      ['found', { lead: 'found', canFound: true, foundLabel: 'Found Colonia', foundBlocked: null }],
      ['ranged', { doomed: true, lastShot: true }],
      ['upgrade', { doomed: true, upgradeSavesIt: true, upgrade: { blocker: null } }],
    ] as const) {
      const live = unitOrbs(card(extra), veteran, view), over = unitOrbs(card({ ...extra, quiet: true }), veteran, view);
      expect(live.filter((o) => o.primary).map((o) => o.key)).toEqual([key]);
      expect(over.filter((o) => o.primary)).toEqual([]);
      expect(over.map((o) => o.key)).toEqual(live.map((o) => o.key));
    }
  });
});
