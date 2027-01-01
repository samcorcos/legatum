import { missionsLaid } from '../missions/model';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { Tip } from './Tip';
import { Roll } from './settle';
import { hoardReadout, tombReadout, TOMB_PAUSE, TOMB_RULE } from '../factionReadouts';
import { Icon } from './bits';

/** The one-line treasury target shown beside the Gold readout for Switzerland. */
export function HoardReadout({ view, gold }: { view: PlayerView; gold?: number }) {
  const r = hoardReadout(view, gold);
  if (!r) return null;
  return <small className="gold-hoard-readout" data-testid="gold-hoard-readout"><Roll value={r.value} format={(n) => hoardReadout(view, n)?.label ?? r.label} /></small>;
}

/** Egypt's own tomb work beside the Gold readout while it is on: every city is stopped, so the count stays in sight. */
/** `short`: only the icon and "6/15" (the desktop-native strip). */
export function TombReadout({ view, short = false }: { view: PlayerView; short?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]), r = tombReadout(missionsLaid(view, orders ?? []));
  if (!r) return null;
  return <Tip className="stat tomb-stat" content={<><p><b>{r.title}</b></p><p>{TOMB_RULE}</p><p className="muted">{short ? TOMB_PAUSE : TOMB_PAUSE.replace('Victory race.', 'Victory race (G).')}</p></>}>
    <span className={`tomb-readout${short ? ' is-short' : ''}`} data-testid="tomb-readout" style={{ ['--tomb-done' as string]: `${r.percent}%` }}><Icon name="goal-royal-tomb" size={16} /><span className="tomb-long">Royal Tomb</span><b className="tomb-short">{r.chip}</b></span>
  </Tip>;
}
