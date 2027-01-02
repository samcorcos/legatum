// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { createRoot } from 'react-dom/client';
import { act } from 'react';
import { expect, it } from 'vitest';
import { missionTree } from '../missions/catalog';
import { PEOPLE_HISTORY } from '../peopleHistory';
import { FACTION_INFO, RULES, WORK_RADIUS, TILE_GOLD_BASE, TILE_GOLD_PER_TILE, tileRingPercent, eraWords } from '../data';
import { TREATY_DEFINITION, allianceTerms } from '../treaties';
import { eraResource } from '../resources';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { GUIDE_SECTIONS, GuideContent } from './GuideContent';

it('distinguishes routine plans from situational advice', () => {
  const controls = renderToStaticMarkup(<GuideContent section="controls" />);
  expect(controls).toContain('Its routine recommendations draw on a strong AI empire’s plan; other tips react to what is happening on your map.');
  expect(controls).toContain('If the problem is still there, the same advice can come back later, with a longer wait each time.');
});

it('says that a new game or a saved file asks before replacing the saved game', () => {
  const controls = renderToStaticMarkup(<GuideContent section="controls" />);
  expect(controls).toContain('Starting a new game or opening a saved file asks before replacing your saved game.');
});

it('explains Peace, Alliance and War with Gold costs from the core snapshot', () => {
  const start = renderToStaticMarkup(<GuideContent section="start" />);
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  const plainTurns = turns.replace(/<[^>]*>/g, '');
  const terms = allianceTerms();
  expect(start).toContain('Other teams start at Peace, with closed borders');
  expect(plainTurns).toContain(`Each empire pays ${terms.upkeep} Gold a turn for each city of the smallest empire in the Alliance`);
  expect(plainTurns).toContain('The Inca pay nothing, but their cities still count toward the other side’s price.');
  expect(turns).toContain(`For its first ${terms.protectedTurns} turns an Alliance is protected: leaving inside that window costs ${terms.breachCost} Gold and is a betrayal`);
  expect(turns).toContain('Declaring War on an ally is always a betrayal');
  expect(turns).toContain(`A betrayed team won’t ally with the betrayer for ${terms.betrayalTurns} turns`);
  expect(turns).toContain('While the record lasts, other AI empires ask more for an Alliance and won’t lend the betrayer Gold. They ignore it if they haven’t met the betrayed empire, are at War with it, or it is close to winning or the coalition’s target. They also overlook it when the betrayer is helping to stop a leader.');
  expect(turns).toContain(`starts a ${RULES.treaty.guaranteeTurns}-turn truce`);
  expect(plainTurns).toContain('Diplomacy lists the empires you have met, and says what each would agree to now.');
  expect(plainTurns).toContain('To buy or sell goods, open Trade and choose a material or Food.');
  // The windows the sections replaced, and the close view, which is called Tactical.
  for (const section of GUIDE_SECTIONS) expect(renderToStaticMarkup(<GuideContent section={section.id} />), section.id).not.toMatch(/Quick deals|Cities overview|Cities screen|Relations tab|Lump Gold/);
  expect(cities).toContain('After you have researched every technology');
  expect(start + turns).not.toMatch(/Every other team is at war|no diplomacy|Pact|trust|exit notice/);
});

it('defines Peace, Alliance and War in one line each, before the detailed rules', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  const ladder = turns.indexOf('guide-ladder');
  expect(ladder).toBeGreaterThan(turns.indexOf('Diplomacy: Peace, Alliance or War'));
  expect(ladder).toBeLessThan(turns.indexOf('At Peace you need an Alliance or Open Borders'));
  for (const kind of ['Peace', 'Alliance', 'War'] as const) expect(turns).toContain(`<b>${kind}</b> ${TREATY_DEFINITION[kind]}`);
});

it('keeps surprise-war attacks this turn distinct from next-turn alliance betrayal', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  expect(turns).toContain('Declaring War while at Peace is a surprise war. It starts at once. Your units can attack this turn if they can reach the target.');
  expect(turns).toContain('Declaring War on an ally is always a betrayal. It takes effect next turn');
});

