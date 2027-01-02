// Sections of the Empire view on their own, as its panel draws them for the seat whose turn it is.
import type { ReactNode } from 'react';
import EmpireDiplomacy from '../map/EmpireDiplomacy';
import EmpireTrade from '../map/EmpireTrade';
import { useGame } from '../store';
import type { PlayerView } from '../types';

const ofSeat = (Section: (p: { view: PlayerView }) => ReactNode) => function SectionOfSeat() {
  const view = useGame((s) => s.views?.[s.seat]);
  return view ? <Section view={view} /> : null;
};
export const DiplomacySection = ofSeat(EmpireDiplomacy);
export const TradeSection = ofSeat(EmpireTrade);
