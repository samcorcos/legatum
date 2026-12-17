type Box = Pick<DOMRect, 'left' | 'right' | 'top' | 'bottom'>;

/** Space kept between the leader ribbon and a card moved under it. */
const GAP = 8;

/**
 * How far the moment lane moves down so its card clears the leader ribbon: 0 unless the card, at the lane's own
 * top, would cover part of the ribbon (an 8-empire ribbon reaches over the lane at 1000 px, #2167).
 * `applied` is the drop already in the card's measured position.
 */
export function laneDrop(card: Box, ribbon: Box, applied = 0): number {
  const top = card.top - applied, bottom = card.bottom - applied;
  const overlaps = card.left < ribbon.right && card.right > ribbon.left && top < ribbon.bottom && bottom > ribbon.top;
  return overlaps ? Math.max(0, Math.ceil(ribbon.bottom + GAP - top)) : 0;
}
