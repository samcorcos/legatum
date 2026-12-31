import { resourceArtUrl } from '../icons';
import type { SupplyKind } from '../types';
import { slugUrl } from '../unlockArt';
import './TradeIcon.css';

/** The same painted goods in the comparison and on both sides of the deal table. */
export function TradeIcon({ item, size = 32 }: { item: SupplyKind | 'Food' | 'Gold'; size?: number }) {
  const yieldItem = item === 'Gold' || item === 'Food';
  const src = yieldItem ? slugUrl(item === 'Gold' ? 'project-gold' : 'project-food', 128) : resourceArtUrl(item, 128);
  return src ? <img className={`trade-icon${yieldItem ? ' trade-yield' : ''}`} src={src} width={size} height={size} alt="" draggable={false} /> : null;
}
