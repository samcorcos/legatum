import { expect, it, vi } from 'vitest';
import { decodeOrders } from './orderDecoding';

it('loads retired order kinds and drops unknown server orders with a warning', () => {
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  expect(decodeOrders(JSON.parse('[{"type":"HealUnit","unit":3},{"type":"HoldUnit","unit":4},{"type":"FutureOrder","unit":5}]')))
    .toEqual([{ type: 'SleepUnit', unit: 3 }, { type: 'SleepUnit', unit: 4 }]);
  expect(warn).toHaveBeenCalledWith('Dropped unknown order kind: FutureOrder');
  warn.mockRestore();
});

it('keeps a city automation setting from a saved pending turn', () => {
  expect(decodeOrders([{ type: 'SetCityAutomation', city: 4, focus: 'Science' }]))
    .toEqual([{ type: 'SetCityAutomation', city: 4, focus: 'Science' }]);
});

it('keeps a Gold gift, so an online gift reaches the host', () => {
  expect(decodeOrders([{ type: 'GiveGold', to: 1, amount: 120 }])).toEqual([{ type: 'GiveGold', to: 1, amount: 120 }]);
});

it('keeps a Raze order, so a guest who reconnects still sees the city it ordered razed', () => {
  expect(decodeOrders([{ type: 'Raze', city: 7 }])).toEqual([{ type: 'Raze', city: 7 }]);
});

it('keeps aircraft repairs and province orders together on reconnect', () => {
  const orders = [
    { type: 'SetProvinceFocus', province: 0, focus: 'Industry' },
    { type: 'JoinProvince', city: 4 },
    { type: 'RunByHand', city: 4 },
    { type: 'RunByHand', city: null },
    { type: 'AirHeal', plane: 901 },
    { type: 'DeclineForge', city: 5 },
  ];
  expect(decodeOrders(orders)).toEqual(orders);
});

it('restores campaign edits in order on reconnect and excludes host reports', () => {
  const orders = [
    { type: 'SetCampaign', city: 7, members: [3, 5] },
    { type: 'SetCampaign', city: 7, members: [5] },
    { type: 'SetCampaign', city: 7, members: [] },
  ];
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  expect(decodeOrders([...orders, { type: 'CampaignReport', groups: [] }])).toEqual(orders);
  expect(warn).toHaveBeenCalledWith('Dropped unknown order kind: CampaignReport');
  warn.mockRestore();
});