it('explains population as territory and the way cities claim land', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Population is territory');
  expect(cities).toContain('filling each ring');
  expect(cities).toContain(`only works tiles within ${WORK_RADIUS} tiles`);
  expect(cities).toContain('Code of Laws');
  expect(cities).toContain('Select a city, choose Buy a tile, then click a highlighted tile on the map');
  expect(cities).toContain('in any order');
  expect(cities).toContain(`A tile costs ${TILE_GOLD_BASE} Gold, plus ${TILE_GOLD_PER_TILE} Gold for each tile the city has gained`);
  expect(cities).toContain(`Tiles in the second ring cost ${tileRingPercent(2)}% of that, and tiles in the third ring ${tileRingPercent(3)}%`);
  expect(cities).toContain('shared with buying units and buildings');
  expect(cities).not.toContain('Once you know Code of Laws, the price');
  expect(cities).not.toContain('border growth');
});

it('uses the generated Library, Agoge and resource-specific Deep Mine rules', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(RULES.factionBuildingStats.Athens.Library.yields.production).toBe(0);
  expect(RULES.factionBuildingStats.Athens.Library.yields.science).toBeGreaterThan(0);
  expect(cities).toContain(`Writing (${RULES.buildingNames.Library} for Science)`);
  expect(cities).toContain(`Sparta’s ${RULES.buildingNames.Agoge}`);
  const mine = RULES.improvements.forResource;
  expect(cities).toContain(`+${mine.Copper.upgradeYields.gold} Gold on Copper`);
  expect(cities).toContain(`+${mine.Iron.upgradeYields.production} Production on Iron`);
  expect(cities).toContain(`+${mine.Coal.upgradeYields.production} Production on Coal`);
  expect(RULES.techCardEffects.Athens.IronWorking).toContain(`Mines upgrade: Deep Mine (+${mine.Copper.upgradeYields.gold} Gold on Copper, +${mine.Iron.upgradeYields.production} Production on Iron and Coal)`);
});

it('teaches the exported era curve, pre-Modern class bonus, Keshig upgrade and barbarian XP cap', () => {
  const combat = renderToStaticMarkup(<GuideContent section="combat" />);
  // The Guide gives one figure, so every step must be equal.
  expect(new Set(RULES.eraCurve.stepPercent).size).toBe(1);
  expect(combat).toContain(`The melee line grows about ${RULES.eraCurve.stepPercent[0]}% stronger each era.`);
  expect(combat).toContain(`before the ${eraWords(RULES.eraNames[RULES.triangleEndsAtEraTier]!)}`);
  expect(combat).toContain(`+${RULES.classBonusPercent}% of its strength`);
  expect(combat).toContain('bonus, so keep your counter units up to date.');
  expect(combat).not.toMatch(/two fights in three|class bonus is larger than one era|bites the same in every era|reliable only in the early eras/);
  expect(combat).toContain('Chivalry lets them upgrade Cataphracts to Keshigs.');
  expect(combat).toContain('The Keshig replaces the Knight.');
  expect(combat).toContain('next upgrade is a Cuirassier');
  expect(combat).toContain(`first promotion, at ${RULES.promotion.xp[0]} experience, and half experience after that`);
  expect(combat).toContain('A kill earns extra experience');
  expect(combat).not.toContain('A kill doubles the experience');
});

