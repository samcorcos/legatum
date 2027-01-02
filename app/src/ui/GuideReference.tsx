import type { RefObject } from 'react';
import { FACTION_INFO, unitClass, unitStatsFor, UNIT_STATS } from '../data';
import { FactionSeal } from '../brand/ornaments';
import { Amounts } from './Amounts';
import { Icon, YieldIcon } from './bits';
import { PeopleReading } from './GuideContent';
import { useGuideContext, type GuideRulesContext } from './guideContext';
import {
  REFERENCE_CATEGORIES,
  TECH_ERA_FILTERS,
  UNIT_CLASS_FILTERS,
  buildingCardSubline,
  buildingReferenceFacts,
  buildingTypeFilters,
  categoryEntries,
  entryArtUrl,
  entryCategory,
  findReferenceEntry,
  groupByEra,
  matchesBuildingFilter,
  resourceCardSubline,
  resourceReferenceFacts,
  techReferenceFacts,
  techScienceCost,
  unitReferenceFacts,
  type ReferenceEntry,
  type ReferenceLink,
} from './guideCatalog';
import { capturePagePosition, useGuide, type GuideSection, type ReferenceCategory } from './guideState';
import { HistoryArticle } from './WonderHistory';

function entrySubline(entry: ReferenceEntry, ctx: GuideRulesContext): string {
  switch (entry.kind) {
    case 'unit': {
      const f = entry.people ?? ctx.faction;
      const stats = f ? unitStatsFor(f, entry.unit) : UNIT_STATS[entry.unit];
      const cls = unitClass(entry.unit);
      const head = entry.people ? FACTION_INFO[entry.people].name : cls ?? (entry.unit === 'Scout' ? 'Explorer' : 'Civilian');
      const power = stats.ranged > 0 ? `${stats.ranged} ranged` : stats.strength > 0 ? `${stats.strength} strength` : `${stats.cost} Production`;
      return `${head} · ${power}`;
    }
    case 'building':
      return buildingCardSubline(entry.building, entry.people, ctx);
    case 'wonder':
      return buildingCardSubline(entry.building, undefined, ctx);
    case 'technology': {
      const cost = techScienceCost(entry.tech, ctx.industry);
      return cost ? `${cost} Science` : entry.article.period;
    }
    case 'resource':
      return resourceCardSubline(entry.resource, ctx);
    case 'people':
      return 'People';
    case 'city':
      return FACTION_INFO[entry.people].name;
  }
}

function EntryThumb({ entry, size = 48 }: { entry: ReferenceEntry; size?: number }) {
  if (entry.kind === 'people') return <FactionSeal faction={entry.people} size={size} />;
  if (entry.kind === 'resource') return <Icon name={`resource-${entry.resource.toLowerCase()}`} size={Math.min(size, 32)} />;
  const url = entryArtUrl(entry, 128);
  if (url) return <img className="ref-thumb-img" src={url} alt="" width={size} height={size} loading="lazy" />;
  return null;
}

function LinkChip({ link, onNavigate }: { link: ReferenceLink; onNavigate: (section: GuideSection, heading: string) => void }) {
  const inner = (
    <>
      {link.img && <img src={link.img} alt="" width={24} height={24} />}
      {link.icon && <Icon name={link.icon} size={18} />}
      <span className="ref-link-chip-text">
        <span className="ref-link-chip-label">{link.label}</span>
        {link.sublabel && <span className="ref-link-chip-sub">{link.sublabel}</span>}
      </span>
    </>
  );
  if (!link.heading) {
    return <span className="ref-link-chip ref-link-static">{inner}</span>;
  }
  const heading = link.heading;
  return (
    <button type="button" className="ref-link-chip" onClick={() => onNavigate(link.section, heading)}>
      {inner}
    </button>
  );
}

