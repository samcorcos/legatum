// The three things you can do to a mission: begin or move it, stop it, and take back this turn's order. Each is one
// order (free, any number a turn) with its line and Undo over the map, whichever screen gave it.
import { answerDecision } from '../notice';
import { feel } from '../feel';
import { useGame } from '../store';
import type { CityId } from '../types';
import { withMission, withoutMission, type MissionNode } from './model';

export function beginMission(node: MissionNode, city: CityId, cityName: string): boolean {
  // Choosing the city it is already in takes back a Move.
  if (node.state === 'active' && node.view?.city === city) { cancelMission(node); return true; }
  const done = answerDecision(`${node.text.name} ${node.state === 'active' ? 'moves to' : 'begins in'} ${cityName}`, (orders) => withMission(orders, node, city));
  if (done) feel.queue();
  return done;
}
export function stopMission(node: MissionNode): void {
  if (answerDecision(`${node.text.name} stops at turn end`, (orders) => withMission(orders, node, null))) feel.queue();
}
export function cancelMission(node: MissionNode): void {
  useGame.getState().editOrders((orders) => withoutMission(orders, node));
  feel.select();
}