it('names every scoring category and the current-era research queue controls', () => {
  const victory = renderToStaticMarkup(<GuideContent section="victory" />);
  const controls = renderToStaticMarkup(<GuideContent section="controls" />);
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(victory).toContain('members’ scored missions and held rival original capitals');
  expect(victory).toContain('You lose points when you lose the city of a held mission or a held capital');
  expect(controls).toContain('Click a technology to switch your research path to it, with anything it needs queued ahead of it. Shift+click or click + to add it to your queue.');
  expect(controls).not.toContain('Shift+click researches');
  expect(cities).toContain('Clicking a new technology switches your research path to it; Shift+click or the card’s + button adds it (and anything it needs) to the end of your queue instead.');
  expect(cities).toContain('previews the path a click would switch to, and when it would finish. Hover its + button, or hold Shift, to preview adding it to your queue.');
  expect(cities).not.toContain('Each click on a new technology adds it to the end of the queue.');
  expect(cities).toContain('Once you know Education, a technology with this discount costs a further 5% less.');
  expect(cities).toContain('Electricity unlocks Stock Exchanges and adds 1 Science for each University and Research Lab.');
  expect(cities).toContain('Sailing (Coast embarkation), Currency (Markets)');
  expect(cities).toContain('The Aztecs skip Chivalry because they have no horses. They still research Horsemanship because it improves Pastures and Ranches.');
  expect(cities).toContain('Ballistics unlocks Field Cannons and gives ranged land units 1 more experience per shot at a unit.');
  expect(renderToStaticMarkup(<GuideContent section="combat" />)).toContain('Once you know Ballistics, a ranged land unit earns 1 more experience for each shot at a unit.');
});

it('explains how roads feed cities and when trade stops', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  const combat = renderToStaticMarkup(<GuideContent section="combat" />);
  expect(turns).toContain('Food a turn for 30 turns');
  expect(turns).toContain('Gold paid up front for Peace needs no road');
  expect(cities).toContain('automatically share half the Food left after feeding their people');
  expect(cities).toContain('Shared Food gets a 10% bonus. Railways raises it to 20% and Refrigeration to 30%');
  expect(combat).toContain('Food and trade can cross neutral territory without Open Borders');
});

it('locates city totals, next-tile yields, and city comparison', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Food, Production, Gold and Science per turn are always shown');
  expect(cities).toContain('“Next tile” under the bar gives that tile’s yield');
  expect(cities).toContain('Compare cities (C) opens the table');
});

it('starts with the capital build and says units cannot attack empires at Peace (G8)', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  expect(turns).toContain('Choose what it builds on turn 1');
  expect(turns).toContain('can’t attack another empire’s units or cities until one side declares War');
});

it('makes the full sound credits available inside the guide', () => {
  const credits = renderToStaticMarkup(<GuideContent section="credits" />);
  expect(credits).toContain('<summary>Full sound credits</summary>');
  expect(credits).not.toContain('audio/CREDITS.md');
  expect(credits).toContain('<summary>Open-source licences</summary>');
  expect(credits).not.toContain('Take-Two Interactive');
  expect(renderToStaticMarkup(<GuideContent section="turns" />)).toContain('Coming from other 4X games');
});

