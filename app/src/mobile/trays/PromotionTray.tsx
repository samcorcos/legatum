// The promotion tray (docs/design/phone-native/02-spec.md, section 7, Promotion): while a selected unit has a perk to
// choose, the unit tray becomes the choice, never a dialog over the map. The miniature stays, two perk cards sit side
// by side, a tap selects one (marked in ink, with Choose inside it), a second tap on it or Choose takes it. × or a tap
// on the map puts it off for the turn; the Promote orb, This turn's row and Next bring it back. Nothing else is blocked.
import { useEffect, useState } from 'react';
import { promoteUnit, releaseHeldUnit } from '../../commands';
import { feel } from '../../feel';
import { pendingPromoteOrder } from '../../orders';
import { perkName, perkSummary } from '../../promotion';
import { promotionNote, promotionOffered } from '../../promotionChoices';
import { useGame } from '../../store';
import type { PlayerView, UnitKind, VeteranPerk } from '../../types';
import { itemName } from '../../data';
import { unitCardUrl } from '../../unitArt';
import { Icon } from '../../ui/index';

/** A selected land unit or hangar aircraft with a veteran perk to choose (an aircraft climbs its own air ladder). */
type Chooser = { id: number; owner: number; kind: UnitKind | string; promotions?: VeteranPerk[] | null; promotion_choices?: [VeteranPerk, VeteranPerk] | null; name?: string | null; occupation_lock?: number | null };

/** Whether the selected unit's (or aircraft's) tray is its promotion now: its own, a perk ready and not queued, and not put off this turn. */
export function usePromotionOffer(unit: Chooser | undefined, view: PlayerView | undefined): boolean {
  const queued = useGame((s) => !!unit && !!pendingPromoteOrder(s.orders[s.seat] ?? [], unit.id));
  const asked = useGame((s) => s.promotionModalOpen);
  const dismissed = useGame((s) => (view ? s.promotionModalDismissed[view.me] : undefined));
  const aiming = useGame((s) => s.mode !== 'normal');
  return !!unit && !!view && unit.owner === view.me && !!unit.promotion_choices && !queued && !view.finished && !aiming
    && promotionOffered(asked, dismissed, view.turn);
}

/** Put the choice off for this turn (the desktop card's Later): the unit's own tray comes back with its Promote orb. */
function putOff(view: PlayerView) {
  const s = useGame.getState();
  s.set({ promotionModalOpen: false, promotionModalDismissed: { ...s.promotionModalDismissed, [view.me]: view.turn } });
  releaseHeldUnit();
}

export function PromotionTray({ unit, view, air = false }: { unit: Chooser; view: PlayerView; air?: boolean }) {
  const [picked, setPicked] = useState<VeteranPerk | null>(null);
  const choices = unit.promotion_choices;
  const madeBy = view.players.find((p) => p.id === unit.owner)?.faction;
  const fromLabel = itemName({ kind: 'Unit', unit: unit.kind as UnitKind }, madeBy);
  const art = unitCardUrl(unit.kind as UnitKind, madeBy);
  const title = `Promote ${fromLabel}`;

  // A tap on the map (not a drag or a pinch) puts the choice off; the map still gets the tap. The surface is the canvas,
  // or on the Rust map its wrapper, which captures the pointer; the buttons and cards inside that wrapper are not the map.
  useEffect(() => {
    const map = document.querySelector<HTMLElement>('.game [data-game-map]');
    if (!map) return;
    const onMap = (e: PointerEvent) => e.target === map || (e.target as Element).matches('canvas.map-canvas');
    let down: { x: number; y: number; at: number } | null = null;
    const press = (e: PointerEvent) => { down = e.isPrimary && onMap(e) ? { x: e.clientX, y: e.clientY, at: performance.now() } : null; };
    const lift = (e: PointerEvent) => {
      if (down && e.isPrimary && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 10 && performance.now() - down.at < 600) putOff(view);
      down = null;
    };
    map.addEventListener('pointerdown', press);
    map.addEventListener('pointerup', lift);
    return () => { map.removeEventListener('pointerdown', press); map.removeEventListener('pointerup', lift); };
  }, [view]);

  if (!choices) return null;
  const choose = (perk: VeteranPerk) => {
    if (!promoteUnit(unit.id, perk)) return;
    useGame.getState().set({ promotionModalOpen: false });
    releaseHeldUnit();
  };
  const tap = (perk: VeteranPerk) => {
    if (picked === perk) { choose(perk); return; }
    setPicked(perk);
    feel.select();
  };

  return (
    <section className="m-fl m-tray m-promo" data-testid="promotion-tray" data-advisor-target="promote" aria-label={title}>
      {art && <img className="m-mini" src={art} alt="" width={76} height={76} draggable={false} />}
      <div className={`m-th${art ? ' art' : ''}`}>
        {/* "Promote Mechanised Infantry" cannot fit one line at 320: a long name stands alone, the cards say the rest. */}
        <h2>{title.length > 20 ? fromLabel : title}</h2>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close promotion" data-testid="promo-tray-close" onClick={() => putOff(view)}><Icon name="ui-cross" size={16} /></button>
      </div>
      {/* The picked card carries Choose, the tray's one filled button; the others only say how to pick. */}
      <div className="m-perks" role="group" aria-label="Perks">
        {choices.map((perk) => (
          <div key={perk} className={`m-perk${picked === perk ? ' on' : ''}`}>
            <button type="button" className="m-perk-pick" aria-pressed={picked === perk} data-testid={`promo-choice-${perk}`} onClick={() => tap(perk)}>
              <b>{picked === perk && <Icon name="ui-check" size={15} />}{perkName(perk)}</b>
              <span>{perkSummary(perk)}</span>
              {picked !== perk && <small className="m-perk-hint" aria-hidden="true">Tap to pick</small>}
            </button>
            {picked === perk && <button type="button" className="m-btn pri" data-primary-action data-testid="promo-choose" disabled={view.finished}
              onClick={() => choose(perk)}>Choose</button>}
          </div>
        ))}
      </div>
      {/* Under the cards, the full width: beside the miniature it would not fit one line at 320. */}
      <p className="m-promo-note" data-testid="promo-tray-note">{promotionNote({ promotions: unit.promotions ?? undefined, name: unit.name, air, occupation_lock: unit.occupation_lock })}</p>
    </section>
  );
}
