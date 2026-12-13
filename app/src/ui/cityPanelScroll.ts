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
  // Nor the red production warning ("No economic build is available"): it is the reason for the choice.
  const warning = scroller.querySelector<HTMLElement>('.production-warning');
  if (warning) delta = Math.min(delta, warning.getBoundingClientRect().top - edge);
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

/**
 * A phone's city sheet (one scroller for the whole panel): an idle city opens on its choice. The sheet scrolls so the
 * first option's Build button is whole under the head (pinned or not), starting at the "Choose what it builds"
 * heading when that fits too, or else at the latest row between them that still fits, so no row is cut at the top.
 */
export function revealPhoneChoice(sheet: HTMLElement): boolean {
  const title = sheet.querySelector<HTMLElement>('.cp-choose-title');
  const card = sheet.querySelector<HTMLElement>('.prod-picker-row, .production-choice');
  if (!title) return false;
  const head = sheet.querySelector<HTMLElement>('.cp-head');
  const pinned = !!head && getComputedStyle(head).position === 'sticky';
  const edge = pinned ? head!.getBoundingClientRect().bottom : sheet.getBoundingClientRect().top;
  const room = sheet.getBoundingClientRect().bottom - edge;
  // The rows from the heading's block down to the list that holds the first option, each a place the view may start.
  const panel = title.closest<HTMLElement>('.city-panel');
  const rows: HTMLElement[] = [];
  if (panel && card) {
    let row = [...panel.children].find((c) => c.contains(title)) as HTMLElement | undefined;
    while (row && !row.contains(card)) { rows.push(row); row = row.nextElementSibling as HTMLElement | null ?? undefined; }
    if (row) rows.push(row);
  }
  // Prefer three compact choices over the heading on a short screen. Never skip the first one.
  const choices = card?.matches('.prod-picker-row') ? card.closest('.prod-list')?.querySelectorAll('.prod-picker-row') : null;
  const need = (choices?.[2] ?? choices?.[1] ?? card?.firstElementChild ?? card)?.getBoundingClientRect().bottom;
  // An exposed city's warning (rules 141) always leads: the city is one hit from losing people, so that comes before the build.
  const exposed = sheet.querySelector<HTMLElement>('.cp-exposed');
  const start = exposed ?? (need === undefined ? title : rows.find((r) => need - r.getBoundingClientRect().top <= room) ?? card!);
  const delta = start.getBoundingClientRect().top - edge;
  if (Math.abs(delta) < 1) return false;
  sheet.scrollTop += delta;
  return true;
}
