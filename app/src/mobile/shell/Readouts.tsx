// A faction's own number on the supply rail (02-spec.md, section 5: "Faction readouts are coins here too"): Egypt's
// Royal Tomb count while the work is on. It is a plaque, an icon and a figure; a tap opens the slip with the name, the
// rule and the full count. The words are the desktop readout's own (factionReadouts.ts). Switzerland's Reserve is the
// treasury plaque's own target and hairline (shell/Hud.tsx), since it counts the same Gold.
import { tombReadout, TOMB_PAUSE, TOMB_RULE } from '../../factionReadouts';
import type { PlayerView } from '../../types';
import { Icon, Tip } from '../../ui/index';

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

/** The supply rail's head: Egypt's Royal Tomb while the work is on (nothing for other peoples). */
export function RailReadouts({ view }: { view: PlayerView }) {
  return <Tomb view={view} />;
}
