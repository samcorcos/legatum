import { itemIcon } from '../data';
import { itemArtUrl } from '../unlockArt';
import { unitCardUrl, unitMidUrl, unitThumbUrl } from '../unitArt';
import type { Faction, ProductionItem } from '../types';
import { Icon } from './index';
import { YIELD_COLORS } from '../theme';

/**
 * A production item's picture: its painted miniature (a unit's figure, a building's or improvement's
 * tabletop miniature, a project's scene, `unlockArt.ts`), else the engraved icon while a piece is unpainted.
 * The size is the icon's; the miniature is drawn a little larger so it reads. Past 30 (a build row's picture) a unit shows
 * its whole figure, not the crop made for small slots, with the 128 px file on dense screens.
 */
export function ItemArt({ item, faction, size = 20 }: { item: ProductionItem; faction?: Faction; size?: number }) {
  const whole = size > 30;
  const at = (px: 64 | 128) => item.kind === 'Unit' ? (px === 128 ? unitMidUrl : unitThumbUrl)(item.unit, faction) ?? itemArtUrl(item, faction, px) : itemArtUrl(item, faction, px);
  const small = whole ? at(64) : null, dense = whole ? at(128) : null;
  const art = whole ? small : item.kind === 'Unit' ? unitCardUrl(item.unit, faction) ?? itemArtUrl(item, faction, 64) : itemArtUrl(item, faction, 64);
  // An unpainted project: its yield's icon, in the yield's ink and at the miniature's footprint, so the card doesn't look empty.
  if (!art && item.kind === 'Project') {
    const k = item.project === 'Grow' || item.project === 'Food' ? 'food' : item.project === 'Gold' ? 'gold' : 'science';
    return <Icon name={itemIcon(item, faction)} size={size + 6} color={YIELD_COLORS[k]} className="item-art-project" />;
  }
  if (!art) return <Icon name={itemIcon(item, faction)} size={size} />;
  return <img className="item-art" data-art={item.kind.toLowerCase()} src={art} srcSet={dense && dense !== art ? `${art} 1x, ${dense} 2x` : undefined} alt="" width={size + 10} height={size + 10} draggable={false} />;
}
