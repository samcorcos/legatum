/** The first refusal or warning above the build list, in display order. */
export function firstProductionWarning(scroller: HTMLElement): HTMLElement | null {
  return scroller.querySelector<HTMLElement>('.production-refused, .production-warning');
}

/** Bring an idle city's production choices into view when fewer than three whole cards fit. */
export function revealIdleProductionPicker(scroller: HTMLElement, minVisibleCards = 3): boolean {
  const title = scroller.querySelector<HTMLElement>('.cp-choose-title');
  const cards = [...scroller.querySelectorAll<HTMLElement>('.production-choice')];
  if (!title || cards.length === 0) return false;

  const panel = scroller.getBoundingClientRect();
  const head = scroller.querySelector<HTMLElement>('.cp-head');
  const edge = head?.getBoundingClientRect().bottom ?? panel.top;
  const visible = cards.filter((card) => {
    const box = card.getBoundingClientRect();
    return box.top >= edge && box.bottom <= panel.bottom;
  }).length;
  if (visible >= minVisibleCards) return false;

  // Keep the empty-queue line whole when present; the heading and cards follow it directly.
  const queueLine = scroller.querySelector<HTMLElement>('.production-queue');
  let delta = queueLine
    ? queueLine.getBoundingClientRect().bottom - edge
    : title.getBoundingClientRect().top - edge - 8;
  // A damaged city's healing line (or why it is not healing) sits under the head: never scroll it away on open.
  const healing = scroller.querySelector<HTMLElement>('.cp-healing-wrap');
  if (healing) delta = Math.min(delta, healing.getBoundingClientRect().top - edge);
  // Nor the warning that an empty city at 0 health loses population to every hit (rules 141).
  const exposed = scroller.querySelector<HTMLElement>('.cp-exposed');
  if (exposed) delta = Math.min(delta, exposed.getBoundingClientRect().top - edge);
  // Keep the reason for a refused purchase or a production warning above the choices.
  const warning = firstProductionWarning(scroller);
  if (warning) delta = Math.min(delta, warning.getBoundingClientRect().top - edge);
  const defense = scroller.querySelector<HTMLElement>('[data-wall-recommendation]');
  if (defense) delta = Math.min(delta, defense.getBoundingClientRect().top - edge);
  if (Math.abs(delta) < 1) return false;
  scroller.scrollTop += delta;
  return true;
}

/**
 * Scroll up just enough that `el` starts below the sticky head (which carries the yields, so it is tall at
 * 1000x600): a production warning that appears above the build list must never be cut in half under it.
 */
export function revealBelowStickyHead(scroller: HTMLElement, el: HTMLElement | null): boolean {
  if (!el) return false;
  const head = scroller.querySelector<HTMLElement>('.cp-head');
  const edge = head?.getBoundingClientRect().bottom ?? scroller.getBoundingClientRect().top;
  const delta = el.getBoundingClientRect().top - edge;
  if (delta >= 0) return false;
  scroller.scrollTop += delta;
  return true;
}

/** The city panel's card for the build the player asked to see: the exact item, else a free tile for its improvement or wonder. */
export function productionCard(value?: string): HTMLElement | null {
  if (!value) return null;
  const cards = [...document.querySelectorAll<HTMLElement>('.city-panel .production-choice')];
  const exact = cards.find((e) => e.dataset.item === value || e.dataset.stackItems?.split(' ').includes(value));
  if (exact) return exact;
  const available = cards.filter((e) => !e.dataset.unavailable);
  if (value.startsWith('i:')) {
    const kind = value.split(':')[1];
    if (kind) return available.find((e) => e.dataset.terrainPlace === kind) ?? available.find((e) => e.dataset.item?.startsWith(`i:${kind}:`)) ?? null;
  }
  if (value.startsWith('w:')) {
    const building = value.split(':')[1];
    if (building) return available.find((e) => e.dataset.item?.startsWith(`w:${building}:`)) ?? null;
  }
  return null;
}

// Show the row once, without focusing Build (Return would then place an order).
export function revealUnlockedItem(key: string): void {
  const row = productionCard(key);
  const panel = row?.closest<HTMLElement>('.city-panel');
  if (!row || !panel) return;
  const older = row.closest<HTMLDetailsElement>('details.unit-line');
  if (older) older.open = true;
  // The panel's frame clips the bottom of the row inside its outer bounds.
  const bottom = panel.getBoundingClientRect().top + panel.clientTop + panel.clientHeight;
  const below = row.getBoundingClientRect().bottom - bottom;
  if (below > 0) panel.scrollTop += Math.ceil(below);
  revealBelowStickyHead(panel, row);
}
