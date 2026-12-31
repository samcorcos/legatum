import type { KeyboardEvent, MouseEvent } from 'react';
import type { SupplyKind } from '../types';
import { Amounts } from './Amounts';

/** Open the top-bar chip of the material a refusal is short of. */
export function openResourceChip(resource: SupplyKind) {
  const key = resource.toLowerCase();
  const chip = document.querySelector<HTMLElement>(`.topbar .supply-${key}, .d-strip .supply-${key}`);
  // On a narrow touch screen the chips are rows of one list (`SupplyChips`).
  const list = document.querySelector<HTMLElement>('.materials-button');
  if (list?.getClientRects().length) {
    list.click();
    requestAnimationFrame(() => {
      const row = document.querySelector<HTMLDetailsElement>(`.materials-list [data-material="${resource}"]`);
      if (!row) return;
      row.open = true;
      row.scrollIntoView({ block: 'nearest' });
      row.querySelector('summary')?.focus();
    });
    return;
  }
  chip?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  chip?.focus();
  chip?.click();
}

/** A refusal's material leads to its stockpile chip. `inButton` keeps build cards valid HTML. */
export function ResourceReason({ text, resource, inButton = false }: { text: string; resource: SupplyKind; inButton?: boolean }) {
  // "Needs 10 Steel": the whole amount is the link, so the material keeps its icon.
  const at = new RegExp(`(?:\\d+ )?\\b${resource}\\b`).exec(text);
  if (!at) return <Amounts text={text} />;
  const open = (event: MouseEvent) => { event.stopPropagation(); openResourceChip(resource); };
  const word = inButton
    ? <span className="resource-reason-link" onClick={open}><Amounts text={at[0]} /></span>
    : <span role="button" tabIndex={0} className="resource-reason-link" onClick={open}
        onKeyDown={(event: KeyboardEvent) => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); event.stopPropagation(); openResourceChip(resource); } }}
        aria-label={`Open ${resource} stockpile`}><Amounts text={at[0]} /></span>;
  return <><Amounts text={text.slice(0, at.index)} />{word}<Amounts text={text.slice(at.index + at[0].length)} /></>;
}
