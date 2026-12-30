import type { Breakdown } from '../types';
import { BreakdownTable } from './index';

/** What makes up a city's strength, for the city panel and the Cities overview (`combat.ts::cityStrengthParts`). */
export function CityStrengthTip({ parts }: { parts: Breakdown }) {
  return <>
    <BreakdownTable b={parts} title="City strength" />
    <p>A city’s strength grows with its owner’s era.</p>
  </>;
}
