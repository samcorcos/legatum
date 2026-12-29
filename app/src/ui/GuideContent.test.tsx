// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { createRoot } from 'react-dom/client';
import { act } from 'react';
import { expect, it } from 'vitest';
import { DECADENCE_FOOD_RULE, RULES, UNIT_NAME, UNIT_STATS, WORK_RADIUS, TILE_GOLD_BASE, TILE_GOLD_PER_TILE, decadencePercent, tileRingPercent } from '../data';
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
  expect(plainTurns).toContain(`Each empire pays ${terms.upkeep} Gold per owned city each turn`);
  expect(turns).toContain(`For its first ${terms.protectedTurns} turns an Alliance is protected: leaving inside that window costs ${terms.breachCost} Gold and is a betrayal`);
  expect(turns).toContain('Declaring War on an ally is always a betrayal');
  expect(turns).toContain(`A betrayed team won’t ally with the betrayer for ${terms.betrayalTurns} turns`);
  expect(turns).toContain(`starts a ${RULES.treaty.guaranteeTurns}-turn truce`);
  expect(turns).toContain('Quick deals</b> in Diplomacy shows available prices for Open Borders, Peace and an Alliance');
  expect(cities).toContain('After you have researched every technology');
  expect(start + turns).not.toMatch(/Every other team is at war|no diplomacy|Pact|trust|exit notice/);
});

it('defines Peace, Alliance and War in one line each, before the detailed rules', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  const ladder = turns.indexOf('guide-ladder');
  expect(ladder).toBeGreaterThan(turns.indexOf('Diplomacy: Peace, Alliance or War'));
  expect(ladder).toBeLessThan(turns.indexOf('Peace keeps borders closed'));
  for (const kind of ['Peace', 'Alliance', 'War'] as const) expect(turns).toContain(`<b>${kind}</b> ${TREATY_DEFINITION[kind]}`);
});

