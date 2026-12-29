// The words on a great deed's plate (mobile/sheets/GoalPlate.tsx), as plain data so they are tested without a
// browser: what the action gains, what it costs, and a row per city it touches. Board-game style: each line is the
// short rule with its number; the Guide carries the nuance. The numbers are the desktop confirm's (ui/GoalActions.tsx).
import { forMission } from '../../missions/model';
import { GREAT_DEED, RULES, itemName } from '../../data';
import { empireOfPlayer, unmetPlayer } from '../../empires';
import { retireEntry, retireProgress, wildRows } from '../../goalActions';
import type { GoalDialog } from '../../goalActionModel';
import { isOccupied } from '../../limitedWars';
import { effectiveProduction } from '../../orders';
import type { Order, PlayerView, UnitId } from '../../types';

export interface GoalPlateText {
  gains: string[];
  costs: string[];
  /** Neither a gain nor a cost: how it can be undone. */
  notes?: string[];
  /** A row per city (or per receiving empire): its name, and what happens to it. */
  rows: { name: string; what: string; tone?: 'cost' | 'gain' | 'muted' }[];
  /** When it happens and where it can be called off. */
  when: string;
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function goalPlateText(view: PlayerView, dialog: GoalDialog, unit: UnitId | null, orders: readonly Order[]): GoalPlateText {
  const me = view.players.find((p) => p.id === view.me);
  const a = view.actions;
  const when = dialog === 'RetireVeteran' ? 'It happens when the turn ends. Until then, cancel it on the unit.' : 'It happens when the turn ends. Until then, cancel it in This turn.';
  const gain = forMission(view);
  switch (dialog) {
    case 'Broadcast': {
      const b = a?.broadcast;
      const receivers = (b?.receivers ?? []).filter((id) => view.players.some((p) => p.id === id));
      return {
        gains: [gain],
        costs: [`${plural(receivers.length, 'rival learns', 'rivals each learn')} ${plural(b?.techs_each ?? 0, 'technology', 'technologies')} free`],
        rows: receivers.map((id) => ({ name: unmetPlayer(view, id) ? 'Unknown empire' : empireOfPlayer(view, id), what: `+${b?.techs_each ?? 0} technologies`, tone: 'cost' })),
        when,
      };
    }
    case 'CallTheWild': {
      const sites = wildRows(view);
      const none = view.cities.filter((c) => c.owner === view.me && !isOccupied(c) && !sites.some((r) => r.city.id === c.id));
      return {
        gains: [gain, "Barbarians don't attack the Celts"],
        costs: [...(sites.length ? [`−${sites.length * RULES.celtsWarbandFeedGold} Gold a turn to feed the warbands`] : []), 'Camp tiles give no yield',
          `Then wait ${RULES.wildCooldownTurns} turns to call again`],
        rows: [...sites.map((r) => ({ name: r.city.name, what: `+1 camp · ${plural(r.hexes, 'tile', 'tiles')} out`, tone: 'gain' as const })),
          ...none.map((c) => ({ name: c.name, what: 'No free tile for a camp', tone: 'muted' as const }))],
        when,
      };
    }
    case 'Tomb': {
      const t = a?.tomb;
      const left = t ? Math.max(0, t.target - t.turns) : 0;
      const cities = view.cities.filter((c) => c.owner === view.me && !isOccupied(c)).sort((x, y) => x.id - y.id);
      return {
        gains: [gain],
        costs: [`${cities.length === 1 ? 'Your city stops' : `All ${cities.length} cities stop`} building and growing for ${plural(left, 'turn', 'turns')}`],
        notes: [...(t && t.turns > 0 ? [`${t.turns} of ${t.target} turns are done; ${left} to go`] : []), 'Gold and Science still come in; pause at any time'],
        rows: cities.map((c) => {
          const waits = effectiveProduction([...orders], c.id, c.detail?.producing ?? null);
          return { name: c.name, what: waits ? `${itemName(waits, me?.faction)} waits · no growth` : 'No growth', tone: 'cost' };
        }),
        when,
      };
    }
    case 'TombPause': {
      const t = a?.tomb;
      const left = t ? Math.max(0, t.target - t.turns) : 0;
      return { gains: ['Your cities build and grow again'], costs: [], notes: [`${t?.turns ?? 0} of ${t?.target ?? 0} turns are done; ${left} to go`], rows: [], when };
    }
    case 'RetireVeteran': {
      const progress = retireProgress(view);
      const retiree = unit !== null ? view.units.find((u) => u.id === unit) : undefined;
      const entry = unit !== null ? retireEntry(view, unit) : undefined;
      const name = retiree ? itemName({ kind: 'Unit', unit: retiree.kind }, me?.faction) : 'veteran';
      const city = retiree ? view.cities.find((c) => c.pos.q === retiree.pos.q && c.pos.r === retiree.pos.r) : undefined;
      return {
        gains: [progress && progress.after >= progress.target ? `${gain}: the last veteran owed` : `${progress?.after ?? 0} of ${progress?.target ?? 0} retired toward ${GREAT_DEED.Sparta.name}`],
        costs: [`Your ${name}${entry ? ` (level ${entry.level}${city ? `, in ${city.name}` : ''})` : ''} leaves the army for good`],
        rows: [], when,
      };
    }
  }
}
