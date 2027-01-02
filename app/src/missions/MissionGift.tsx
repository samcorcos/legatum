import { useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { canGiftTo, dealsOn, giftRecipient, queuedGift } from '../deals';
import { queuedWarTeams, relationWith } from '../diplomacy';
import { empireOfPlayer, empireTitle, UNKNOWN_EMPIRE } from '../empires';
import { knownTiesOf } from '../map/empireDeals';
import { showRelations } from '../map/empireOpen';
import { acceptedOrders, heldOrder } from '../orders';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView, TeamId } from '../types';
import { GiftControl } from '../ui/GiveGold';
import { giftLeft, subsidyCounts, type MissionNode } from './model';

/** Known qualifying foes of an eligible subsidy target: met living empires it is at War with while you are at Peace with both. */
function subsidyWarFoes(view: PlayerView, team: TeamId, wars: ReadonlySet<TeamId>) {
  const warWithUs = (other: TeamId) => wars.has(other) || relationWith(view, other)?.state === 'War';
  return knownTiesOf(view, team).filter((t) => t.state === 'War' && !warWithUs(t.team));
}

/** Concise option annotation: "At War with Rome", "At War with Rome, Germany", or "At War with an unknown empire". */
function subsidyWarOption(view: PlayerView, foes: ReturnType<typeof subsidyWarFoes>): string {
  if (!foes.length) return `At War with ${UNKNOWN_EMPIRE}`;
  return `At War with ${foes.map((t) => withThe(empireTitle(view, t.team))).join(', ')}`;
}

/** Wrapping detail line for the chosen subsidy target so long foe lists never clip inside the select box. */
function subsidyWarDetail(view: PlayerView, foes: ReturnType<typeof subsidyWarFoes>): string {
  if (!foes.length) return `At War with ${UNKNOWN_EMPIRE}.`;
  if (foes.length === 1) return `At War with ${withThe(empireTitle(view, foes[0]!.team))} since turn ${foes[0]!.since}.`;
  return `At War with ${foes.map((t) => `${withThe(empireTitle(view, t.team))} (since turn ${t.since})`).join(', ')}.`;
}

export function MissionGift({ view, node, orders }: { view: PlayerView; node: MissionNode; orders: Order[] }) {
  const observer = useGame(isReadOnlyObserver), errors = useGame((s) => s.errors[s.seat]);
  const [choice, choose] = useState<PlayerId | null>(null);
  const left = giftLeft(node);
  if (observer || left <= 0) return null;

  const met = new Set(view.players.filter((p) => p.alive && p.team !== view.team &&
    (view.diplomacy.met === undefined || view.diplomacy.met.includes(p.team))).map((p) => p.team));
  // A surprise war also brings in defenders. Keep direct declarations even when they take effect later.
  const live = acceptedOrders(orders, errors), wars = new Set(queuedWarTeams(view, live));
  for (const order of live) if (order.type === 'DeclareWar') wars.add(order.against);
  const subsidy = !!node.text.subsidy;
  const backOf = (team: TeamId) => node.view?.gifts_back?.find(([t]) => t === team)?.[1] ?? 0;
  const targets = [...met].flatMap((team) => {
    const to = giftRecipient(view, team);
    if (to === null || !canGiftTo(view, team) || wars.has(team) || (subsidy && !subsidyCounts(view, team, wars))) return [];
    const foes = subsidy ? subsidyWarFoes(view, team, wars) : null;
    // A refused gift keeps its place and its Cancel, but gives nothing.
    return [{
      team,
      to,
      back: backOf(team),
      warOption: foes ? subsidyWarOption(view, foes) : null,
      warDetail: foes ? subsidyWarDetail(view, foes) : null,
      queued: !!heldOrder(orders, errors, (o) => o.type === 'GiveGold' && o.to === to),
      ...queuedGift(view, to, live),
    }];
  });
  const noGold = isNoGoldPlayer(view), deals = dealsOn(view), anyGoldMet = [...met].some((team) => giftRecipient(view, team) !== null);
  const reason = noGold ? 'Your empire doesn’t use Gold.'
    : !deals ? 'Gifts to other teams are off in this game.'
    : !met.size ? 'Meet another team first.'
    : !anyGoldMet ? 'No other team you’ve met uses Gold.'
    : subsidy ? 'No empire you can give Gold to is at War with another empire while you are at Peace with both sides.'
    : 'You can’t give Gold to teams at War with you or joining a War against you.';
  const showRelationsLink = !targets.length && subsidy && !noGold && deals && !view.diplomacy.legacy && met.size > 0 && anyGoldMet;
  const selected = targets.find((t) => t.to === choice) ?? targets.find((t) => t.queued);
  const still = left - targets.reduce((sum, t) => sum + (t === selected ? 0 : Math.max(0, t.arrives - t.back)), 0);
  const amount = still + (selected?.back ?? 0);
  return <div className="ms-gift">
    <p className="ms-keep">{subsidy ? 'Teammates and deals don’t count.' : 'Allies count. Teammates and deals don’t.'} Each team’s gifts back to yours count against what you give them.</p>
    {!targets.length ? <>
      <p className="ms-keep">{reason}</p>
      {showRelationsLink && <p className="ms-gift-rel"><button type="button" className="link" data-testid="mission-gift-relations" onClick={showRelations}>See Wars and Alliances</button></p>}
    </> : <>
      <label>{left} Gold to go
        <select aria-label="Give Gold to" value={selected?.to ?? ''} onChange={(e) => choose(Number(e.target.value))}>
          <option value="" disabled>Choose an empire</option>
          {targets.map(({ to, warOption, promised }) => <option key={to} value={to}>{empireOfPlayer(view, to)}{warOption ? ` (${warOption})` : ''}{promised ? ` · ${promised} Gold queued` : ''}</option>)}
        </select>
      </label>
      {selected?.warDetail && <p className="ms-gift-war" data-testid="mission-gift-war">{selected.warDetail}</p>}
      {selected && selected.back > 0 && still > 0 && <p className="ms-keep" data-testid="gift-back">{thousands(selected.back)} Gold from {withThe(empireTitle(view, selected.team))} counts against your gift, so it takes {thousands(amount)}.</p>}
      {selected && (still <= 0 && !selected.queued
        ? <p className="ms-keep" role="status">You’ve already queued at least {left} Gold in gifts.</p>
        : <GiftControl key={`${selected.to}-${amount}`} view={view} to={selected.to} orders={orders} defaultAmount={amount} />)}
    </>}
  </div>;
}
