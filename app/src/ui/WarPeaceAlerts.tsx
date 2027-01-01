// The two turning points of a War, in This Turn: one you declared this turn, and one you can now end on your terms (#5029).
import { cancelWar } from '../cancelWar';
import { warDeclaration } from '../diplomacy';
import { declaredWarTeams, empireTitle, nameIfMet } from '../empires';
import { canImpose } from '../limitedWars';
import { pluralName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { acceptedOrders } from '../orders';
import { coalitionTarget } from '../rivalWin';
import { useGame } from '../store';
import type { Order, OrderError, PlayerView, TeamId } from '../types';
import { Icon } from './bits';
import './siege.css';
import './tradeAlerts.css';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [], NO_TEAMS: TeamId[] = [];

/** Each War your orders declare, with its Cancel, for as long as it can be cancelled. An open city of theirs has its own, and so
 *  does the coalition card for the rival it names (`CoalitionStrip`). */
export function QueuedWars({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const open = useGame((s) => (s.selection?.kind === 'city' ? s.selection.id : null)), owner = view.cities.find((c) => c.id === open)?.owner;
  const here = view.players.find((p) => p.id === owner)?.team;
  const rival = view.continued_after_victory ? undefined : coalitionTarget(view)?.team;
  const teams = view.finished ? [] : declaredWarTeams(orders, errors).filter((team) => team !== here && team !== rival);
  if (!teams.length) return null;
  return <div className="trade-alerts war-queued" role="region" aria-label="War declared this turn" data-testid="war-queued">
    {teams.map((team) => {
      const war = warDeclaration(view, team), now = 'action' in war && war.action.effective_turn === view.turn;
      return <section key={team} className="trade-alert">
        <h4>War on {withThe(nameIfMet(view, team))} starts {now ? 'this' : 'next'} turn</h4>
        <button type="button" className="btn" onClick={() => cancelWar(team)}>Cancel War</button>
      </section>;
    })}
  </div>;
}

/** The last free city of an enemy fell this turn. Shown that turn only, so a player can leave it. */
export function ImposeAlerts({ view }: { view: PlayerView }) {
  const fell = useGame((s) => s.imposable[s.seat]) ?? NO_TEAMS, orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  // A Peace the game refuses settles nothing.
  const settled = (team: TeamId) => [...acceptedOrders(orders, errors), ...(view.diplomacy.queued ?? []).map((q) => q.order)].some((o) => o.type === 'ProposeSettlement' && o.to === team);
  const teams = view.finished ? [] : fell.filter((team) => canImpose(view, team) && !settled(team));
  if (!teams.length) return null;
  return <div className="siege-alerts" role="region" aria-label="Peace on your terms" data-testid="impose-alert">
    {teams.map((team) => {
      const name = empireTitle(view, team);
      return <section key={team} className="siege-card last-city settle">
        <header className="siege-head">
          <span className="siege-mark" aria-hidden="true"><Icon name="ui-check" size={16} /></span>
          <h4 className="siege-title">{upperFirst(withThe(name))} {pluralName(name) ? 'have' : 'has'} no free city left</h4>
        </header>
        <span className="siege-who">You can end the War on your terms. They can’t refuse.</span>
        <div className="siege-foot">
          <button className="btn siege-go" onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind: 'Peace' } })}>Impose Peace…</button>
        </div>
      </section>;
    })}
  </div>;
}
