// Which negotiating table is open: the desktop's one screen for every deal, offer, call to arms and declaration of War.
import { queueDiplomacy } from '../diplomacy';
import { useCelebration } from '../celebrate/MomentLane';
import { settlementFront, warFront } from '../limitedWars';
import { useGame } from '../store';
import { usePeaceOffer } from '../usePeaceOffer';
import { warAction } from '../warPlate';
import { DealTable } from './DealTable';
import { PeaceTable } from './PeaceTable';
import { CallTable, WarPlate } from './WarTables';

/** The turn story owns the screen first; each pending Peace offer then opens once for this seat via shared `usePeaceOffer`.
 * The phone shell has its own plates (mobile/pages/race/), so this mounts only on the desktop layouts. */
export function PeaceTalks() {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const story = useCelebration();
  const { screen, closeManual, closeAutomatic } = usePeaceOffer(story.holding || !!story.active);

  if (!view || screen.kind === 'idle') return null;
  if (screen.kind === 'call') return <CallTable key={`${seat}:${screen.call.id}`} view={view} call={screen.call} close={closeManual} />;
  if (screen.kind === 'war') {
    return <WarPlate view={view} team={screen.team} onClose={closeManual} onConfirm={() => {
      const action = warAction(view, screen.team);
      if (!action || action.blocked_reason) return;
      useGame.getState().editOrders((current) => queueDiplomacy(current, action.order, view));
      closeManual();
    }} />;
  }
  if (screen.kind === 'deal') {
    const { team, offer, initialKind: kind, initialGold: gold, initialGpt: gpt, initialFood: food, initialResources: resources } = screen;
    const key = `${seat}:${team}:${offer?.id ?? ''}:${kind ?? ''}:${gold ?? 0}:${gpt ?? 0}:${food ?? 0}:${JSON.stringify(resources ?? [])}`;
    // Limited wars: while a city is occupied, or when you ask for one, Peace is about cities.
    const front = settlementFront(view, team, offer) ?? (screen.cities ? warFront(view, team) : undefined);
    // An offer that arrives while you ask for a city keeps your draft: sending it answers that offer.
    if (front) return <PeaceTable key={screen.cities ? `${seat}:${team}:cities` : key} view={view} front={front} offer={offer} asking={screen.cities} ask={screen.ask} close={closeManual} />;
    // With an offer of theirs open, a deal is an answer to it: any other terms replace it.
    return <DealTable key={key} view={view} team={team} offer={offer} asked={!offer || gold !== undefined ? { kind, gold, gpt, food, resources } : undefined} close={closeManual} />;
  }
  const { proposal: offer, source } = screen, manual = source === 'manual', close = manual ? closeManual : closeAutomatic;
  const front = settlementFront(view, offer.from === view.team ? offer.to : offer.from, offer), key = `${seat}:${offer.id}`;
  return front ? <PeaceTable key={key} view={view} front={front} offer={offer} chain={manual} close={close} />
    : <DealTable key={key} view={view} offer={offer} chain={manual} close={close} />;
}
