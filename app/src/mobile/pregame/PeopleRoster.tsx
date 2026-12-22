// The people picker on a phone (docs/design/phone-native/02-spec.md, section 14; decision 2026-12/18): a roster grid
// of every people (portrait, name, three-word identity) that opens a people card. Random comes first, then the starter
// peoples, then the paid ones. Going back from a card returns to the grid at the same scroll position.
import { useLayoutEffect, useRef, useState } from 'react';
import { FACTIONS, FACTION_INFO } from '../../data';
import { touchHaptic } from '../../feel/haptics';
import { FACTION_SHEETS } from '../../factionSheets';
import { leaderPortraitUrl } from '../../brand/ornaments';
import type { FactionChoice } from '../../lobby';
import type { Faction } from '../../types';
import { Icon } from '../../ui/index';
import { Page, Portrait } from '../kit/Page';
import { FactionPager, type PagerSeat } from './FactionPager';
import './pregame.css';

const STARTER_FACTIONS: Faction[] = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'starter');
const PAID_FACTIONS: Faction[] = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'paid');
/** Roster order: Random first, then starter peoples, then paid peoples. */
export const ROSTER_CHOICES: FactionChoice[] = ['Random', ...STARTER_FACTIONS, ...PAID_FACTIONS];

const nameOf = (f: FactionChoice) => f === 'Random' ? 'Random people' : FACTION_INFO[f].name;
const identityOf = (f: FactionChoice) => f === 'Random' ? 'Decided by the map seed' : FACTION_SHEETS[f].identity;

export function PeopleRoster({ value, seat, onPick, onClose }: { value: FactionChoice; seat: PagerSeat; onPick: (f: FactionChoice) => void; onClose: () => void }) {
  const [viewing, setViewing] = useState<FactionChoice | null>(null);
  const scrollTop = useRef(0);
  const pageRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (viewing !== null) return;
    const body = pageRef.current?.querySelector<HTMLElement>('.m-page-body');
    if (body) body.scrollTop = scrollTop.current;
  }, [viewing]);

  const openCard = (f: FactionChoice) => {
    const body = pageRef.current?.querySelector<HTMLElement>('.m-page-body');
    if (body) scrollTop.current = body.scrollTop;
    touchHaptic('select');
    setViewing(f);
  };

  if (viewing !== null) {
    return <FactionPager value={viewing} choices={ROSTER_CHOICES} seat={seat} onPick={onPick} onClose={() => setViewing(null)} />;
  }

  return (
    <div ref={pageRef} className="m-roster-wrap">
      <Page title={seat.title} onBack={onClose} className="m-roster" testid="people-roster">
        <ul className="m-roster-grid" data-testid="roster-grid">
          {ROSTER_CHOICES.map((c) => {
            const selected = c === value;
            const locked = c !== 'Random' && seat.locked?.(c) === true;
            const beta = c !== 'Random' && FACTION_SHEETS[c].beta === true;
            return (
              <li key={c}>
                <button
                  type="button"
                  className={`m-person${selected ? ' on' : ''}${locked ? ' locked' : ''}`}
                  aria-current={selected ? 'true' : undefined}
                  data-testid="roster-tile"
                  data-faction={c}
                  onClick={() => openCard(c)}
                >
                  <span className="m-tile-art">
                    <Portrait
                      url={c === 'Random' ? null : leaderPortraitUrl(c, true)}
                      large={c === 'Random' ? null : leaderPortraitUrl(c)}
                      size={56}
                      className="m-tile-portrait"
                    />
                    {selected && <span className="m-tile-check" aria-hidden="true"><Icon name="ui-check" size={12} /></span>}
                    {locked && !selected && <span className="m-tile-lock" aria-hidden="true"><Icon name="mark-lock" size={12} /></span>}
                  </span>
                  <span className="m-tile-name">{nameOf(c)}</span>
                  <span className="m-tile-id">{identityOf(c)}</span>
                  {locked && <span className="m-tile-meta"><Icon name="mark-lock" size={11} />Paid</span>}
                  {!locked && beta && <span className="m-tile-meta">Beta</span>}
                </button>
              </li>
            );
          })}
        </ul>
      </Page>
    </div>
  );
}
