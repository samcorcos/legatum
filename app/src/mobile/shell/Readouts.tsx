// A faction's own number on the supply rail (02-spec.md, section 5: "Faction readouts are coins here too"): Egypt's
// Royal Tomb count while the work is on, and Switzerland's Reserve. Each is a plaque, an icon and a figure; a tap
// opens the slip with the name, the rule and the full count. The words are the desktop readouts' own
// (factionReadouts.ts).
import { hoardReadout, tombReadout, TOMB_PAUSE, TOMB_RULE } from '../../factionReadouts';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { Icon, Tip, YieldIcon } from '../../ui/index';
import { pendingSpend } from '../../ui/productionPurchases';
import { compactNumber } from '../kit/format';

function Tomb({ view }: { view: PlayerView }) {
  const r = tombReadout(view);
  if (!r) return null;
  return (
    <Tip className="m-fl m-plq m-readout m-tomb" summary={r.title}
      content={<><p><b>{r.title}</b></p><p>{TOMB_RULE}</p><p className="muted">{TOMB_PAUSE}</p></>}>
      <span className="m-readout-in" role="img" aria-label={r.title} data-testid="tomb-readout" style={{ ['--m-done' as string]: `${r.percent}%` }}>
        <Icon name="goal-royal-tomb" size={16} /><b>{r.chip}</b>
      </span>
    </Tip>
  );
}

function Reserve({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  // The treasury left after this turn's purchases, as on the treasury plaque.
  const r = hoardReadout(view, pendingSpend(view, orders, errors).gold);
  if (!r) return null;
  return (
    <Tip className={`m-fl m-plq m-readout m-reserve${r.held ? ' held' : ''}`} summary={r.label}
      content={<><p><b>The Reserve</b> · +{r.vp} VP</p><p>{r.rule}.</p><p className="muted">{r.label}{r.held ? ' · held' : ''}</p></>}>
      <span className="m-readout-in" role="img" aria-label={r.label} data-testid="gold-hoard-readout" style={{ ['--m-done' as string]: `${Math.min(100, Math.round(100 * r.value / Math.max(1, r.target)))}%` }}>
        <YieldIcon k="gold" size={16} /><span><b>{compactNumber(r.value)}</b><span className="m-of">/{compactNumber(r.target)}</span></span>
      </span>
    </Tip>
  );
}

/** The supply rail's head: the faction readouts there are (none for most peoples). */
export function RailReadouts({ view }: { view: PlayerView }) {
  return <><Tomb view={view} /><Reserve view={view} /></>;
}
