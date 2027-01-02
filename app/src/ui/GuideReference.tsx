import type { ReactNode, RefObject } from 'react';
import { FACTION_INFO, RULES, unitClass, unitStatsFor, UNIT_STATS } from '../data';
import type { TechId } from '../types';
import { buildingInGame } from '../buildingHistory';
import { resourceInGame } from '../resourceHistory';
import { techInGame } from '../technologyHistory';
import { FactionSeal } from '../brand/ornaments';
import { Amounts } from './Amounts';
import { Icon, YieldIcon } from './bits';
import { PeopleReading } from './GuideContent';
import { useGuideContext, type GuideRulesContext } from './guideContext';
import {
  REFERENCE_CATEGORIES,
  UNIT_CLASS_FILTERS,
  categoryEntries,
  entryArtUrl,
  entryCategory,
  findReferenceEntry,
  groupByEra,
  unitReferenceFacts,
  type ReferenceEntry,
  type UnitLink,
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
      return entry.people ? FACTION_INFO[entry.people].name : 'Building';
    case 'wonder':
      return 'World wonder';
    case 'technology': {
      const cost = (RULES.techs as Partial<Record<TechId, { cost: number }>>)[entry.tech]?.cost;
      return cost ? `${cost} Science` : entry.article.period;
    }
    case 'resource':
      return entry.article.period;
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

function LinkChip({ link, onNavigate }: { link: UnitLink; onNavigate: (section: GuideSection, heading: string) => void }) {
  return (
    <button type="button" className="ref-link-chip" onClick={() => onNavigate(link.section, link.heading)}>
      {link.img && <img src={link.img} alt="" width={24} height={24} />}
      {link.icon && <Icon name={link.icon} size={18} />}
      <span className="ref-link-chip-text">
        <span className="ref-link-chip-label">{link.label}</span>
        {link.sublabel && <span className="ref-link-chip-sub">{link.sublabel}</span>}
      </span>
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
                  <button key={m.heading} type="button" className="ref-inline-chip" onClick={() => onNavigate(m.section, m.heading)}>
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

function GenericEntryPage({ entry, ctx }: { entry: Exclude<ReferenceEntry, { kind: 'unit' }>; ctx: GuideRulesContext }) {
  if (entry.kind === 'people') {
    return (
      <div className="ref-entry ref-entry-plain">
        <PeopleReading people={entry.people} />
      </div>
    );
  }
  const art = entryArtUrl(entry, 256);
  const icon = art
    ? <img className="ref-entry-icon" src={art} alt="" width={56} height={56} />
    : entry.kind === 'resource'
      ? <Icon name={`resource-${entry.resource.toLowerCase()}`} size={32} />
      : undefined;
  let inGame: ReactNode;
  switch (entry.kind) {
    case 'technology':
      inGame = <p><b>In the game.</b> {techInGame(entry.tech, ctx.faction, ctx.industry, ctx.unlocks)}</p>;
      break;
    case 'building':
      inGame = <p><b>In the game.</b> {entry.people ? `${FACTION_INFO[entry.people].name}. ` : ''}{buildingInGame(entry.building, entry.people ?? ctx.faction, ctx.industry)}</p>;
      break;
    case 'wonder':
      inGame = <p><b>In the game.</b> {buildingInGame(entry.building, ctx.faction, ctx.industry)}</p>;
      break;
    case 'resource':
      inGame = <p><b>In the game.</b> {resourceInGame(entry.resource, ctx.faction, ctx.industry, ctx.known)}</p>;
      break;
    case 'city':
      inGame = <p><b>In the game.</b> {entry.city} is one of the city names for {FACTION_INFO[entry.people].name}.</p>;
      break;
  }

  return (
    <div className="ref-entry ref-entry-plain">
      <HistoryArticle article={entry.article} icon={icon}>
        {inGame}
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
        {entry.kind === 'unit'
          ? <UnitEntryPage key={entry.id} entry={entry} ctx={ctx} onNavigate={navigate} />
          : <GenericEntryPage key={entry.id} entry={entry} ctx={ctx} />}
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
