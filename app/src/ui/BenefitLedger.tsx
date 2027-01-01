import type { Faction } from '../types';
import { itemArtUrl, slugUrl, unlockEntryArt } from '../unlockArt';
import { Amount, Amounts } from './Amounts';
import { signedAmount, type AmountUnit } from './amountParts';
import { Icon } from './bits';
import { UnlockItem } from './UnlockHover';
import { parseUpgradeEffect } from './unlockCardModel';
import { unitCardUrl } from '../unitArt';
import { benefitLine, type TechCardUnlock } from './techCardUnlocks';
import { YIELD_LABEL } from './yieldKeys';

function heading(entry: TechCardUnlock): string {
  if (entry.wonder) return 'World wonder';
  if (entry.kind !== 'Effect') return entry.kind;
  return parseUpgradeEffect(entry.label) ? 'Upgrade' : 'Rule';
}

function LedgerArt({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  const upgrade = entry.kind === 'Effect' ? parseUpgradeEffect(entry.label) : null;
  // One upgrade shows the unit and what it becomes; a merged rule shows the units it makes.
  const firstUpgrade = entry.upgrades[0];
  const units = upgrade ? [upgrade.from, upgrade.to] : entry.upgrades.length === 1 && firstUpgrade ? [firstUpgrade.from, firstUpgrade.to] : entry.upgrades.map((u) => u.to);
  const pair = units.length
    ? units.map((unit) => unitCardUrl(unit, faction) ?? itemArtUrl({ kind: 'Unit', unit }, faction, 128))
    : /^Wheat Farms and Pastures upgrade/.test(entry.label)
      ? [slugUrl('improvement-irrigated-farm', 128), slugUrl('improvement-ranch', 128)]
      : null;
  const art = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 128);
  return <span className={`era-unlock-art${pair ? ' pair' : ''}`} data-art={entry.kind.toLowerCase()} aria-hidden="true">
    {pair ? pair.map((url, i) => url && <img src={url} key={i} alt="" draggable={false} />)
      : art ? <img src={art} alt="" draggable={false} /> : <Icon name={entry.icon} size={28} />}
  </span>;
}

/** One illustrated row per benefit. Full descriptions remain in each row's focusable detail card. */
export function BenefitLedger({ entries, faction }: { entries: TechCardUnlock[]; faction: Faction }) {
  const items = entries.filter((entry) => entry.kind !== 'Effect');
  const soleItem = items.length === 1 && entries.every((entry) => entry === items[0] || entry.icon.startsWith('resource-'));
  return <ul className="era-unlocks benefit-ledger" data-benefits={entries.length} data-hero={soleItem ? 'true' : undefined} aria-label="Everything this technology unlocks">
    {entries.map((entry, index) => <UnlockItem key={`${entry.kind}-${entry.label}-${index}`} entry={entry} faction={faction}
      className={`era-unlock ${entry.kind.toLowerCase()}${entry.notes.length ? ' has-notes' : ''}${entry.upgrades.length ? ' upgrade-rule' : ''}`}>
      <span className="ledger-heading">{heading(entry)}</span>
      <LedgerArt entry={entry} faction={faction} />
      <span className="era-unlock-text">
        <span className="era-unlock-label" title={entry.label}><Amounts text={benefitLine(entry)} /></span>
        {(entry.yields.length > 0 || entry.strength) && <span className={`era-unlock-gain${entry.kind === 'Unit' ? ' unit-line' : ''}`}>
          {entry.yields.map(([k, v]) => <Amount key={k} sign={signedAmount(v)} n={Math.abs(v)} unit={YIELD_LABEL[k] as AmountUnit} />)}
          {entry.strength && <span>{[entry.strength, ...entry.notes].join(' · ')}</span>}
        </span>}
        {entry.today && <span className="era-unlock-gain unit-line" data-testid="effect-today"><span><Amounts text={entry.today} /></span></span>}
        {entry.supply && <span className="era-unlock-gain unit-line"><span><Amounts text={entry.supply} /></span></span>}
      </span>
      {entry.upgradeFrom && <span className="ledger-upgrade" title={`upgrades from ${entry.upgradeFrom}`}>From {entry.upgradeFrom}</span>}
    </UnlockItem>)}
  </ul>;
}