it('explains map resources, reveals and stockpiles (G11)', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Resources: strategic resources begin with Iron');
  expect(cities).toContain('The Ancient era has no resource requirements.');
  // The era table: era, resource, what uses it, and what reveals it.
  const text = (html: string) => html.replace(/<[^>]*>/g, '').trim();
  const rows = [...cities.matchAll(/<tr>(.*?)<\/tr>/g)].filter((m) => m[1].startsWith('<td')).map((m) => [...m[1].matchAll(/<td(?: [^>]*)?>(.*?)<\/td>/g)].map((c) => text(c[1])));
  expect(rows.map((r) => `${r[0]} ${r[1]}`)).toEqual(['Ancient None', 'Classical Iron', 'Medieval Iron', 'Renaissance Niter', 'Industrial Coal', 'Machine Age Oil', 'Electronic Age Oil', 'Modern Silicon', `Future ${eraResource(8)}`,
    'Forge (Germany’s Ruhr Foundry) 40 Iron · 20 Coal', 'Munitions Works 40 Niter · 20 Iron', 'Factory (upgrades a Forge) 50 Steel · 50 Coal', 'Chip Fab 50 Silicon · 30 Machines']);
  expect(rows[3]).toEqual(['Renaissance', 'Niter', 'Musketmen and Arquebusiers cost Munitions, from a Munitions Works, which turns Niter and Iron into them. Cuirassiers cost Steel', 'Gunpowder']);
  expect(rows[4][3]).toBe('Iron Working');
  expect(rows[0][3]).toBe('—');
  expect(rows[1][3]).toBe('Mining');
  expect(rows[5][2]).toContain('Biplanes');
  expect(rows[6][2]).toContain('Tanks and Fighters cost Machines and Oil. Infantry and Artillery cost Munitions. Bombers cost all three');
  expect(renderToStaticMarkup(<GuideContent section="combat" />)).toContain('A Bomber costs 30 Machines, 30 Munitions, 10 Oil. A Jet Fighter costs 30 Microchips, 10 Oil.');
  expect(cities).toContain('Walls, the Granary and Mill, Roadworks, world wonders and faction landmarks');
  expect(cities).toContain('It also costs the resources the new unit costs beyond the old one.');
  expect(cities).toContain('each improved deposit inside your borders gives 1 of its resource every turn, whether or not you work it. An unimproved deposit gives nothing.');
  expect(cities).toContain('Each thing you build costs its resources once. Only the buildings that make goods go on using them.');
  expect(cities).toContain('Switch the city to something else and you get them back.');
  expect(cities).toContain('Disbanding a unit gives nothing back.');
  expect(cities).not.toMatch(/\bidle until|unsupplied|\bspare\b|\blease/i);
  expect(cities).toContain('Every start has a Copper deposit two tiles away and a Medium Iron deposit three to five tiles away');
});

it('explains that the Mongols never have Walls and get cheaper horse-mounted units', () => {
  const combat = renderToStaticMarkup(<GuideContent section="combat" />);
  expect(combat).not.toContain('unless they capture');
  expect(combat).toContain('Mongol horse-mounted units cost 33% less Production and Gold.');
  expect(combat).toContain('The Mongols never build or upgrade Walls, in any era');
  expect(combat).toContain('a walled city they capture loses its Walls');
  expect(combat).not.toContain('buy no Siege before the Medieval era');
});

it('explains Germany’s Forge replacement and double deposits', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Ruhr Foundry replaces the Forge');
  expect(cities).toContain('German deposits give 2.');
  expect(cities).not.toContain('less move until Industrialization');
});

it('explains that a VP win means holding the target, and what resets it', () => {
  const victory = renderToStaticMarkup(<GuideContent section="victory" />);
  expect(victory).toContain('Winning · hold the target');
  expect(victory).toContain('only after it <b>holds</b> its target');
  expect(victory).toContain('10 turns in a row');
  expect(victory).toContain('goes back to zero');
  expect(victory).toContain('The last surviving team also wins');
  expect(victory).not.toMatch(/reach their target together/);
});

it('keeps the Guide free of the retired Mercenary Companies and thin levies', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  expect(turns).not.toContain('Mercenary Companies');
  expect(turns).not.toContain('Thin levies');
  expect(turns).not.toMatch(/tribute|Bought peace/i);
  expect(turns).toContain('Allies defend each other, and join wars by choice.');
  expect(turns).toContain('A Peace offer is between two teams');
  expect(turns).toContain('Making Peace on your own is not a betrayal');
  expect(turns).not.toContain('120%');
});

it('always shows the occupation lock', () => {
  const render = (experiments?: Record<string, unknown>) => {
    const original = useGame.getState().views;
    const originalSeat = useGame.getState().seat;
    useGame.setState({ seat: 0, views: [{ rule_experiments: experiments } as PlayerView] });
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<GuideContent section="combat" />));
    const html = host.innerHTML.replace(/&#x27;/g, "'").replace(/&amp;/g, '&');
    act(() => root.unmount());
    host.remove();
    useGame.setState({ views: original, seat: originalSeat });
    return html;
  };
  const on = render();
  expect(on).toContain('Occupation lock.');
  expect(on).toContain('stays as its garrison');
  expect(on).toContain('it cannot move, shoot, or disband');
  expect(on).toContain('The city makes nothing, builds nothing and buys nothing.');
  expect(on).toContain('as soon as you make Peace with the empire that owns the city');
  expect(on).not.toMatch(/at the defence ratio|scaled by the ratio|added up/);
});

