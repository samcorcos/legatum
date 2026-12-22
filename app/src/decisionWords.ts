// How the turn's primary control and its decision chips name a pending decision (the phone's Next plaque, the
// desktop console's chips and turn block).
import { AUTOMATION_NO_CHOICE } from './automation';
import { itemName } from './data';
import type { PendingDecision } from './turnFlow';
import type { PlayerView, UnitKind } from './types';
import { unitCardUrl } from './unitArt';

/** A faction act by its name alone ("Scorched Earth"), for the phone's Next plaque, which has no room for the verb (#2131). */
export function goalShortName(action: Extract<PendingDecision, { kind: 'goal' }>['action']): string {
  switch (action) {
    case 'ScorchedEarth': return 'Scorched Earth';
    case 'Swarm': return 'The New Fire';
    case 'Broadcast': return 'Share the Learning';
    case 'CallTheWild': return 'Raise the Warbands';
    case 'Retire': return 'Retire a veteran';
    case 'Sakoku': return 'Close the country';
    case 'Colonia': return 'Colonia Victrix';
  }
}

/** Two lines for a pending decision: a kicker and the thing itself, named as the map names it. */
export function nextWords(view: PlayerView, d: PendingDecision, alarmLine: string | undefined): { kicker: string; what: string; art?: string | null; icon?: string } {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  switch (d.kind) {
    case 'diplomacy': return { kicker: 'Next', what: view.diplomacy?.calls?.some((c) => c.id === d.id) ? 'Answer call to arms' : 'Answer offer', icon: 'treaty-offer' };
    case 'siege': return { kicker: alarmLine ?? 'City under attack', what: view.cities.find((c) => c.id === d.id)?.name ?? 'Your city', icon: 'ui-alert' };
    case 'treasury': return { kicker: 'Out of Gold', what: 'Gold', icon: 'ui-alert' };
    case 'goal': return { kicker: 'Next', what: d.title, icon: 'vp' };
    case 'unit': case 'air': case 'promotion': {
      const unit = view.units.find((u) => u.id === d.id) ?? view.aircraft?.find((a) => a.id === d.id);
      const name = unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction) : 'Unit';
      return { kicker: d.kind === 'promotion' ? 'Promote' : d.kind === 'unit' && d.issue ? 'Fix order' : 'Next', what: name, art: unit ? unitCardUrl(unit.kind as UnitKind, faction) : null, icon: 'mark-move' };
    }
    case 'city': return { kicker: d.label.includes(AUTOMATION_NO_CHOICE) ? 'Needs a choice' : 'Choose production', what: view.cities.find((c) => c.id === d.id)?.name ?? 'City', icon: 'building-foundry' };
    case 'freeTechs': return { kicker: 'Next', what: 'Free technology', icon: 'milestone-six-techs' };
    case 'research': return { kicker: 'Next', what: 'Research', icon: 'milestone-six-techs' };
    default: return { kicker: 'Next', what: 'Decision' };
  }
}
