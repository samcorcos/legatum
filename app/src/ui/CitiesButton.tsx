import { useEmpire } from '../map/empire';
import { toggleCities, useEmpirePanel } from '../map/empirePanelShown';
import { isReadOnlyObserver, useGame } from '../store';
import { Icon } from './bits';

/** The top bar's entry: opens the Cities section, or closes it. The shortcut is C, for someone who plays. */
export function CitiesButton() {
  const empire = useEmpire((s) => s.empire), open = useEmpirePanel((s) => (s.beside || empire) && s.section === 'Cities'), watching = useGame(isReadOnlyObserver);
  return (
    <button className="tb-nav tb-nav-cities" data-testid="cities-button" aria-expanded={open} aria-keyshortcuts={watching ? undefined : 'C'} aria-label="Cities"
      title={watching ? 'This empire’s cities and army' : 'Your cities and army (C)'} onClick={toggleCities}>
      <Icon name="city" size={15} /><span className="tb-label">Cities</span>
    </button>
  );
}
