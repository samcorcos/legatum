import type { SettlementSite, Wonder } from '../types';
import { WONDER_INFO, WONDER_PERCENT, wonderGainNote, wonderGainText, wonderUseless, wonderYieldWord } from '../wonders';
import { useState } from 'react';
import type { Yields } from '../types';
import { Icon, YieldIcon, signed } from '../ui/bits';
import { Amounts } from '../ui/Amounts';
import { scrollToTopWithin } from '../diplomacyTerms';
import { COLONIA_SITE_LEAD } from '../goalCities';
import { WORK_RADIUS } from '../data';
import { counted } from '../plural';
import { usePlacedCard, type CardAnchor } from '../ui/usePlacedCard';
import { bandRange, bandTitle, qualityLines, qualityParts, settleSummary, siteVerdict, SETTLE_BANDS } from './settleAdvice';

/** Unclaimed natural wonders a city here could own, as a block of its own under the quality lines: what each adds on the first turn to a city that owns it then, else its bonus. */
function NearbyWonders({ site, faction }: { site: SettlementSite; faction?: string }) {
  const near = site.wonders;
  if (!near.length) return null;
  const words = (wonder: Wonder) => {
    const useless = wonderUseless(wonder, faction), gain = site.founding?.wonders?.find(([w]) => w === wonder)?.[1];
    if (useless) return useless.charAt(0).toLowerCase() + useless.slice(1);
    const bonus = <b>+{WONDER_PERCENT}% {wonderYieldWord(wonder)}</b>;
    return gain ? <>{bonus} <span className="amt-line">({/* The bonus beside it already names the yield: "(+1 at first)". */}<Amounts text={`${wonderGainText(wonder, gain).replace(/^(\+\d+) \w+$/, '$1')} at first`} />)</span>{wonderGainNote(gain, faction)}</>
      : <>the owning city gets {bonus} <YieldIcon k={WONDER_INFO[wonder].yield} size={13} /></>;
  };
  return <ul className="settlement-wonders" data-testid="settle-wonders">{near.map((n, i) => (
    <li key={i}><b>{WONDER_INFO[n.wonder].name}</b> {n.distance === 0 ? 'on the site' : `${counted(n.distance, 'tile')} away`}: {words(n.wonder)}</li>
  ))}</ul>;
}

/** Provinces: who will run a city founded here. */
const JoinsLine = ({ text }: { text?: string }) => (text ? <p className="settlement-joins" data-testid="settle-joins">{text}</p> : null);

/** The hover: one plain sentence, the key numbers, then the relative half (top-three marker, travel). */
function SettlementSummary({ site, faction, joins }: { site: SettlementSite; faction?: string; joins?: string }) {
  const verdict = siteVerdict(site, faction);
  return <>
    {/* Rome's goal leads the card: a city founded here is the Colonia Victrix. */}
    {site.colonia && <p className="settlement-colonia" data-testid="settle-colonia"><Icon name="goal-colonia" size={16} /><span>{COLONIA_SITE_LEAD}</span></p>}
    <p className="settlement-summary" data-settle-band={site.band} title={bandTitle(site)}><i className={`settle-swatch band-${site.band.toLowerCase()}`} aria-hidden="true" /><span><b>{verdict.head}:</b> {verdict.rest}</span></p>
    <ul className="settlement-reasons" aria-label="Key numbers for this spot">{qualityLines(site).map((line) => <li key={line.id} data-settle-line={line.id}><Amounts text={line.text} /></li>)}</ul>
    <NearbyWonders site={site} faction={faction} />
    <JoinsLine text={joins} />
    <p className="settlement-route" data-settle-route>{settleSummary(site)}</p>
  </>;
}

const YieldLine = ({ yields }: { yields: Yields }) => <span className="settlement-yields">{(['food', 'production', 'gold', 'science'] as const).filter((k) => yields[k] !== 0).map((k) => <span key={k}><YieldIcon k={k} /> {yields[k]}</span>)}</span>;
/** In a short window the opened text starts below the card's visible part or behind its button, as if nothing had opened:
 * bring it to the top then, and leave the card still when its first line already shows. */
