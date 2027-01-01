import { FACTIONS, availableToPlayer, buildingRequires, factionExcludedBuilding, itemDescription, itemName, itemSummary, techName } from './data';
import { industryBuildingRecipe } from './industry';
import type { BuildingKind, Faction } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the buildings (#4839), earliest eras first. They hold history only: what each one does in the
 * game comes from `buildingInGame`. What each source supports is listed in docs/design/building-history-sources.md. */
export const BUILDING_HISTORY: Partial<Record<BuildingKind, HistoryReading>> = {
  Granary: {
    title: 'History of the Granary', place: 'Dhra’, Jordan', period: 'About 11,300 years ago',
    summary: 'People stored wild grain long before farming was fully developed. At Dhra’, near the Dead Sea in Jordan, archaeologists found the remains of a round granary about 11,300 years old. It was built of stone and mud and was about 3 metres across. The floor was raised, so that air could move underneath and rats and mice could not easily get in. Traces of wild barley were found inside. It stood between buildings where people lived and prepared grain. Crops fully changed by farming came about 1,000 years later. The team that studied the site thinks that storing grain was an important step towards farming and village life.',
    sources: [
      { label: 'NBC News and the Associated Press: grain stored before farming', url: 'https://www.nbcnews.com/news/amp/wbna31495610' },
      { label: 'Scientific American: silos of the past', url: 'https://www.scientificamerican.com/blog/news-blog/silos-of-the-past-new-find-reveals-2009-06-24/' },
      { label: 'ScienceDaily and the University of Notre Dame: the oldest known granaries', url: 'https://www.sciencedaily.com/releases/2009/06/090623150619.htm' },
    ],
  },
  Workshop: {
    title: 'History of the Workshop', place: 'Deir el-Medina, Egypt', period: 'About 1157 BC',
    summary: 'The craftsmen who built the tombs of Egypt’s kings had a village of their own, Deir el-Medina, near Thebes. Egypt had no coins, so they were paid in grain, bread and beer. In the 29th year of King Ramesses III, about 1157 BC, their pay came late. They stopped work, walked out past the guard post and sat down behind a temple. “We are hungry!” they shouted. Officials handed out some grain, but it ran short again, and the men went on strike more than once. A scribe wrote it all down on papyrus. It is the earliest strike on record.',
    sources: [
      { label: 'Museo Egizio: the Strike Papyrus', url: 'https://collezionepapiri.museoegizio.it/en-GB/section/Papyrus-Collection/History-and-content/Highlights-Turin-Strike-Papyrus/' },
      { label: 'Guinness World Records: first recorded strike', url: 'https://guinnessworldrecords.com/world-records/first-recorded-strike' },
      { label: 'The Collector: the first labour strike', url: 'https://www.thecollector.com/ancient-egypt-worlds-first-labor-strike/' },
    ],
  },
  Market: {
    title: 'History of the Market', place: 'Rome', period: 'About AD 100 to 112',
    summary: 'Trajan’s Market is a large building of many floors, set into the side of a hill in Rome. The Emperor Trajan had it built between about AD 100 and 112, next to his new forum. The architect was probably Apollodorus of Damascus. It had more than a hundred rooms and a great hall with a vaulted roof. Many of the rooms look like Roman shops, which had wide doorways and small displays at the front. It is often called the first shopping centre. The museum there is less sure. Passages join the rooms from inside, so many of them may have been offices.',
    sources: [
      { label: 'Macquarie University: the Markets of Trajan', url: 'https://ancient-history-blog.mq.edu.au/cityOfRome/ZoeSimsMarket' },
      { label: 'Trajan’s Markets museum: the imperial era', url: 'https://www.mercatiditraiano.it/en/node/6917' },
      { label: 'Lumen Learning: the Forum and Markets of Trajan', url: 'https://courses.lumenlearning.com/suny-ncc-zeliart/chapter/early-empire-forum-and-markets-of-trajan/' },
    ],
  },
  Library: {
    title: 'History of the Library', place: 'Nineveh, now in Iraq', period: '600s BC',
    summary: 'In the 600s BC King Ashurbanipal of Assyria built up a great library at Nineveh, now in northern Iraq. Its books were clay tablets, marked with the end of a reed. There were letters, legal texts, lists, medical texts and stories, such as the tale of the hero Gilgamesh. His soldiers took many tablets from Babylon and brought back scribes to work on them. In 612 BC enemies burned Nineveh and the library was buried. The fire may have helped to save it, because baked clay lasts longer. More than 30,000 tablets and pieces were dug up later and are now in the British Museum.',
    sources: [
      { label: 'National Geographic: the library at Nineveh', url: 'https://www.nationalgeographic.com/history/article/ancient-assyria-library-nineveh' },
      { label: 'British Museum: the Flood Tablet', url: 'https://artsandculture.google.com/asset/the-flood-tablet-relating-part-of-the-epic-of-gilgamesh/wQGL1dmyVmXRYA?hl=en' },
      { label: 'Livius: Nineveh', url: 'https://livius.org/articles/place/nineveh-mosul' },
    ],
  },
  Walls: {
    title: 'History of Walls', place: 'Jericho, in the West Bank', period: 'About 11,000 years ago',
    summary: 'About 11,000 years ago the people of Jericho built a stone tower, joined to a wall beside their village. They had only recently settled in one place. The tower is more than 8 metres high, with a staircase inside. Building it would have taken a hundred men more than a hundred days. Archaeologists first thought that it was a defence against enemies or floods, but others found no sign of serious danger from either. One newer idea is about the sun. On the longest day of the year, the shadow of a nearby hill would have reached the tower first. Nobody knows for certain why it was built.',
    sources: [
      { label: 'Antiquity: the tower and the midsummer sunset', url: 'https://www.cambridge.org/core/product/CFB2B503980F9799B47B1154AA58932D/core-reader' },
      { label: 'National Geographic: the Tower of Jericho', url: 'https://www.nationalgeographic.com/history/article/110309-tower-of-jericho-summer-solstice-first-skyscraper-science-christ' },
    ],
  },
  ImperialDiwan: {
    title: 'History of the Imperial Diwan', place: 'Fatehpur Sikri, India', period: '1571 to about 1585',
    summary: 'In 1571 the Mughal emperor Akbar chose Fatehpur Sikri, near Agra in northern India, for his new capital. Its palace was built of red sandstone and had two halls where he met people. In the Diwan-i-Am, the hall of public audience, he sat on his throne, heard complaints and gave judgement. In the Diwan-i-Khas, the hall of private audience, he met officials and guests. A great pillar stands in the middle of that room, and walkways lead from it to a gallery along the sides. Akbar probably sat at the top. In the mid 1580s he left for Lahore, perhaps because water was short.',
    sources: [
      { label: 'University of Washington: Fatehpur Sikri', url: 'https://depts.washington.edu/silkroad/cities/india/fatehpur/fatehpur.html' },
      { label: 'History Hit: Fatehpur Sikri', url: 'https://www.historyhit.com/locations/fatehpur-sikri/' },
      { label: 'Live History India: a city in red sandstone', url: 'https://www.livehistoryindia.com/story/amazing-india/fatehpur-sikri/' },
    ],
  },
  Forge: {
    title: 'History of the Forge', place: 'Saugus, Massachusetts', period: '1640s to 1660s',
    summary: 'A forge turns raw iron into metal that a blacksmith can use. In the 1640s English colonists built one at Saugus in Massachusetts, beside a blast furnace. The furnace could burn day and night for months, and it made bars called pig iron. In the forge, workers heated these bars again and beat them under a huge iron weight. Water wheels lifted the weight and pumped the bellows. Archaeologists dug up one of these weights around 1950. It weighs about 500 pounds, or 230 kilograms. Some of the workers were Scottish soldiers taken prisoner in the English Civil War. The works lasted about twenty years.',
    sources: [
      { label: 'US National Park Service: Saugus Iron Works', url: 'https://www.nps.gov/sair/learn/historyculture/places.htm' },
      { label: 'Pennsylvania State University: the furnace and the forge', url: 'https://engr.psu.edu/mtah/essays/saugus.htm' },
      { label: 'Harvard Magazine: the birthplace of the American iron industry', url: 'https://www.harvardmagazine.com/museums-collections/america-iron-industry-innovation-industrial-revolution?page=all' },
    ],
  },
  Roadworks: {
    title: 'History of Roadworks', place: 'Persian Empire', period: 'About 500 BC',
    summary: 'The kings of Persia ruled many distant lands, so they needed good roads. The best known ran from Sardis, now in Turkey, to Susa, now in Iran. The Greek writer Herodotus made it about 2,500 kilometres long, with 111 stations where travellers could rest. He reckoned that the journey took ninety days. King Darius improved the road about 500 BC, but parts of it were probably much older. Most of it was packed earth and gravel, not stone. The king’s messengers rode in relays and changed to fresh horses on the way. A message could arrive in about nine days.',
    sources: [
      { label: 'Livius: the Royal Road', url: 'https://livius.org/articles/concept/royal-road' },
      { label: 'The Collector: the Persian Royal Road', url: 'https://www.thecollector.com/persian-royal-road-achaemenid-empire/' },
    ],
  },
  WallsOfConstantinople: {
    title: 'History of the Walls of Constantinople', place: 'Constantinople, now Istanbul', period: 'About 413 to 1453',
    summary: 'Constantinople was the capital of the Byzantine Empire. While Theodosius II was a young emperor, a new wall was built across the land side of the city. It was finished about 413. In 447 an earthquake brought down parts of it, at a time when the Huns were raiding nearby. The people of the city helped with the repairs, and an inscription says that they took only sixty days. A second, lower wall and a wide moat were added in front, and the towers were doubled to about 190. These defences held for centuries. In 1453 an Ottoman army broke through with the help of cannon.',
    sources: [
      { label: 'Livius: the Theodosian walls', url: 'https://livius.org/articles/place/constantinople-istanbul/constantinople-photos/constantinople-theodosian-walls' },
      { label: 'The Byzantine Legacy: the Theodosian walls', url: 'https://www.thebyzantinelegacy.com/theodosian-walls' },
    ],
  },
  YamRelayStation: {
    title: 'History of the Yam Relay Station', place: 'Mongol Empire', period: '1200s',
    summary: 'The Mongol Empire was so large that news needed a quick way to cross it. The answer was the yam, a chain of post stations along the main roads. It grew under Chinggis Khan’s son Ögedei. New rules about 1240 said that stations must keep horses, meals and helpers ready. They aimed to stop riders taking these from people nearby, but some still did. Stations were often 30 to 50 kilometres apart, and each had about twenty riders. Only travellers allowed by the rulers could use them, and they carried a pass called a payza. Too many people used the stations, and ordinary people had to bear the cost.',
    sources: [
      { label: 'Golden Horde Review: the Mongol postal organisation', url: 'https://journals.rcsi.science/2308-152X/article/view/349578' },
      { label: 'Clemson University: technology in the Mongol Empire', url: 'https://opentextbooks.clemson.edu/sciencetechnologyandsociety/chapter/technological-developments-in-the-mongol-empire/' },
    ],
  },
  Mill: {
    title: 'History of the Mill', place: 'Barbegal, near Arles in France', period: 'AD 100s',
    summary: 'In the 100s AD Roman engineers put sixteen water wheels on one hillside at Barbegal, near Arles in the south of France. The wheels stood in two rows of eight. An aqueduct brought water to the top, and it fell from each wheel to the next. The wheels turned stones that ground grain into flour. One estimate is 25 tonnes a day. Arles was a port, and scientists think that much of the flour was baked into hard biscuits for ships’ crews. The wooden parts are gone. The water had left a chalky crust on them, and it still shows their shape.',
    sources: [
      { label: 'Johannes Gutenberg University Mainz: the Barbegal mills', url: 'https://press.uni-mainz.de/the-hydraulics-of-the-worlds-first-industrial-plant-a-unique-construction-in-the-barbegal-water-mills/' },
      { label: 'Science Advances: the Barbegal mill deposits', url: 'https://pmc.ncbi.nlm.nih.gov/articles/PMC6124920' },
      { label: 'World Archaeology: Barbegal watermills', url: 'https://www.world-archaeology.com/features/france-barbegal-watermills/' },
    ],
  },
  Agoge: {
    title: 'History of the Agoge', place: 'Sparta', period: 'Ancient Greece',
    summary: 'In Sparta the city took boys from their families and brought them up. This training was called the agoge. A boy joined at seven and stayed in it until he was about thirty. The boys went barefoot, and by the age of twelve they had only one cloak a year. They made their beds from river reeds. They were kept a little hungry and were expected to steal. A boy who was caught was whipped, because he had done it badly. The training also taught them to obey, to keep silent and to say a lot in a few words. Only Sparta’s two royal families were excused.',
    sources: [
      { label: 'The Collector: the Spartan agoge', url: 'https://www.thecollector.com/spartan-agoge/' },
      { label: 'Xenophon: Constitution of the Lacedaemonians, chapter 2', url: 'https://www.perseus.tufts.edu/hopper/text?doc=Perseus%3Atext%3A1999.01.0210%3Atext%3DConst.%20Lac.%3Achapter%3D2' },
    ],
  },
  University: {
    title: 'History of the University', place: 'Cambridge, England', period: '1209 to 1231',
    summary: 'Cambridge University began with a quarrel in another town. In 1209 a woman died in Oxford, and the town hanged some scholars for it. Others fled, and some of them settled in Cambridge. At first they rented rooms in the town. Later they shared hostels, each with a master in charge. By 1226 they had a chancellor and regular courses. Students were usually only 14 or 15. They often caused trouble, and the townspeople charged them too much for rooms and meals. In 1231 King Henry III took the scholars under his protection and tried to stop landlords from cheating them.',
    sources: [
      { label: 'University of Cambridge: early records', url: 'https://www.cam.ac.uk/about-the-university/history/early-records' },
      { label: 'British History Online: the University of Cambridge', url: 'https://www.british-history.ac.uk/vch/cambs/vol3/pp150-166' },
      { label: 'Wonkhe: the University of Cambridge', url: 'https://wonkhe.com/blogs/higher-education-postcard-university-of-cambridge/' },
    ],
  },
  Bank: {
    title: 'History of the Bank', place: 'Amsterdam', period: '1609 to about 1820',
    summary: 'In the early 1600s merchants in Amsterdam were paid in coins from many places. Some coins were worn or had been clipped, so it was hard to know what they were worth. In 1609 the city opened its own bank, the Wisselbank. It took in sound coins, kept them safe and wrote each merchant’s balance in its books. Merchants could then pay one another by moving money between accounts, without handling coins. Bills of exchange worth 600 guilders or more had to be paid through the bank. The city stood behind it, so foreign merchants trusted it too. It lasted for more than 200 years.',
    sources: [
      { label: 'New Netherland Institute: the Exchange Bank of Amsterdam', url: 'https://newnetherlandinstitute.org/content/the-amsterdamsche-wisselbank-exchange-bank-of-amsterdam/' },
      { label: 'Federal Reserve Bank of Atlanta: the Bank of Amsterdam', url: 'https://fraser.stlouisfed.org/files/docs/historical/frbatl/wp/frbatl_wp_2005-16.pdf' },
    ],
  },
  MunitionsWorks: {
    title: 'History of the Munitions Works', place: 'Waltham Abbey, England', period: '1600s to 1900s',
    summary: 'Gunpowder was made at Waltham Abbey, near London, from the 1600s. A stream drove the mills, and alder trees grown there were burned to make charcoal, one of the three ingredients. The buildings stood far apart, so that one explosion would not set off the next. Boats carried the powder between them, because that was safer than bumpy roads. In the 1700s Philippa Walton, a widow with ten children, ran the business and made it one of the leading powder works in England. The government bought it in 1787. In the First World War more than 5,000 people worked there. The work there was kept secret for more than 200 years.',
    sources: [
      { label: 'Royal Gunpowder Mills: history', url: 'https://www.royalgunpowdermills.com/history' },
      { label: 'Royal Society: plan of a powder mill', url: 'https://pictures.royalsociety.org/image-rs-6129' },
      { label: 'Institution of Mechanical Engineers: the mills today', url: 'https://www.imeche.org/news/news-article/going-out-with-a-bang' },
    ],
  },
};

/** What a building does in this game, from the same live rules as its build card, in the viewer's own names. */
export function buildingInGame(building: BuildingKind, faction: Faction | undefined, industry: boolean): string {
  const item = { kind: 'Building', building } as const;
  if (faction && !availableToPlayer(faction, item, industry)) return `${factionExcludedBuilding(faction, building) ?? 'Your empire has no use for it, so you never build it'}.`;
  const own = itemName(item, faction);
  const text = itemDescription(item, faction, industry);
  const replaces = text.indexOf(`${own} replaces `); // a people's own piece: its text may open with another piece
  const tech = buildingRequires(building, industry);
  return [
    ...(own === itemName(item) || text.includes(own) ? [] : [`Your people build the ${own} instead`, itemSummary(item, faction, industry)]),
    ...(tech && !text.includes(`Needs ${techName(tech, industry)}`) ? [`Needs ${techName(tech, industry)}`] : []),
    ...(industry && industryBuildingRecipe(building) ? itemSummary(item, faction, industry).split(' · ').filter((line) => !text.includes(line)) : []),
    text.slice(Math.max(0, replaces)),
  ].map((line) => line.endsWith('.') ? line : `${line}.`).join(' ');
}

/** The buildings with an article that somebody can build in this game, earliest eras first. */
export const buildingsWithHistory = (industry: boolean): BuildingKind[] => (Object.keys(BUILDING_HISTORY) as BuildingKind[])
  .filter((building) => FACTIONS.some((faction) => availableToPlayer(faction, { kind: 'Building', building }, industry)));