function UnitEntryPage({ entry, ctx, onNavigate }: {
  entry: Extract<ReferenceEntry, { kind: 'unit' }>;
  ctx: GuideRulesContext;
  onNavigate: (section: GuideSection, heading: string) => void;
}) {
  const facts = unitReferenceFacts(entry.unit, entry.people, ctx);
  const heroArt = entryArtUrl(entry, 256);

  return (
    <div className="ref-entry">
      <div className="ref-hero">
        {heroArt && (
          <div className="ref-hero-art">
            <img src={heroArt} alt="" width={112} height={112} />
          </div>
        )}
        <div className="ref-hero-copy">
          <div className="ref-hero-eyebrow">
            <span>{facts.eraLabel}</span>
            <span>{facts.classLabel}</span>
            {entry.people && <span className="ref-badge-faction">{FACTION_INFO[entry.people].name}</span>}
          </div>
          <h2 className="ref-entry-title">{entry.name}</h2>
          <p className="ref-entry-lead">{facts.blurb}</p>
          {(facts.unavailableNote || facts.factionNote || facts.worksNote) && (
            <p className="ref-hero-note">
              {[facts.unavailableNote, facts.factionNote, facts.worksNote].filter(Boolean).join(' ')}
            </p>
          )}
          {facts.tags.length > 0 && (
            <div className="ref-tags">
              {facts.tags.map((tag) => <span key={tag} className="ref-tag">{tag}</span>)}
            </div>
          )}
        </div>
      </div>

      <dl className="ref-stats" aria-label={`${entry.name} stats`}>
        <div className="ref-stat">
          <dt>Cost</dt>
          <dd>
            <span className="ref-stat-value">
              <YieldIcon k={facts.costUnit === 'Food' ? 'food' : 'production'} size={15} />
              {facts.cost} {facts.costUnit}
            </span>
          </dd>
        </div>
        {facts.materials.length > 0 && (
          <div className="ref-stat">
            <dt>Materials</dt>
            <dd className="ref-stat-materials">
              {facts.materialLinks.length > 0 ? (
                facts.materialLinks.map((m) => (
                  <button key={m.heading ?? m.label} type="button" className="ref-inline-chip" onClick={() => m.heading && onNavigate(m.section, m.heading)}>
                    <Amounts text={m.label} />
                  </button>
                ))
              ) : (
                <Amounts text={facts.materials.map((m) => `${m.amount} ${m.kind}`).join(' · ')} />
              )}
            </dd>
          </div>
        )}
        {facts.strength > 0 && (
          <div className="ref-stat">
            <dt>Strength</dt>
            <dd className="ref-stat-value">{facts.strength}</dd>
          </div>
        )}
        {facts.ranged > 0 && (
          <div className="ref-stat">
            <dt>Ranged</dt>
            <dd className="ref-stat-value">{facts.ranged}</dd>
          </div>
        )}
        {facts.ranged > 0 && (
          <div className="ref-stat">
            <dt>Range</dt>
            <dd className="ref-stat-value">{facts.unlimitedRange ? 'Anywhere' : `${facts.range} ${facts.range === 1 ? 'tile' : 'tiles'}`}</dd>
          </div>
        )}
        {facts.moves !== null && (
          <div className="ref-stat">
            <dt>Moves</dt>
            <dd className="ref-stat-value">{facts.moves}</dd>
          </div>
        )}
      </dl>

      <div className="ref-connections">
        {facts.requiresTech && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Technology</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.requiresTech} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.upgradesFrom.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Upgrades from</span>
            <div className="ref-conn-list">
              {facts.upgradesFrom.map((u) => <LinkChip key={u.heading} link={u} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.upgradesTo && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Upgrades to</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.upgradesTo} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.replaces && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Replaces</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.replaces} onNavigate={onNavigate} />
              {facts.peopleLink && <LinkChip link={facts.peopleLink} onNavigate={onNavigate} />}
            </div>
          </div>
        )}
        {facts.replacements.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Unique units</span>
            <div className="ref-conn-list">
              {facts.replacements.map((u) => <LinkChip key={u.heading} link={u} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.ruleLinks.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Rules</span>
            <div className="ref-conn-list">
              {facts.ruleLinks.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
      </div>

      <HistoryArticle article={entry.article} />
    </div>
  );
}

function TechEntryPage({ entry, ctx, onNavigate }: {
  entry: Extract<ReferenceEntry, { kind: 'technology' }>;
  ctx: GuideRulesContext;
  onNavigate: (section: GuideSection, heading: string) => void;
}) {
  const facts = techReferenceFacts(entry.tech, ctx);

  return (
    <div className="ref-entry">
      <div className="ref-hero">
        <div className="ref-hero-copy">
          <div className="ref-hero-eyebrow">
            <span>{facts.eraLabel}</span>
            <span>Technology</span>
            {facts.known && <span className="ref-badge-faction">Researched</span>}
          </div>
          <h2 className="ref-entry-title">{entry.name}</h2>
          {facts.unavailableNote && <p className="ref-hero-note">{facts.unavailableNote}</p>}
          {facts.effects.length > 0 && (
            <ul className="ref-effects-list">
              {facts.effects.map((effect) => (
                <li key={effect}>{effect}</li>
              ))}
            </ul>
          )}
        </div>
      </div>

      {facts.cost !== undefined && (
        <dl className="ref-stats" aria-label={`${entry.name} stats`}>
          <div className="ref-stat">
            <dt>Cost</dt>
            <dd>
              <span className="ref-stat-value">
                <YieldIcon k="science" size={15} />
                {facts.cost} Science
              </span>
            </dd>
          </div>
        </dl>
      )}

      <div className="ref-connections">
        {facts.prerequisites.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Requires</span>
            <div className="ref-conn-list">
              {facts.prerequisites.map((p) => <LinkChip key={p.heading ?? p.label} link={p} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.unlocks.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Unlocks</span>
            <div className="ref-conn-list">
              {facts.unlocks.map((u) => <LinkChip key={u.heading} link={u} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.reveals.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Reveals</span>
            <div className="ref-conn-list">
              {facts.reveals.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.leadsTo.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Leads to</span>
            <div className="ref-conn-list">
              {facts.leadsTo.map((t) => <LinkChip key={t.heading ?? t.label} link={t} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.ruleLinks.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Rules</span>
            <div className="ref-conn-list">
              {facts.ruleLinks.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
      </div>

      <HistoryArticle article={entry.article} />
    </div>
  );
}

function BuildingEntryPage({ entry, ctx, onNavigate }: {
  entry: Extract<ReferenceEntry, { kind: 'building' | 'wonder' }>;
  ctx: GuideRulesContext;
  onNavigate: (section: GuideSection, heading: string) => void;
}) {
  const people = entry.kind === 'building' ? entry.people : undefined;
  const facts = buildingReferenceFacts(entry.building, people, ctx);
  const heroArt = entryArtUrl(entry, 256);
  const badgePeople = people ?? (entry.building === 'Agoge' ? 'Sparta' : undefined);

  return (
    <div className="ref-entry">
      <div className="ref-hero">
        {heroArt && (
          <div className="ref-hero-art">
            <img src={heroArt} alt="" width={112} height={112} />
          </div>
        )}
        <div className="ref-hero-copy">
          <div className="ref-hero-eyebrow">
            <span>{facts.eraLabel}</span>
            <span>{facts.kindLabel}</span>
            {badgePeople && <span className="ref-badge-faction">{FACTION_INFO[badgePeople].name}</span>}
          </div>
          <h2 className="ref-entry-title">{entry.name}</h2>
          {facts.blurb && <p className="ref-entry-lead"><Amounts text={facts.blurb} /></p>}
          {(facts.unavailableNote || facts.factionNote || facts.recipe?.note) && (
            <p className="ref-hero-note">
              {[facts.unavailableNote, facts.factionNote, facts.recipe?.note].filter(Boolean).join(' ')}
            </p>
          )}
        </div>
      </div>

      <dl className="ref-stats" aria-label={`${entry.name} stats`}>
        <div className="ref-stat">
          <dt>Cost</dt>
          <dd>
            <span className="ref-stat-value">
              <YieldIcon k={facts.costUnit === 'Food' ? 'food' : 'production'} size={15} />
              {facts.cost} {facts.costUnit}
            </span>
          </dd>
        </div>
        {facts.materials.length > 0 && (
          <div className="ref-stat">
            <dt>Materials</dt>
            <dd className="ref-stat-materials">
              {facts.materialLinks.length > 0 ? (
                facts.materialLinks.map((m) => (
                  <button key={m.heading ?? m.label} type="button" className="ref-inline-chip" onClick={() => m.heading && onNavigate(m.section, m.heading)}>
                    <Amounts text={m.label} />
                  </button>
                ))
              ) : (
                <Amounts text={facts.materials.map((m) => `${m.amount} ${m.kind}`).join(' · ')} />
              )}
            </dd>
          </div>
        )}
        {facts.yields.map((y) => (
          <div key={y.key} className="ref-stat">
            <dt>Yield</dt>
            <dd>
              <span className="ref-stat-value">
                <YieldIcon k={y.key} size={15} />
                {y.amount > 0 ? `+${y.amount}` : y.amount} {y.label}
              </span>
            </dd>
          </div>
        ))}
        {facts.cityStrength > 0 && (
          <div className="ref-stat">
            <dt>City strength</dt>
            <dd className="ref-stat-value">+{facts.cityStrength}</dd>
          </div>
        )}
        {facts.minPopulation > 0 && (
          <div className="ref-stat">
            <dt>Min population</dt>
            <dd className="ref-stat-value">{facts.minPopulation}</dd>
          </div>
        )}
      </dl>

      <div className="ref-connections">
        {facts.requiresTech && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Technology</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.requiresTech} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.requiresBuilding && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Prerequisite</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.requiresBuilding} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.recipe && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Each turn</span>
            <div className="ref-conn-list ref-recipe-flow">
              {facts.recipe.uses.map((u) => <LinkChip key={u.heading} link={u} onNavigate={onNavigate} />)}
              <span className="ref-recipe-arrow" aria-label="makes">→</span>
              <LinkChip link={facts.recipe.makes} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.upgradesFrom && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Upgrades from</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.upgradesFrom} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.upgradesTo && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Upgrades to</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.upgradesTo} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {(facts.replaces || facts.peopleLink) && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">{facts.replaces ? 'Replaces' : 'People'}</span>
            <div className="ref-conn-list">
              {facts.replaces && <LinkChip link={facts.replaces} onNavigate={onNavigate} />}
              {facts.peopleLink && <LinkChip link={facts.peopleLink} onNavigate={onNavigate} />}
            </div>
          </div>
        )}
        {facts.replacements.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Unique buildings</span>
            <div className="ref-conn-list">
              {facts.replacements.map((b) => <LinkChip key={b.heading} link={b} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.ruleLinks.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Rules</span>
            <div className="ref-conn-list">
              {facts.ruleLinks.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
      </div>

      <HistoryArticle article={entry.article} />
    </div>
  );
}

function ResourceEntryPage({ entry, ctx, onNavigate }: {
  entry: Extract<ReferenceEntry, { kind: 'resource' }>;
  ctx: GuideRulesContext;
  onNavigate: (section: GuideSection, heading: string) => void;
}) {
  const facts = resourceReferenceFacts(entry.resource, ctx);

  return (
    <div className="ref-entry">
      <div className="ref-hero">
        <div className="ref-hero-art ref-hero-art-icon">
          <Icon name={`resource-${entry.resource.toLowerCase()}`} size={48} />
        </div>
        <div className="ref-hero-copy">
          <div className="ref-hero-eyebrow">
            <span>{facts.eraLabel}</span>
            <span>{facts.kindLabel}</span>
          </div>
          <h2 className="ref-entry-title">{entry.name}</h2>
          <p className="ref-entry-lead">{facts.lead}</p>
        </div>
      </div>

      <dl className="ref-stats" aria-label={`${entry.name} stats`}>
        {facts.depositGoldPerTurn !== null ? (
          <div className="ref-stat">
            <dt>Per deposit</dt>
            <dd className="ref-stat-value">{facts.depositGoldPerTurn} Gold / turn (no {entry.name})</dd>
          </div>
        ) : facts.extractionPerTurn !== null && (
          <div className="ref-stat">
            <dt>Per deposit</dt>
            <dd className="ref-stat-value">{facts.extractionPerTurn} {entry.name} / turn</dd>
          </div>
        )}
        {facts.improvementName && (
          <div className="ref-stat">
            <dt>Improvement</dt>
            <dd className="ref-stat-value">{facts.improvementName}</dd>
          </div>
        )}
        {facts.outputPerTurn !== null && (
          <div className="ref-stat">
            <dt>Output</dt>
            <dd className="ref-stat-value">{facts.outputPerTurn} {entry.name} / turn</dd>
          </div>
        )}
        {facts.unitCostRange && (
          <div className="ref-stat">
            <dt>Unit cost</dt>
            <dd className="ref-stat-value">{facts.unitCostRange}</dd>
          </div>
        )}
      </dl>

      <div className="ref-connections">
        {facts.revealedBy && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Revealed by</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.revealedBy} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.producedBy && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Made by</span>
            <div className="ref-conn-list">
              <LinkChip link={facts.producedBy} onNavigate={onNavigate} />
            </div>
          </div>
        )}
        {facts.recipeUses.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Recipe inputs</span>
            <div className="ref-conn-list">
              {facts.recipeUses.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.usedToMake.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Used to make</span>
            <div className="ref-conn-list">
              {facts.usedToMake.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.usedByBuildings.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Used by buildings</span>
            <div className="ref-conn-list">
              {facts.usedByBuildings.map((b) => <LinkChip key={b.heading} link={b} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.usedByUnits.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Used by units</span>
            <div className="ref-conn-list">
              {facts.usedByUnits.map((u) => <LinkChip key={u.heading} link={u} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
        {facts.ruleLinks.length > 0 && (
          <div className="ref-conn-group">
            <span className="ref-conn-label">Rules</span>
            <div className="ref-conn-list">
              {facts.ruleLinks.map((r) => <LinkChip key={r.heading} link={r} onNavigate={onNavigate} />)}
            </div>
          </div>
        )}
      </div>

      <HistoryArticle article={entry.article} />
    </div>
  );
}

function GenericEntryPage({ entry }: { entry: Extract<ReferenceEntry, { kind: 'people' | 'city' }> }) {
  if (entry.kind === 'people') {
    return (
      <div className="ref-entry ref-entry-plain">
        <PeopleReading people={entry.people} />
      </div>
    );
  }
  return (
    <div className="ref-entry ref-entry-plain">
      <HistoryArticle article={entry.article}>
        <p><b>In the game.</b> {entry.city} is one of the city names for {FACTION_INFO[entry.people].name}.</p>
      </HistoryArticle>
    </div>
  );
}

export function GuideReference({ pageRef }: { pageRef: RefObject<HTMLDivElement | null> }) {
  const ctx = useGuideContext();
  const heading = useGuide((s) => s.heading);
  const category = useGuide((s) => s.category);
  const filter = useGuide((s) => s.filter);
  const setCategory = useGuide((s) => s.setCategory);
  const visit = useGuide((s) => s.visit);

  const navigate = (section: GuideSection, nextHeading: string) => {
    visit({ section, heading: nextHeading }, capturePagePosition(pageRef.current));
  };

  const openCategory = (cat: ReferenceCategory) => {
    visit({ section: 'history', heading: null, category: cat }, capturePagePosition(pageRef.current));
  };

  const entry = heading ? findReferenceEntry(heading, ctx) : undefined;
  if (entry) {
    const cat = entryCategory(entry);
    const catLabel = REFERENCE_CATEGORIES.find((c) => c.id === cat)?.label;
    return (
      <>
        <nav className="ref-breadcrumbs" aria-label="Reference location">
          <button type="button" className="ref-crumb" onClick={() => openCategory(cat ?? 'units')}>Reference</button>
          {cat && catLabel && (
            <>
              <span aria-hidden="true">/</span>
              <button type="button" className="ref-crumb" onClick={() => openCategory(cat)}>{catLabel}</button>
            </>
          )}
          {entry.kind === 'people' && (
            <>
              <span aria-hidden="true">/</span>
              <button type="button" className="ref-crumb" onClick={() => navigate('factions', entry.name)}>The peoples</button>
            </>
          )}
          {entry.kind === 'city' && (
            <>
              <span aria-hidden="true">/</span>
              <button type="button" className="ref-crumb" onClick={() => navigate('history', `History of ${FACTION_INFO[entry.people].name}`)}>
                {FACTION_INFO[entry.people].name}
              </button>
            </>
          )}
          <span aria-hidden="true">/</span>
          <span className="ref-crumb-current">{entry.name}</span>
        </nav>
        {entry.kind === 'unit' ? (
          <UnitEntryPage key={entry.id} entry={entry} ctx={ctx} onNavigate={navigate} />
        ) : entry.kind === 'technology' ? (
          <TechEntryPage key={entry.id} entry={entry} ctx={ctx} onNavigate={navigate} />
        ) : entry.kind === 'building' || entry.kind === 'wonder' ? (
          <BuildingEntryPage key={entry.id} entry={entry} ctx={ctx} onNavigate={navigate} />
        ) : entry.kind === 'resource' ? (
          <ResourceEntryPage key={entry.id} entry={entry} ctx={ctx} onNavigate={navigate} />
        ) : (
          <GenericEntryPage key={entry.id} entry={entry} />
        )}
      </>
    );
  }

  const rawItems = categoryEntries(category, ctx);
  const filtered = category === 'units' && filter !== 'all'
    ? rawItems.filter((e): e is Extract<ReferenceEntry, { kind: 'unit' }> => {
        if (e.kind !== 'unit') return false;
        if (filter === 'Unique') return !!e.people;
        if (e.people) return false;
        const cls = unitClass(e.unit);
        if (filter === 'Civilian') return cls === null;
        return cls === filter;
      })
    : category === 'technologies' && filter !== 'all'
      ? rawItems.filter((e) => e.kind === 'technology' && String(e.eraTier) === filter)
      : category === 'buildings' && filter !== 'all'
        ? rawItems.filter((e): e is Extract<ReferenceEntry, { kind: 'building' }> => e.kind === 'building' && matchesBuildingFilter(e, filter, ctx.industry))
        : rawItems;

  const standardUnits = category === 'units'
    ? filtered.filter((e): e is Extract<ReferenceEntry, { kind: 'unit' }> => e.kind === 'unit' && !e.people)
    : [];
  const uniqueUnits = category === 'units'
    ? filtered.filter((e): e is Extract<ReferenceEntry, { kind: 'unit' }> => e.kind === 'unit' && !!e.people)
    : [];

  const renderGrid = (items: ReferenceEntry[]) => (
    <div className="ref-grid">
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          className="ref-card"
          onClick={() => navigate('history', item.id)}
        >
          <span className="ref-card-thumb"><EntryThumb entry={item} size={46} /></span>
          <span className="ref-card-body">
            <span className="ref-card-name">{item.name}</span>
            <span className="ref-card-sub">{entrySubline(item, ctx)}</span>
          </span>
        </button>
      ))}
    </div>
  );

  const bFilters = category === 'buildings' ? buildingTypeFilters(ctx.industry) : null;

  return (
    <div className="ref-directory">
      <p className="ref-intro">Look up any unit, technology, building, world wonder or resource.</p>
      <div className="ref-tabs" role="tablist" aria-label="Reference categories">
        {REFERENCE_CATEGORIES.map((c) => {
          const count = categoryEntries(c.id, ctx).length;
          return (
            <button
              key={c.id}
              type="button"
              role="tab"
              aria-selected={category === c.id}
              className="ref-tab"
              onClick={() => setCategory(c.id)}
            >
              {c.label} <span className="ref-tab-count">{count}</span>
            </button>
          );
        })}
      </div>

      {category === 'units' && (
        <div className="ref-filters" role="group" aria-label="Filter units by class">
          {UNIT_CLASS_FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-pressed={filter === f.id}
              className="ref-filter"
              onClick={() => setCategory('units', f.id)}
            >
              {f.label}
            </button>
          ))}
        </div>
      )}

      {category === 'technologies' && (
        <div className="ref-filters" role="group" aria-label="Filter technologies by era">
          {TECH_ERA_FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-pressed={filter === f.id}
              className="ref-filter"
              onClick={() => setCategory('technologies', f.id)}
            >
              {f.label}
            </button>
          ))}
        </div>
      )}

      {bFilters && (
        <div className="ref-filters" role="group" aria-label="Filter buildings by type">
          {bFilters.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-pressed={filter === f.id}
              className="ref-filter"
              onClick={() => setCategory('buildings', f.id)}
            >
              {f.label}
            </button>
          ))}
        </div>
      )}

      {category === 'units' ? (
        <>
          {standardUnits.length > 0 && groupByEra(standardUnits).map((group) => (
            <section key={group.era} className="ref-era-group">
              <h3>{group.label}</h3>
              {renderGrid(group.items)}
            </section>
          ))}
          {uniqueUnits.length > 0 && (
            <section className="ref-era-group">
              <h3>Unique units</h3>
              {renderGrid(uniqueUnits)}
            </section>
          )}
        </>
      ) : category === 'technologies' || category === 'buildings' ? (
        groupByEra(filtered.filter((e): e is Extract<ReferenceEntry, { kind: 'technology' | 'building' }> => e.kind === 'technology' || e.kind === 'building')).map((group) => (
          <section key={group.era} className="ref-era-group">
            <h3>{group.label}</h3>
            {renderGrid(group.items)}
          </section>
        ))
      ) : (
        <section className="ref-era-group">
          {renderGrid(filtered)}
        </section>
      )}
    </div>
  );
}
