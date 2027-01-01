import type { Order } from './types';

// JSON and WebSocket payloads are untyped.
const ORDER_KINDS = new Set<Order['type']>([
  'DeclareWar', 'BreakTreaty', 'ProposeTreaty', 'ProposeSettlement', 'RespondToProposal', 'WithdrawProposal',
  'SetAutomation', 'SetAutoFire', 'MoveUnit', 'MoveUnitPath', 'SleepUnit', 'SkipUnit', 'FoundCity',
  'DisbandUnit', 'SetProduction', 'SetProductionQueue', 'BuyItem', 'BuyTile',
  'PursueMission', 'SetProvinceFocus', 'JoinProvince', 'RunByHand', 'DeclineForge',
  'SetResearch', 'SetResearchQueue', 'SetResearchGoal', 'SetScienceConversion', 'MarketBuy', 'MarketSell', 'SetSellAbove', 'RangedAttack', 'AirStrike', 'AirHeal', 'AirRecon', 'Rebase', 'UpgradeAircraft',
  'UpgradeUnit', 'UpgradeSiege', 'RemoveSiege', 'PromoteUnit', 'RenameUnit', 'Pillage', 'Raze', 'Action', 'GiveGold', 'BuyCity', 'Coalition',
]);

export function isKnownOrderKind(kind: unknown): kind is Order['type'] {
  return typeof kind === 'string' && ORDER_KINDS.has(kind as Order['type']);
}

/** Decode orders received from storage or a server, before they enter application state. */
export function decodeOrders(value: unknown): Order[] {
  if (!Array.isArray(value)) {
    console.warn('Dropped malformed order list', value);
    return [];
  }
  return value.flatMap((raw): Order[] => {
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
      console.warn('Dropped malformed order', raw);
      return [];
    }
    const order = raw as Record<string, unknown>;
    const type = order.type === 'HealUnit' || order.type === 'HoldUnit' ? 'SleepUnit'
      : order.type === 'WakeUnit' ? 'SkipUnit' : order.type;
    if (!isKnownOrderKind(type)) {
      console.warn(`Dropped unknown order kind: ${String(order.type)}`);
      return [];
    }
    return [{ ...order, type, ...('undo' in order && { undo: decodeOrders(order.undo) }) } as Order];
  });
}
