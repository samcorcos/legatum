import { RULES, TECH_NAME, resourceRevealedBy } from './data';
import { costRange } from './industry';
import { MACHINES_RULE, MICROCHIPS_RULE, MUNITIONS_RULE, STEEL_RULE, resourceUsers, supplyRuleText } from './resources';
import type { Faction, ManufacturedGood, Resource, SupplyKind, TechId } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the strategic resources and the goods made from them (#4839). They hold history only: what each one
 * does in the game comes from `resourceInGame`, so a change to the rules can't make an article wrong. What each source
 * supports is listed in docs/design/resource-history-sources.md and docs/design/technology-choices.md. */
export const RESOURCE_HISTORY: Partial<Record<SupplyKind, HistoryReading>> = {
  Iron: {
    title: 'History of Iron', place: 'Near East', period: 'From about 1200 BC',
    summary: 'Iron ore is easier to find than the copper and tin that make bronze, but iron is harder to smelt. For most of the Bronze Age it was rare and precious. The Egyptian king Tutankhamun, who died more than 3,300 years ago, was buried with an iron dagger. Its blade was hammered from a meteorite. From about 1200 BC, smiths in the Near East made much more iron from ore. The change took centuries. In time iron became the ordinary metal for tools and weapons.',
    sources: [
      { label: 'Journal of Archaeological Research: the spread of iron in the Near East', url: 'https://link.springer.com/article/10.1007/s10814-019-09129-6' },
      { label: 'Kiel University: the end of the Bronze Age and the first iron', url: 'https://www.tf.uni-kiel.de/matwis/amat/iss/kap_a/backbone/ra_2_1.html' },
      { label: 'American Geophysical Union: Tutankhamun’s iron dagger', url: 'https://eos.org/articles/pharaohs-iron-dagger-made-from-a-meteorite-study-confirms' },
      { label: 'The Irish Times: study of the dagger’s metal', url: 'https://www.irishtimes.com/news/world/middle-east/tutankhamun-s-dagger-made-with-iron-from-meteorite-1.2669891' },
    ],
  },
  Niter: {
    title: 'History of Niter', place: 'India, then Chile', period: '1700s to the First World War',
    summary: 'Niter, also called saltpetre, is the main ingredient of gunpowder. The others are charcoal and sulphur. In the 1700s Europe could not find enough of its own, so its trading companies competed to buy it in Bengal and Bihar. Later the largest supply was a similar mineral from the Atacama Desert. Chile won that land in a war, then supplied nitrates for farms and explosives around the world. In 1913 a factory at Oppau in Germany began to make ammonia using nitrogen from the air. After the First World War the new method spread, and Chile’s mines could not compete.',
    more: [
      'The ships carrying Chilean nitrate mattered as much as the mines. When the British navy cut Germany off from Chile during the First World War, German factories could already make ammonia. They used it to make nitric acid for explosives. The same chemical industry that supplied farmers could now supply an army under blockade.',
      'Legatum groups several sources of nitrogen under the name Niter. Chilean saltpetre was mainly sodium nitrate. A Haber–Bosch plant makes ammonia. In an Industry game the plant produces Niter, representing the ammonia that could replace imported nitrate.',
    ],
    sources: [
      { label: 'International Encyclopedia of the First World War: the nitrate blockade', url: 'https://encyclopedia.1914-1918-online.net/wp-content/uploads/2023/01/ams/958561/pdf/1914-1918-Online-nitrate-2014-10-08.pdf#page=2' },
      { label: 'Banglapedia: saltpetre', url: 'https://en.banglapedia.org/index.php/Saltpetre' },
      { label: 'Queen’s University: Indian saltpetre, 1700–1850', url: 'https://queensu.scholaris.ca/items/1bced4d8-4dc5-4409-966a-22fb5e353e97' },
      { label: 'Stanford University: the history of gunpowder, page 99', url: 'https://ojs.stanford.edu/ojs/index.php/herodotus/article/download/1376/1168/5764#page=105' },
      { label: 'Science History Institute: the nitrate trade', url: 'https://www.sciencehistory.org/stories/magazine/dirty-business/' },
      { label: 'Nobel Prize: Carl Bosch and the Oppau works', url: 'https://www.nobelprize.org/prizes/chemistry/1931/bosch/biographical/' },
    ],
  },
  Coal: {
    title: 'History of Coal', place: 'Britain', period: 'From the 1700s',
    summary: 'For most of history, iron makers burned charcoal, which is made from wood. In 1709 Abraham Darby smelted iron at Coalbrookdale in England with coke, which is made from coal. Deep coal mines had another problem: they filled with water. In 1712 Thomas Newcomen built a steam engine near Dudley Castle that pumped the water out. It burned coal to help miners dig more coal. More than 100 of his engines were built during his lifetime. This was the first practical steam engine with a piston, and coal became the fuel of the Industrial Revolution.',
    more: [
      'People in Roman Britain already burned coal. Archaeologists have found it at metalworking sites and beside heating systems under floors. What changed centuries later was how much coal people could move and burn. Canals and railways carried it to more buyers. Britain used about 20 million tonnes in 1820 and 160 million in 1900.',
      'In Legatum you can see a coalfield before you can build a steam engine. That gives you time to decide whether to settle there. The game also uses one fuel for jobs that once took different fuels. Charcoal came from wood, so iron makers could use it even where there was no coal seam.',
    ],
    related: ['History of Steam Power', 'History of the Factory'],
    sources: [
      { label: 'Britannia: coal at Roman sites in England and Wales', url: 'https://www.cambridge.org/core/journals/britannia/article/abs/provenance-of-coals-from-roman-sites-in-england-and-wales/F99A11A465B51B13EDC76BD26C11C1CB' },
      { label: 'Our World in Data: coal use in Britain', url: 'https://ourworldindata.org/london-air-pollution' },
      { label: 'Environment & Society Portal: coke in blast furnaces', url: 'https://www.environmentandsociety.org/tools/keywords/coke-blast-furnaces' },
      { label: 'EBSCO: the invention of coke smelting', url: 'https://www.ebsco.com/research-starters/history/invention-coke-smelting' },
      { label: 'Institution of Mechanical Engineers: Newcomen’s engines', url: 'https://imeche.org/news/news-article/raising-water-by-fire' },
      { label: 'Science Museum: the engine of 1712', url: 'https://blog.sciencemuseum.org.uk/a-new-age/' },
    ],
  },
  Oil: {
    title: 'History of Oil', place: 'Pennsylvania and Persia', period: 'From 1859',
    summary: 'People once skimmed oil from pools on the ground. In 1859 Edwin Drake drilled for it near Titusville in Pennsylvania, and struck oil 69 feet (21 metres) down. In those years oil was wanted mostly for lamps. Later it became a fuel for engines. Before the First World War the British navy began to change its ships from coal to oil. Britain had plenty of coal, but had to bring its oil from abroad. In 1914 its government bought control of the Anglo-Persian Oil Company, to be sure of fuel for the navy.',
    sources: [
      { label: 'American Society of Mechanical Engineers: Drake’s well', url: 'https://www.asme.org/about-asme/engineering-history/landmarks/40-drake-oil-well' },
      { label: 'Library of Congress: history of the oil industry', url: 'https://guides.loc.gov/oil-and-gas-industry/history' },
      { label: 'Pennsylvania Magazine of History and Biography: early oil refining', url: 'https://journals.psu.edu/pmhb/article/download/62910/61916/71415' },
      { label: 'Encyclopaedia Iranica: Anglo-Persian Oil Company', url: 'https://iranicaonline.org/articles/anglo-persian-oil-company' },
      { label: 'Encyclopedia.com: British Petroleum Company', url: 'https://www.encyclopedia.com/books/politics-and-business-magazines/british-petroleum-company-plc-0' },
      { label: 'Penn State: the navy’s change from coal to oil', url: 'https://www.e-education.psu.edu/egee120/node/515' },
    ],
  },
  Silicon: {
    title: 'History of Silicon', place: 'United States', period: 'From 1954',
    summary: 'Silicon is the second most common element in the Earth’s crust, after oxygen. Sand and most rocks contain it. Electronics need it extremely pure. The first transistors were made of germanium, which stopped working well when it grew hot. In 1954 Texas Instruments began to sell silicon transistors, which could stand far more heat. Silicon for chips is melted in pots made from very pure quartz. Quartz that pure forms in few places. One of them is Spruce Pine in North Carolina. A Silicon deposit in the game stands for quartz like this.',
    more: [
      'A chip maker needs silicon in a very particular form. A small crystal, called a seed, touches molten silicon. As a machine slowly draws the seed upwards, more silicon solidifies on it. A single large crystal grows. Workers slice it into thin discs called wafers on which the circuits will be built.',
      'Quartz has two jobs here. Manufacturers can extract silicon from it. They also need exceptionally pure quartz to make the vessel that holds the melt. This second use explains why a place like Spruce Pine matters even though ordinary sand is plentiful.',
    ],
    sources: [
      { label: 'Semiconductor Industry Association: growing and slicing a crystal', url: 'https://www.semiconductors.org/wp-content/uploads/2024/08/SIA-Comments-on-ANPRM-Sec.-5949-FINAL.pdf#page=3' },
      { label: 'Royal Society of Chemistry: silicon', url: 'https://periodic-table.rsc.org/element/14/silicon' },
      { label: 'Computer History Museum: silicon transistors, 1954', url: 'https://www.computerhistory.org/siliconengine/silicon-transistors-offer-superior-operating-characteristics/' },
      { label: 'IEEE Spectrum: the first silicon transistors', url: 'https://spectrum.ieee.org/the-lost-history-of-the-transistor' },
      { label: 'North Carolina Geological Survey: high-purity quartz', url: 'https://www.deq.nc.gov/about/divisions/energy-mineral-and-land-resources/nc-geological-survey/mineral-resources/high-purity-quartz' },
      { label: 'US Geological Survey: high-purity quartz', url: 'https://pubs.usgs.gov/periodicals/mcs2025/mcs2025-quartz.pdf' },
    ],
  },
  Steel: {
    title: 'History of Steel', place: 'Britain', period: 'From 1856',
    summary: 'Steel is iron with a small, controlled amount of carbon in it. For centuries it was slow and costly to make. In the early 1800s it was still used mainly for knives and cutting tools. In 1856 Henry Bessemer described a faster way. He blew air through melted iron, and the air burned off the carbon and other impurities. The burning gave off enough heat to keep the metal liquid, so it needed no extra fuel. Steel became cheap enough for rails, bridges and ships.',
    sources: [
      { label: 'Smithsonian Institution: The Beginnings of Cheap Steel', url: 'https://gutenberg.org/cache/epub/29633/pg29633-images.html' },
      { label: 'Lumen Learning: steel production', url: 'https://courses.lumenlearning.com/suny-worldhistory/chapter/25-4-3-steel-production/' },
      { label: 'Linda Hall Library: Henry Bessemer', url: 'https://www.lindahall.org/about/news/scientist-of-the-day/henry-bessemer/' },
      { label: 'Kiel University: the Bessemer process', url: 'https://www.tf.uni-kiel.de/matwis/amat/iss/kap_a/backbone/ra_5_3.html' },
    ],
  },
  Munitions: {
    title: 'History of Munitions', place: 'Britain', period: 'First World War',
    summary: 'Munitions are the shells, cartridges and explosives that an army uses up as it fights. In 1915 British guns in France ran short of shells. The government set up a Ministry of Munitions, which built factories of its own. The largest was at Gretna, on the border of Scotland and England. It made cordite, the explosive that fires a shell from a gun. Almost 12,000 women worked there. Some of them mixed a dangerous paste by hand. The writer Arthur Conan Doyle visited and called it “the devil’s porridge”.',
    sources: [
      { label: 'Scotland’s People: the Gretna factory', url: 'https://www.scotlandspeople.gov.uk/article/devils-porridge-and-munitionettes' },
      { label: 'Historic UK: the devil’s porridge', url: 'https://www.historic-uk.com/HistoryUK/HistoryofBritain/Devils-Porridge/' },
      { label: 'National Records of Scotland: women in munitions work', url: 'https://www.nrscotland.gov.uk/learning-and-events/first-world-war/the-munitionettes-and-the-work-of-women-in-the-first-world-war/' },
    ],
  },
  Machines: {
    title: 'History of Machines', place: 'Britain and the United States', period: 'About 1800 to 1913',
    summary: 'Screws were once cut by hand, and each was a little different. A nut made for one bolt would probably not fit another. Around 1800 Henry Maudslay built a lathe that cut the same thread every time. He then built machines for the naval dockyard at Portsmouth. They made pulley blocks for raising sails, and one warship needed almost 1,000 blocks. By 1808 the machines made almost all of them. In 1913 Henry Ford’s factory at Highland Park in Michigan began to build cars on a moving assembly line. Cars became much quicker and cheaper to make.',
    sources: [
      { label: 'Linda Hall Library: Henry Maudslay', url: 'https://www.lindahall.org/about/news/scientist-of-the-day/henry-maudslay/' },
      { label: 'Science Museum: Maudslay’s original lathe', url: 'https://collection.sciencemuseumgroup.org.uk/objects/co46284/henry-maudslays-original-screw-cutting-lathe-c-1800' },
      { label: 'Grace’s Guide: Portsmouth Block Mills', url: 'https://www.gracesguide.co.uk/Portsmouth_Block_Mills' },
      { label: 'University of Glasgow: block making at Portsmouth', url: 'https://eprints.gla.ac.uk/113726/1/113726.pdf' },
      { label: 'The Henry Ford: the assembly line', url: 'https://www.thehenryford.org/collections/explore/sets/detail/henry-ford-assembly-line' },
      { label: 'Ford Motor Company: Highland Park', url: 'https://corporate.ford.com/articles/history/highland-park.html' },
    ],
  },
  Microchips: {
    title: 'History of Microchips', place: 'United States', period: 'From 1958',
    summary: 'A microchip is a whole electronic circuit made on one small piece of material, usually silicon. In 1958 Jack Kilby of Texas Instruments built an early one, but its parts were joined by very fine wires. That was too slow for a factory. In 1959 Robert Noyce of Fairchild found a better way: metal lines laid on the chip itself. Chips could then be made in large numbers. In 1971 Intel put the main processor of a computer on one chip, the 4004. It held 2,300 transistors.',
    sources: [
      { label: 'Computer History Museum: Kilby’s circuit, 1958', url: 'https://www.computerhistory.org/siliconengine/all-semiconductor-solid-circuit-is-demonstrated/' },
      { label: 'Computer History Museum: Noyce’s design, 1959', url: 'https://www.computerhistory.org/siliconengine/practical-monolithic-integrated-circuit-concept-patented/' },
      { label: 'IEEE Spectrum: Kilby conceives the integrated circuit', url: 'https://spectrum.ieee.org/july-1958-kilby-conceives-the-integrated-circuit' },
      { label: 'Nobel Prize: the integrated circuit', url: 'https://www.nobelprize.org/uploads/2018/06/advanced-physicsprize2000-6.pdf' },
      { label: 'Computer History Museum: the microprocessor, 1971', url: 'https://www.computerhistory.org/siliconengine/microprocessor-integrates-cpu-function-onto-a-single-chip/' },
      { label: 'IEEE Spectrum: the Intel 4004', url: 'https://spectrum.ieee.org/chip-hall-of-fame-intel-4004-microprocessor' },
    ],
  },
};

const GOOD_RULE: Record<ManufacturedGood, string> = { Steel: STEEL_RULE, Munitions: MUNITIONS_RULE, Machines: MACHINES_RULE, Microchips: MICROCHIPS_RULE };
const isRaw = (kind: SupplyKind): kind is Resource => (RULES.supply.strategic as readonly string[]).includes(kind);

/** What a resource or good does in this game, from the live rules and the technologies the player knows. */
export function resourceInGame(kind: SupplyKind, faction: Faction | undefined, industry: boolean, known: readonly TechId[] = []): string {
  if (!isRaw(kind)) return `${GOOD_RULE[kind as ManufacturedGood]} Units that use ${kind} cost ${costRange(kind as ManufacturedGood)}.`;
  const tech = resourceRevealedBy(kind, industry);
  return `${tech ? `${TECH_NAME[tech]} reveals ${kind} on the map. ` : ''}${supplyRuleText(kind, faction, known, industry)} It is used by ${resourceUsers(kind, faction, industry)}.`;
}
