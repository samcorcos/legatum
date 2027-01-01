// The Trade and Diplomacy sections, loaded when first opened: the pages of the game without the Empire view never fetch them.
import { lazy, Suspense } from 'react';
import type { PlayerView } from '../types';

const Trade = lazy(() => import('./EmpireTrade')), Diplomacy = lazy(() => import('./EmpireDiplomacy'));
export const TradeSection = ({ view }: { view: PlayerView }) => <Suspense fallback={null}><Trade view={view} /></Suspense>;
export const DiplomacySection = ({ view }: { view: PlayerView }) => <Suspense fallback={null}><Diplomacy view={view} /></Suspense>;