it('words Switzerland’s tolls and interest the way the faction sheet does, with no maximum', () => {
  const guide = GUIDE_SECTIONS.map((s) => renderToStaticMarkup(<GuideContent section={s.id} />)).join(' ');
  expect(guide).toContain(`Each city earns +1 Gold for every ${RULES.swissTollPopulation} population. Every ${RULES.swissInterestThreshold} Gold in your treasury earns +1 Gold a turn in interest.`);
  expect(guide).not.toMatch(/complete pair|up to 5 Gold interest|one per 100 Gold held/);
});

it('explains India’s closer city spacing and nearby-city yield bonus in the faction guide', () => {
  const guide = renderToStaticMarkup(<GuideContent section="factions" />);
  const plainGuide = guide.replace(/<[^>]*>/g, '');
  const cityGuide = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(guide).toContain('Cities can be founded 3 tiles apart, closer than anyone else.');
  expect(guide).toContain('A city gains 5% Food and Production for every other Indian city within 5 tiles.');
  expect(plainGuide).toContain('Corruption cuts all four yields by 10% per tile beyond 4 from the capital.');
  expect(cityGuide).toContain('New cities must be at least four tiles from every existing city, allies’ cities included. India can found them three tiles apart.');
});

it('teaches missions as the way to score, and none of the scoring they replaced', () => {
  const doc = document.createElement('div');
  doc.innerHTML = renderToStaticMarkup(<GuideContent section="victory" />);
  const missions = doc.querySelector('[data-testid="guide-missions"]')!.textContent!;
  for (const part of ['Opening.', 'Beginning.', 'Deeds.', 'Scoring.', 'Prizes.', 'World wonders.']) expect(missions).toContain(part);
  expect(renderToStaticMarkup(<GuideContent section="cities" />)).not.toMatch(/Tribute/i);
  expect(FACTION_INFO.Inca.weakness).not.toMatch(/Tribute/i);
  expect(doc.textContent).not.toMatch(/Age card|World Ages|faction goal|Tribute|Humble the mighty/i);
});

it('lists the nine world wonders one per line, in era order', () => {
  const doc = document.createElement('div');
  doc.innerHTML = renderToStaticMarkup(<GuideContent section="victory" />);
  const lines = [...doc.querySelectorAll('[data-testid="guide-wonder-list"] li')].map(li => li.textContent ?? '');
  expect(lines.map(l => l.split(':')[0])).toEqual(['Ancient', 'Classical', 'Medieval', 'Renaissance', 'Industrial', 'Machine Age', 'Electronic Age', 'Modern', 'Future']);
  expect(lines[2]).toBe('Medieval: the Grand Canal (Guilds, +2 Gold, or +2 Food for the Inca).');
});

it('says barbarian guns fire over terrain once camps know Indirect Fire', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  expect(turns).toContain('Once half know Indirect Fire, their Howitzers and later guns fire over hills, forests and mountains at units they can see, like yours.');
});

it('speaks to a touch screen in touch words: no keys, no clicks, no hover', async () => {
  const { vi } = await import('vitest');
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), media: query, addEventListener() {}, removeEventListener() {} }));
  try {
    const combat = renderToStaticMarkup(<GuideContent section="combat" />).replace(/<[^>]*>/g, '');
    expect(combat).toContain('Tap an enemy in range to shoot it, or tap Ranged attack, then the target.');
    expect(combat).toContain('Tap an enemy to charge it');
    expect(combat).toContain('To shoot, tap Ranged attack, then a target');
    for (const section of GUIDE_SECTIONS.filter((s) => s.id !== 'credits')) {
      const html = renderToStaticMarkup(<GuideContent section={section.id} />);
      const text = html.replace(/<[^>]*>/g, '');
      expect(html, section.id).not.toContain('<kbd');
      expect(text, section.id).not.toMatch(/\bclick|Click|right-click|\bhover|Hover|Press [A-Z?]\b|Shift\+|\(\s*\)/);
    }
  } finally {
    vi.unstubAllGlobals();
  }
});