function revealDetails(details: HTMLDetailsElement) {
  const first = details.querySelector('.settlement-score')!, r = first.getBoundingClientRect();
  if (!first.contains(document.elementFromPoint(r.left + r.width / 2, r.bottom - 1))) scrollToTopWithin(details);
}
export function SettlementDetails({ site, faction, joins, reach = WORK_RADIUS }: { site: SettlementSite; reach?: number; faction?: string; joins?: string }) {
  const [expanded, setExpanded] = useState(false);
  return <>
    <SettlementSummary site={site} faction={faction} joins={joins} />
    <details className="settlement-breakdown" open={expanded} onToggle={(e) => {
      setExpanded(e.currentTarget.open);
      if (e.currentTarget.open) revealDetails(e.currentTarget);
    }}>
    <summary>Details</summary>
    <div className="settlement-score"><b>Site quality: {site.quality} ({site.band}, {bandRange(site.band)})</b></div>
    <p className="muted">Quality is a fixed scale, the same on every map and for every Settler of your people: {SETTLE_BANDS.map((b) => `${b} ${bandRange(b)}`).join(', ')}.</p>
    <dl className="settlement-math" aria-label="Site quality calculation">{qualityParts(site, faction).map((part) => <div key={part.id + part.label}><dt>{part.label}</dt><dd>{signed(part.points)}</dd></div>)}</dl>
    <p className="muted">For this Settler, travel and threats change the score to {site.score}; the band does not move.</p>
    <dl className="settlement-math" aria-label="Suitability calculation">{site.breakdown.filter((part) => part.value !== 0 || part.label.startsWith('India local network') || part.label.startsWith('Corruption:')).map((part, i) => <div key={i}><dt>{part.label}</dt><dd>{signed(part.value)}</dd></div>)}</dl>
    <p>Center terrain <YieldLine yields={site.center_yields} /></p>
    <p>Founding border: {site.ring_one.length ? <>{counted(site.ring_one.length, 'tile')} worked from turn one <YieldLine yields={site.ring_one.reduce((sum, t) => ({ food: sum.food + t.yields.food, production: sum.production + t.yields.production, gold: sum.gold + t.yields.gold, science: sum.science + t.yields.science }), { food: 0, production: 0, gold: 0, science: 0 })} /></> : 'no known free tile in the initial border.'}</p>
    <p className="muted">A city here works every tile it owns within {reach} tiles, and each population claims one more, nearest first. Terrain yields only; city income is added separately.</p>
    <p>Land within 3 tiles (outer ring at half) <YieldLine yields={site.potential_yields} /></p>
    {Object.values(site.terrain_bonus).some(Boolean) && <p>Faction terrain bonus <YieldLine yields={site.terrain_bonus} /></p>}
    <p>{site.nearest_city === null ? 'Your first city' : `${site.nearest_city} tiles to your nearest city`} · {site.travel_turns === null ? 'No known route' : counted(site.travel_turns, 'travel turn')}</p>
    <p>Border overlap: {site.own_border_tiles} own · {counted(site.foreign_tiles, 'foreign tile')}. Foreign yields excluded; founding can reassign your initial ring.</p>
    <p>{site.threats ? `${counted(site.threats, 'known enemy unit')} can attack here next turn.` : 'Outside known enemy attack reach.'}</p>
    <p className="muted">{counted(site.unknown_tiles, 'unknown tile')} within 3. Known legal site; unseen cities or changed borders may block founding. Travel assumes no new blockers.</p>
    </details>
  </>;
}
export function SettlementCard({ site, anchor, faction, joins, pinClick }: { pinClick?: 'add' | 'remove'; site: SettlementSite; anchor: CardAnchor; faction?: string; joins?: string }) {
  const placed = usePlacedCard<HTMLDivElement>(anchor, [242]);
  return <div className="tilecard settlement-card" ref={placed.ref} style={placed.style} aria-label="Settlement suitability">
    <SettlementSummary site={site} faction={faction} joins={joins} />
    <p className="muted">{pinClick === 'add' ? 'Click to pin a city here.' : pinClick ? 'Click to remove this pin.' : 'Click the tile for details.'}</p>
  </div>;
}
