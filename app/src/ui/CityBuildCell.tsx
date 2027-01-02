// What a city is building, with its progress: the details of a row in the Cities section (`map/EmpireCities.tsx`).
import { growThenText } from '../cityProgress';
import type { CityRow } from '../citiesOverview';
import { costYield } from '../data';
import { tombCityNote } from '../goalCities';
import { GOVERNOR_BOOST_PERCENT } from '../provinces';
import { isReadOnlyObserver, useGame } from '../store';
import type { Faction } from '../types';
import { Icon } from './bits';
import './cityBuildCell.css';
import { ItemArt } from './ItemArt';
import { Tip } from './Tip';

export function BuildCell({ row, faction, tomb }: { row: CityRow; faction?: Faction; tomb?: boolean }) {
  const watching = useGame(isReadOnlyObserver);
  // Egypt's Royal Tomb work stops every city: the row says so rather than "Idle".
  if (tomb) {
    const finishes = row.build?.turns === 1;
    return <Tip content={tombCityNote(row.growth?.state === 'growing', finishes)}><span className="co-building co-tomb" data-testid="city-tomb"><span className="co-build-top"><Icon name="goal-royal-tomb" size={14} /><span className="co-build-name">Royal Tomb</span></span><span className="co-sub">{row.build ? `${row.build.name}${finishes ? ' · 1 turn' : ' waits'}` : 'Nothing queued'}</span></span></Tip>;
  }
  if (row.occupied) return <span className="co-building" data-testid="city-held"><b>Occupied</b><span className="co-sub">until Peace settles who owns it</span></span>;
  if (row.runsItself && !row.build) {
    return <span className="co-building" data-testid="city-province-wait"><b>{row.colony ? 'Colony' : 'The governor'}</b><span className="co-sub">{row.colony ? 'Automatic development' : 'picks at turn end'}</span></span>;
  }
  if (row.waits) {
    return <span className="co-building" data-testid="city-waits"><span className="co-build-top"><ItemArt item={row.waits.item} faction={faction} size={16} /><span className="co-build-name">{row.waits.name}</span></span><span className={`co-sub${row.waits.stuck ? ' bad' : ''}`}>{row.waits.tag}</span></span>;
  }
  if (row.idle || !row.build) {
    return <span className="co-idle" data-testid="city-idle"><span className="co-idle-mark" aria-hidden="true">!</span><b>Idle</b>{!watching && <span className="co-sub">choose what it builds</span>}</span>;
  }
  const b = row.build;
  const governed = row.governed ? ` · governor, +${GOVERNOR_BOOST_PERCENT}%` : null;
  if (b.rate) {
    // A project never finishes: no fraction, no bar, no "stalled"; the per-turn result stands in. Grow with an item
    // queued after it is the exception: it ends when the city grows, so it says what starts next.
    return (
      <span className="co-building" data-testid="city-build">
        <span className="co-build-top">
          <ItemArt item={b.item} faction={faction} size={16} />
          <span className="co-build-name">{b.name}</span>
          <b className="co-turns">{b.state === 'waiting' ? 'waiting' : b.then ? 'grow once' : 'ongoing'}</b>
          {b.pending && <span className="co-pending">pending</span>}
        </span>
        <span className="co-sub">{b.then ? growThenText(b.rate, b.then) : b.rate}{governed}</span>
      </span>
    );
  }
  const left = b.state === 'waiting' ? 'waiting' : b.turns === null ? 'stalled' : `${b.turns} turn${b.turns === 1 ? '' : 's'}`;
  const f = b.cost > 0 ? Math.max(0, Math.min(1, b.stored / b.cost)) : 0;
  return (
    <span className="co-building" data-testid="city-build">
      <span className="co-build-top">
        <ItemArt item={b.item} faction={faction} size={16} />
        <span className="co-build-name">{b.name}</span>
        <b className="co-turns">{left}</b>
        {b.pending && <span className="co-pending">pending</span>}
      </span>
      <span className="co-bar" role="progressbar" aria-label={`${b.name} progress`} aria-valuemin={0} aria-valuemax={b.cost} aria-valuenow={b.stored}><i style={{ width: `${f * 100}%` }} /></span>
      <span className="co-sub">{b.stored}/{b.cost} {faction ? costYield(faction) : 'Production'}{governed}</span>
    </span>
  );
}