it('explains healing and Egypt’s research by the rules of the game being played', () => {
  const text = (industry?: boolean) => {
    useGame.setState({
      screen: industry === undefined ? 'title' : 'game',
      seat: 0,
      views: industry === undefined ? [] : [{ rule_experiments: { industry } } as PlayerView],
    });
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<>{GUIDE_SECTIONS.map((s) => <GuideContent key={s.id} section={s.id} />)}</>));
    const shown = host.textContent;
    act(() => root.unmount());
    host.remove();
    return shown;
  };
  const { screen, views, seat } = useGame.getState();
  try {
    expect(text()).toContain('Penicillin helps resting land units heal');
    const beta = text(true), standard = text(false);
    expect(beta).toContain('Penicillin helps resting land units heal 10 more in your territory and 5 more outside it.');
    expect(beta).toContain('Egypt can research Bronze Working and Assembly Line and use its Workshops and Factories for industry.');
    expect(beta).not.toMatch(/Replaceable Parts adds 5|it skips Bronze Working/);
    expect(standard).toContain('Replaceable Parts adds 5 outside your territory, and Mass Mobilisation adds 10 inside it.');
    expect(standard).toContain('it skips Bronze Working and its Workshop');
    expect(standard).not.toContain('Penicillin');
  } finally {
    useGame.setState({ screen, views, seat });
  }
});

it('says what a member that joins after the War has started does, and promises no button it may not have', () => {
  const victory = renderToStaticMarkup(<GuideContent section="victory" />);
  expect(victory).toContain('If you join after the coalition has gone to War, you declare War when your next turn ends, if you can. If you’re still at Peace at the end of that turn, you leave the coalition.');
  expect(victory).not.toContain('Declare War now');
});

it.each([false, true])('every related article has one destination with industry=%s', (industry) => {
  const { screen, views, seat } = useGame.getState();
  const host = document.createElement('div');
  const root = createRoot(host);
  try {
    useGame.setState({ screen: 'game', seat: 0, views: [{ rule_experiments: { industry } } as PlayerView] });
    act(() => root.render(<GuideContent section="history" />));
    const headings = [...host.querySelectorAll('h3')].map((h) => h.textContent);
    const titles = [...host.querySelectorAll('.history-related button')].map((b) => b.textContent);
    expect(titles).toContain('Bletchley Park');
    expect(titles.filter((title) => headings.filter((h) => h === title).length !== 1)).toEqual([]);
  } finally {
    act(() => root.unmount());
    useGame.setState({ screen, views, seat });
  }
});

it('explains combat through a mission from each people’s own tree', () => {
  const page = document.createElement('div');
  page.innerHTML = renderToStaticMarkup(<GuideContent section="history" />);
  for (const [people, article] of Object.entries(PEOPLE_HISTORY)) {
    const tree = missionTree(people as keyof typeof PEOPLE_HISTORY)!;
    const fights = tree.missions.filter(m => m.fights);
    const section = page.querySelector(`section[aria-label="${article.title}"]`)!;
    expect(section.textContent).toContain(`${fights.length} of ${tree.missions.length} missions require combat`);
    expect(fights.some(m => section.textContent?.includes(m.history))).toBe(true);
  }
  expect(page.textContent).toContain('Bern conquered Vaud');
});

it('explains when a support order repeats', () => {
  const combat = renderToStaticMarkup(<GuideContent section="combat" />);
  const controls = renderToStaticMarkup(<GuideContent section="controls" />);
  expect(combat).toContain('The order ends after two turns in a row in which the unit gives no support. Ranged fire against a garrisoned city does not count as support. Neither does a turn when attacks on the unit cut off all its support.');
  expect(controls).not.toContain('support lasts one turn');
});
