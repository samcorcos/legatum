// One icon by name for report lines and medallions: the plain icons plus the reward emblems (`emblem-*`), the treaty
// glyphs (`treaty-*`), an era's numeral seal and a natural wonder's painting. Shared by the desktop medallion
// (ringMedallion.tsx) and the phone shell's rows, which style the `rm-*` parts themselves.
import { emblemUrl } from '../celebrate/RewardEmblem';
import type { Emblem } from '../celebrate/moments';
import { Star } from '../brand/ornaments';
import type { Wonder } from '../types';
import { wonderArt } from '../wonders';
import { Icon, MaskIcon } from './bits';

/** An icon by name, including the reward emblems (`emblem-*`) and treaty glyphs (`treaty-*`) the plain Icon lacks. */
export function Glyph({ name, size, color }: { name: string; size: number; color?: string }) {
  // An era's numeral seal ("era-numeral:III") and a natural wonder's own painting ("wonder:MountFuji"), for the report lines.
  if (name.startsWith('era-numeral:')) return <span className="rm-numeral" style={{ fontSize: Math.round(size * 0.78) }}>{name.slice(12)}</span>;
  if (name.startsWith('wonder:')) return <img className="rm-wonder" src={wonderArt(name.slice(7) as Wonder, 'b', 128)} alt="" width={size} height={size} />;
  if (name.startsWith('treaty-')) return <Star size={size * 0.8} className="rm-star" />;
  if (name.startsWith('emblem-')) {
    const url = emblemUrl(name.slice(7) as Emblem);
    return url ? <MaskIcon url={url} size={size} color={color} className="icon" /> : null;
  }
  return <Icon name={name} size={size} color={color} />;
}

