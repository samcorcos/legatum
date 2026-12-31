import { useGame } from '../store';
import { warFront, wearyWarning } from '../limitedWars';
import { Icon } from './bits';
import './siege.css';

/** Your weariness of a War passed 50, 100 or 150 this turn (#4606): what it costs, why, and the way to Peace. */
export function WearyAlerts() {
  const view = useGame((s) => s.views?.[s.seat]);
  const events = useGame((s) => s.report?.events[s.seat]);
  if (!view || view.finished) return null;
  // A War that ended the same turn has no front left, so nothing to warn about.
  const fronts = (events ?? []).flatMap((e) => (e.type === 'WarWearied' && e.team === view.team ? warFront(view, e.enemy) ?? [] : []));
  if (!fronts.length) return null;
  return <div className="siege-alerts" role="region" aria-label="War weariness" data-testid="weary-alert">
    {fronts.map((front) => {
      const { title, cost, why, advice } = wearyWarning(view, front);
      return <section key={front.enemy} className="siege-card approach last-city">
        <header className="siege-head">
          <span className="siege-mark" aria-hidden="true"><Icon name="ui-alert" size={20} /></span>
          <h4 className="siege-title">{title}</h4>
        </header>
        {cost && <span className="siege-forecast">{cost}</span>}
        <span className="siege-who">{why}</span>
        <div className="siege-foot">
          <span className="siege-who">{advice}</span>
          <button className="btn siege-go" onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: front.enemy, kind: 'Peace' } })}>Peace talks</button>
        </div>
      </section>;
    })}
  </div>;
}