it('keeps surprise-war attacks this turn distinct from next-turn alliance betrayal', () => {
  const turns = renderToStaticMarkup(<GuideContent section="turns" />);
  expect(turns).toContain('Declaring War while at Peace is a surprise war. It takes effect at once, so an attack ordered with it resolves the same turn.');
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
  expect(combat).toContain(`before the ${RULES.eraNames[RULES.triangleEndsAtEraTier]} era`);
  expect(combat).toContain(`+${RULES.classBonusPercent}% of its strength`);
  expect(combat).toContain('bonus, so keep your counter units up to date.');
  expect(combat).not.toMatch(/two fights in three|class bonus is larger than one era|bites the same in every era|reliable only in the early eras/);
  expect(combat).toContain(`next upgrade is a ${UNIT_NAME[UNIT_STATS.Cataphract.upgradesTo!]}`);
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
  expect(cities).toContain('hover a card to preview the path a click would switch to and when it would finish. Hover its + button, or hold Shift, to preview adding it to your queue.');
  expect(cities).not.toContain('Each click on a new technology adds it to the end of the queue.');
  expect(cities).toContain('Once you know Education, a technology another empire knows costs a further 5% less.');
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

it('explains map resources, reveals, supply and idle buildings and units (G11)', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Resources: strategic supply begins with Iron');
  expect(cities).toContain('The Ancient era has no resource requirements.');
  // The era table: era, resource, what uses it, and what reveals it.
  const text = (html: string) => html.replace(/<[^>]*>/g, '').trim();
  const rows = [...cities.matchAll(/<tr>(.*?)<\/tr>/g)].filter((m) => m[1].startsWith('<td')).map((m) => [...m[1].matchAll(/<td(?: [^>]*)?>(.*?)<\/td>/g)].map((c) => text(c[1])));
  expect(rows.map((r) => `${r[0]} ${r[1]}`)).toEqual(['Ancient None', 'Classical Iron', 'Medieval Iron', 'Renaissance Niter', 'Industrial Coal', 'Machine Age Oil', 'World War Oil', 'Modern Oil', `Future ${eraResource(8)}`]);
  expect(rows[3]).toEqual(['Renaissance', 'Niter', 'Musketmen and Arquebusiers use Munitions made from Niter and Coal. Cuirassiers use Steel', 'Gunpowder']);
  expect(rows[4][3]).toBe('Machinery');
  expect(rows[0][3]).toBe('—');
  expect(rows[1][3]).toBe('Iron Working');
  expect(rows[5][2]).toContain('Biplanes');
  expect(rows[6][2]).toContain('Fighters and Bombers use Machines');
  expect(renderToStaticMarkup(<GuideContent section="combat" />)).toContain('Each uses 1 Machines supply while it exists');
  expect(cities).toContain('Walls, the Granary and Mill, Roadworks, world wonders and faction landmarks');
  expect(cities).toContain('Upgrades keep any supply the new unit still needs and free the rest.');
  expect(cities).toContain('supplies 2 of its resource, whether or not you work it. Improved, it supplies 3 (a Mine, Saltpetre Works, Oil Well or Quartz Mine)');
  expect(cities).toContain('the newest go idle until supply returns');
  expect(cities).toContain('An idle unit fights 25% weaker');
  expect(cities).toContain('its city can’t start an upgrade of it that needs a resource');
  expect(cities).not.toMatch(/stockpile|refunded/i);
  expect(cities).toContain('Every start has a Copper deposit two tiles away and an Iron deposit three to five tiles away');
});

it('explains that the Mongols never have Walls and get cheaper horse-mounted units', () => {
  const combat = renderToStaticMarkup(<GuideContent section="combat" />);
  expect(combat).not.toContain('unless they capture');
  expect(combat).toContain('Mongol horse-mounted units cost 33% less Production and Gold.');
  expect(combat).toContain('The Mongols never build or upgrade Walls, in any era');
  expect(combat).toContain('a walled city they capture loses its Walls');
  expect(combat).not.toContain('buy no Siege before the Medieval era');
});

it('explains Germany’s Forge replacement and double supply', () => {
  const cities = renderToStaticMarkup(<GuideContent section="cities" />);
  expect(cities).toContain('Ruhr Foundry replaces the Forge');
  expect(cities).toContain('German deposits supply twice as much');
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

it('hides decadence by default and explains the opted-in rule from the core mirror', () => {
  const defaultVictory = renderToStaticMarkup(<GuideContent section="victory" />);
  expect(defaultVictory).not.toContain('Decadence');
  const original = useGame.getState().views;
  const originalSeat = useGame.getState().seat;
  useGame.setState({ seat: 0, views: [{ rule_experiments: { decadence_slope: 45 } } as PlayerView] });
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  act(() => root.render(<GuideContent section="victory" />));
  const victory = host.innerHTML.replace(/&#x27;/g, "'").replace(/&amp;/g, '&');
  act(() => root.unmount());
  host.remove();
  useGame.setState({ views: original, seat: originalSeat });
  expect(victory).toContain('<b>Decadence.</b>');
  for (const w of ['slows growth (smaller families)', 'Production (sloth)', 'Gold (luxury)', 'Science (complacency)']) expect(victory).toContain(w);
  expect(victory).toContain(`${decadencePercent(30, { decadenceSlope: 45 })}% at 30% ahead, ${decadencePercent(60, { decadenceSlope: 45 })}% at 60% ahead, ${decadencePercent(100, { decadenceSlope: 45 })}% at double the average and ${decadencePercent(200, { decadenceSlope: 45 })}% at triple`);
  expect(victory).toContain('The rate is in proportion to your lead, with no maximum: twice as far ahead, twice the rate.');
  expect(victory).not.toContain('never reaches');
  expect(victory).toContain('The same rate is taken from income that is not a city yield, such as Switzerland’s interest');
  expect(victory).toContain(DECADENCE_FOOD_RULE);
  expect(victory).toContain('a unit deserts each turn, and the treasury forecast warns you before it happens');
  expect(victory).not.toMatch(/share of your Gold income/);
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
  expect(on).toContain('it builds nothing and buys nothing');
  expect(on).toContain('as soon as you make Peace with the empire you took the city from');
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
  expect(doc.textContent).not.toMatch(/Age card|World Ages|faction goal|Tribute|Humble the mighty/i);
});

it('lists the nine world wonders one per line, in era order', () => {
  const doc = document.createElement('div');
  doc.innerHTML = renderToStaticMarkup(<GuideContent section="victory" />);
  const lines = [...doc.querySelectorAll('[data-testid="guide-wonder-list"] li')].map(li => li.textContent ?? '');
  expect(lines.map(l => l.split(':')[0])).toEqual(['Ancient', 'Classical', 'Medieval', 'Renaissance', 'Industrial', 'Machine Age', 'World War', 'Modern', 'Future']);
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
    useGame.setState({ seat: 0, views: industry === undefined ? [] : [{ rule_experiments: { industry } } as PlayerView] });
    const host = document.body.appendChild(document.createElement('div'));
    const root = createRoot(host);
    act(() => root.render(<>{GUIDE_SECTIONS.map((s) => <GuideContent key={s.id} section={s.id} />)}</>));
    const shown = host.textContent;
    act(() => root.unmount());
    host.remove();
    return shown;
  };
  const { views, seat } = useGame.getState();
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
    useGame.setState({ views, seat });
  }
});

/** The Guide beside a game started before missions were the standard. */
const oldGame = (section: 'victory' | 'turns', phone = false) => {
  const { views, seat } = useGame.getState();
  useGame.setState({ seat: 0, views: [{ rule_experiments: {} } as PlayerView] });
  const host = document.createElement('div'), root = createRoot(host);
  act(() => root.render(<GuideContent section={section} phone={phone} />));
  const html = host.innerHTML.replace(/&nbsp;/g, '\u00a0');
  act(() => root.unmount());
  useGame.setState({ views, seat });
  return html;
};

it('in a game started under the old scoring, says what scores there and teaches no missions', () => {
  const victory = oldGame('victory');
  expect(victory).toContain('members’ faction goals, scored Age cards, held rival original capitals, and held world wonders');
  expect(victory).not.toContain('guide-missions');
  expect(victory).not.toMatch(/Great deeds|scored missions/);
});

it('in a game started under the old scoring, explains Breach continuing eligibility after breaking Walls, capital/wonder exclusions, and Peace/rebuild resets', () => {
  const victory = oldGame('victory');
  expect(victory).toContain('Capture a city with Walls, or one whose Walls your team broke during this war');
  expect(victory).toContain('Breach and Humble the mighty count only captures made after the Age begins, and never a capital or wonder city.');
  expect(victory).toContain('For Breach, breaking a city’s Walls keeps it eligible for your team during the same war.');
  expect(victory).toContain('Capturing the city or signing Peace clears that remembered breach.');
  expect(victory).toContain('Rebuilding Walls also clears the remembered breach, though standing Walls still count.');
});

it('in a game started under the old scoring, teaches Age cards as prices: Pay, the seven kinds, 1 VP and 2 VP Ages, rising prices and public payments', () => {
  const victory = oldGame('victory');
  const doc = document.createElement('div');
  doc.innerHTML = victory;
  const text = (sel: string) => doc.querySelector(sel)?.textContent ?? '';
  const page = doc.textContent ?? '';
  expect(text('[data-testid="guide-age-cards"]')).toContain('One card per Age.');
  expect(page).toContain('A card is a price. Pay it and you keep its VP for good.');
  expect(page).toContain('Press Pay on the card in the Victory race.');
  expect(page).toContain('You can pay one Age card per turn.');
  expect(page).toContain('A card never expires. Its price can rise with each new Age. Once you start paying, the price stays fixed.');
  expect(page).toContain('Every payment is public.');
  expect(page).toContain('The cards of the Classical, Medieval, Renaissance, Industrial, Machine and World War Ages are worth 1 VP.');
  expect(page).toContain('The cards of the Modern and Future Ages are worth 2 VP and cost more.');
  expect(page).toContain('There are seven kinds of card. Five are paid:');
  const kinds = [...doc.querySelectorAll('[data-testid="guide-age-kinds"] li b')].map(b => b.textContent);
  expect(kinds).toEqual(['Tribute.', 'Treatise.', 'Triumph.', 'Levy.', 'Emigration.']);
  for (const li of doc.querySelectorAll('[data-testid="guide-age-kinds"] li')) expect(li.textContent).toContain('The risk:');
  expect(page).toContain('Breach. Capture a city with Walls');
  expect(page).toContain('For Humble the mighty, at 6–6–5 VP, the two leaders can score against each other. Neither can score against the team on 5 VP.');
  expect(page).toContain('Humble the mighty. Capture a city from an empire ahead of you on VP');
  expect(page).toContain('for 30 turns');
  // The older rules are gone: no card is held, and the cut kinds are not taught.
  const ages = page.slice(page.indexOf('One card per Age.'), page.indexOf('Original capitals'));
  expect(ages.length).toBeGreaterThan(500);
  for (const gone of ['Monument', 'Patrons', 'Prosperity', 'Frontier', 'Dominion', 'Veterans', 'hold the card', 'holding']) {
    expect(ages).not.toContain(gone);
  }
});

it('names the phone race page’s own tab for deals in both chapters, in a missions game and an older one', () => {
  const plain = (html: string) => html.replace(/<[^>]*>/g, '');
  const phone = (section: 'turns' | 'victory') => plain(renderToStaticMarkup(<GuideContent section={section} phone />));
  expect(phone('turns')).toContain('open the Victory race and tap Deals. Tap a price to open that deal.');
  expect(phone('turns')).not.toMatch(/Quick deals|Propose and Customize/);
  expect(phone('victory')).toContain('open Deals in the Victory race');
  expect(plain(oldGame('turns', true))).toContain('open the Victory race and tap Quick deals. Tap a price to open that deal.');
  expect(plain(oldGame('victory', true))).toContain('Quick deals is the Victory race’s third tab');
});
