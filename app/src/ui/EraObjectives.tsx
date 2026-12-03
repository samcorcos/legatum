// World Ages, everywhere you look (legatum-ui "era objectives are always visible with progress"): this is how you win.
// `ObjectiveRows` is the one list of an Age's card with your progress, so a rule reads and counts the same wherever it is drawn.
import { eraName } from './eraResearch';
import { ERA_COUNT } from '../data';
import { Icon } from './bits';
import { cardHint, cardName, scoredCard } from '../ageCards';
import { eraHud, FAMILY_LABEL, glance, howYouWin, type ObjectiveLine } from '../eraObjectives';
import { empireOfPlayer } from '../empires';
import type { PlayerView } from '../types';
import type { VpModel } from '../vpModel';
import './eraObjectives.css';

/** "2/6" with a bar. An Age not begun shows nothing yet. */
function Count({ l, preview }: { l: ObjectiveLine; preview: boolean }) {
  if (l.scoredHere) return <span className="eo-num scored"><Icon name="ui-check" size={11} className="ui-mark" /> Scored</span>;
  if (preview) return <span className="eo-num"><b>0</b>/{l.target}</span>;
  if (l.met && !preview) return <span className="eo-num met"><Icon name="ui-check" size={11} className="ui-mark" /> Met</span>;
  return <span className="eo-num"><b>{l.shown}</b>/{l.target}</span>;
}

const FAMILY_ICON: Record<ObjectiveLine['family'], string> = { Build: 'building-workshop', Expand: 'city', Fight: 'unit-spearman' };

/**
 * An Age's card (a list, so a test fixture can carry more than one). `preview` is an Age that has not begun: it counts nothing yet.
 * `compact` (the race panel) shows the family as an icon, and the progress as the fill behind the row; elsewhere the family is a word and the bar its own line.
 */
export function ObjectiveRows({ lines, preview = false, compact = false, view, era }: { lines: ObjectiveLine[]; preview?: boolean; compact?: boolean; view?: PlayerView; era?: number }) {
  // The line a squeezed race panel keeps (data-level 3): the one nearest done, else the first.
  const nearest = lines.reduce((best, l) => (l.shown / Math.max(1, l.target) > best.shown / Math.max(1, best.target) ? l : best), lines[0]);
  // An era scored with one card has nothing left to count on the others.
  const done = lines.some((l) => l.scoredHere);
  const turn = done && view && era ? scoredCard(view, era)?.turn : undefined;
  return <><ul className={`eo-lines${compact ? ' compact' : ''}${preview ? ' preview' : ''}`}>
    {lines.map((l) => {
      const family = FAMILY_LABEL[l.family];
      const idle = done && !l.scoredHere;
      const label = `${family}: ${l.text}, ${l.scoredHere ? 'scored' : idle ? `not needed: the Age is scored` : preview ? 'revealed when the first empire enters the era' : `${l.shown} of ${l.target}`}`;
      return <li key={l.slot} className={`eo-line fam-${l.family.toLowerCase()}${l.met && !preview && !idle ? ' met' : ''}${l.scoredHere ? ' scored' : ''}${idle ? ' idle' : ''}${l === nearest ? ' nearest' : ''}`} data-testid="era-objective" data-slot={l.slot} data-family={l.family}>
        <span className="eo-fam" title={compact ? family : undefined}>
          {compact ? <><Icon name={FAMILY_ICON[l.family]} size={14} /><span className="sr-only">{family}</span></> : family}
        </span>
        <span className="eo-text" title={cardName(l.text) !== l.text ? l.text : undefined}>{cardName(l.text)}</span>
        {!idle && <Count l={l} preview={preview} />}
        {!compact && !preview && !l.scoredHere && !idle && cardHint(l.kind) && <span className="eo-scored-by">{cardHint(l.kind)}</span>}
        {l.scoredHere && turn !== undefined && <span className="eo-scored-by">Scored on turn {turn} with {cardName(l.text)}</span>}
        {view && l.scoredBy.length > 0 && !(l.scoredHere && turn !== undefined) && <span className="eo-scored-by">Scored by {l.scoredBy.map(id => id === view.me ? 'you' : empireOfPlayer(view, id)).join(', ')}</span>}
        <span className="eo-bar" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={l.target} aria-valuenow={preview || idle ? 0 : l.shown}>
          <i style={{ width: `${preview || idle ? 0 : l.target > 0 ? Math.min(100, (l.shown / l.target) * 100) : 0}%` }} />
        </span>
      </li>;
    })}
  </ul></>;
}

/** One objective in the shared sidebar; the ledger owns the full explanation and alternatives. */
export function SidebarObjective({ view, model }: { view: PlayerView; model: VpModel }) {
  const hud = eraHud(view), win = howYouWin(model);
  if (!win) return null;
  // The line follows the oldest open Age, which scores first.
  const focus = hud.oldest ?? (hud.focus.state === 'scored' ? null : hud.focus);
  const g = focus ? glance({ ...hud, focus }, win.members) : null;
  return <section className="sidebar-objective" data-testid="era-hud" aria-label="Next Age objective">
    <h3 className="sidebar-section-link age">Next Age {g?.line && <span className="sidebar-objective-stake">{g.tag}</span>}</h3>
    {g?.line && focus ? <div className="sidebar-next" role="group" aria-label={`${g.tag}: ${g.line.text}`}><ObjectiveRows lines={[g.line]} preview={focus.state === 'preview'} compact view={view} era={focus.era} /></div> : <div className="sidebar-next">Age scored</div>}
    {hud.focus.era < ERA_COUNT && !hud.noObjective && <small className="eo-next-reveal">The next Age begins when any empire enters the {eraName(hud.focus.era)} era.</small>}
  </section>;
}
