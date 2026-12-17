// The map-placement steps the advisor adds after "Build X": a world wonder always goes on a tile, and on the phone shell
// a terrain improvement with several free tiles opens the same tile aim (mobile/trays/useCityOrders.ts). The marked
// tile is the advised one; once the phone previews it, the last step is the aim tray's button (buyConfirm), named as
// the tray names it. Desktop places improvements from the city panel's list, so it gets no tile step. No JSX.
import { hexEq } from '../hex';
import { improvementSites, isTerrainImprovement } from '../improvements';
import type { CityView, Order, ProductionItem } from '../types';
import type { AdvisorContext, AdvisorStep } from './advisorModel';

/** Whether the build in hand is this item for this city. */
export function placingMatchesItem(place: AdvisorContext['placingBuild'], cityId: number, item: ProductionItem | undefined): boolean {
  if (!place || !item || place.city !== cityId) return false;
  if (item.kind === 'Wonder') return place.building === item.building;
  if (item.kind === 'Improvement') return !!place.improvement && place.improvement === item.improvement;
  return false;
}

/** Whether giving this build opens a tile aim: a wonder anywhere; a terrain improvement on the phone shell with more than one free tile. */
export function buildNeedsTile(ctx: Pick<AdvisorContext, 'shell'>, city: CityView, item: ProductionItem | undefined, orders: readonly Order[]): boolean {
  if (item?.kind === 'Wonder') return true;
  if (item?.kind !== 'Improvement' || !ctx.shell) return false;
  const opt = city.detail?.options.find((o) => o.item.kind === 'Improvement' && o.item.improvement === item.improvement && hexEq(o.item.tile, item.tile));
  return !!opt && isTerrainImprovement(opt) && improvementSites(city, orders, item.improvement).length > 1;
}

/**
 * The steps after "Build X" for a build placed on a tile, and where they stand: `placing` once its aim is open,
 * `previewed` once the advised tile is previewed (the step after that is the aim tray's button).
 */
export function aimSteps(ctx: Pick<AdvisorContext, 'shell' | 'touch' | 'placingBuild' | 'placePreview'>, city: CityView, item: ProductionItem | undefined, orders: readonly Order[]): { steps: AdvisorStep[]; placing: boolean; previewed: boolean } {
  if (!item || (item.kind !== 'Wonder' && item.kind !== 'Improvement') || !buildNeedsTile(ctx, city, item, orders)) return { steps: [], placing: false, previewed: false };
  const placing = placingMatchesItem(ctx.placingBuild, city.id, item);
  const previewed = placing && !!ctx.placePreview && hexEq(ctx.placePreview, item.tile);
  const steps: AdvisorStep[] = [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} the marked tile.`, target: { kind: 'tile', hex: item.tile } }];
  if (previewed) {
    const intent = ctx.placingBuild!.intent;
    steps.push({ instruction: `${ctx.touch ? 'Tap' : 'Click'} ${intent === 'queue' ? 'Queue' : intent === 'buy' ? 'Buy' : 'Build'}.`, target: { kind: 'control', name: 'buyConfirm' } });
  }
  return { steps, placing, previewed };
}
