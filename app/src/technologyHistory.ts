import { BUILDING_KINDS, UNIT_KINDS, availableToPlayer, buildingRequires, itemName, techCardEffectsFor, techHasBenefit, unitRequires } from './data';
import { revealedByTech } from './resources';
import { andList } from './rivalWin';
import type { Faction, TechId, TechUnlock } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the technologies (#4839), earliest eras first. They hold history only: what each one does in the
 * game comes from `techInGame`. What each source supports is listed in docs/design/technology-history-sources.md. */
export const TECHNOLOGY_HISTORY: Partial<Record<TechId, HistoryReading>> = {
  Irrigation: {
    title: 'History of Irrigation', place: 'Mesopotamia', period: 'Before 5000 BC to after 1000 BC',
    summary: 'Irrigation brings river water to fields through canals. In southern Mesopotamia, now part of Iraq, farmers relied on it for thousands of years. Near the ancient city of Eridu, archaeologists have mapped more than 200 main canals, some of them 9 kilometres long. More than 4,000 smaller canals carried the water on to the farms. People lived there from before 5000 BC until after 1000 BC. Then the Euphrates changed its course and the land dried out. Few people disturbed it afterwards, so the old canals can still be traced. They were probably never all in use at once.',
    sources: [
      { label: 'Antiquity: the canals of the Eridu region', url: 'https://www.cambridge.org/core/product/2B2BE82BACA8A2BEFCB4C43A140419C5/core-reader' },
      { label: 'Live Science: the canal network in Iraq', url: 'https://www.livescience.com/archaeology/massive-mesopotamian-canal-network-unearthed-in-iraq' },
    ],
  },
  BronzeWorking: {
    title: 'History of Bronze Working', place: 'Eastern Mediterranean', period: 'About 1320 BC',
    summary: 'Bronze is copper mixed with a little tin. It is harder than copper and easier to cast. Tin was rare, so people who wanted bronze often had to trade for it. About 1320 BC a merchant ship sank off Uluburun, on the coast of Turkey. It carried ten parts of copper to one part of tin, enough for 11 tonnes of bronze. That could have made swords for almost 5,000 soldiers. The ship also carried ivory, glass, ostrich eggshells and jewellery. It shows how far goods could travel in the Bronze Age, long before anyone used coins.',
    sources: [
      { label: 'Institute of Nautical Archaeology: the Uluburun shipwreck', url: 'https://nauticalarch.org/projects/uluburun-late-bronze-age-shipwreck-excavation/' },
      { label: 'Washington University in St. Louis: the ship’s metal', url: 'https://source.washu.edu/2022/11/findings-from-2000-year-old-uluburun-shipwreck-reveal-complex-trade-network/' },
      { label: 'Otago Daily Times: tin bronze and the shipwreck', url: 'https://www.odt.co.nz/life-and-style/the-mix/ancient-shipwreck-shows-historical-importance-of-tin-bronze-fi2malu7' },
    ],
  },
  Masonry: {
    title: 'History of Masonry', place: 'Egypt', period: 'About 4,700 years ago',
    summary: 'Masonry is building with cut stone. Egypt’s early kings were buried under low mounds with flat tops. About 4,700 years ago, King Djoser’s architect Imhotep tried something new at Saqqara. He set six of these shapes on top of one another, each smaller than the one below, and built them in stone. The result was the Step Pyramid, about 60 metres high. It was Egypt’s first pyramid and is often called the first large stone building in the world. It still stands, and it reopened to visitors in 2020 after 14 years of repairs.',
    sources: [
      { label: 'Al Jazeera and Reuters: the Step Pyramid reopens', url: 'https://www.aljazeera.com/news/2020/3/5/egypt-reopens-its-oldest-pyramid-after-14-year-restoration' },
      { label: 'Voice of America: the oldest monumental stone building', url: 'https://www.voanews.com/a/gallery_egypts-djoser-pyramid-reopens-after-restoration/6145736.html' },
      { label: 'National Geographic: from mounds to pyramids', url: 'https://www.nationalgeographic.com/history/article/giza-pyramids' },
    ],
  },
  Sailing: {
    title: 'History of Sailing', place: 'Red Sea, Egypt', period: 'About 4,500 years ago',
    summary: 'Ships let a kingdom fetch heavy goods from across the water. About 4,500 years ago, under King Khufu, Egyptians built a harbour at Wadi al-Jarf on the Red Sea. It had a stone jetty that now lies partly under water. Stone anchors show that many large ships used it. They brought copper and stone from Sinai. No other known sea harbour of this kind is as old, by more than 1,000 years. Archaeologists also found the oldest written papyri in Egypt there. One is the diary of an official who shipped limestone for the Great Pyramid.',
    sources: [
      { label: 'Archaeology Magazine: the world’s oldest port', url: 'https://archaeology.org/issues/january-february-2014/digs-discoveries/wadi-el-jarf-port-papyrus-khufu-cheops/' },
      { label: 'Live Science: the harbour and its papyri', url: 'https://www.livescience.com/28778-worlds-oldest-harbor-papyrus-khufu-cheops.html' },
    ],
  },
  Currency: {
    title: 'History of Currency', place: 'Lydia, now in Turkey', period: 'From the late 600s BC',
    summary: 'Before coins, traders often paid with pieces of precious metal and had to weigh them each time. In the late 600s BC the kingdom of Lydia began to make small lumps of metal to a fixed weight and stamp them with a mark. People could then count the money instead of weighing it. The first coins were electrum, a natural mix of two precious metals found in Lydia’s rivers. The mix varied, so nobody could be sure what a coin was worth. In the 500s BC King Croesus solved this with separate coins of pure metal.',
    sources: [
      { label: 'London Bullion Market Association: a Lydian electrum coin', url: 'https://www.lbma.org.uk/wonders-of-gold/items/lydian-electrum-coin' },
      { label: 'The Collector: the mint at Sardis', url: 'https://www.thecollector.com/ancient-city-sardis-gold-coinage/' },
    ],
  },
  Writing: {
    title: 'History of Writing', place: 'Mesopotamia', period: 'Before 3000 BC',
    summary: 'The earliest known writing comes from southern Mesopotamia, now part of Iraq. Before 3000 BC, officials in the city of Uruk pressed signs into soft clay tablets with a pointed tool. Most of the tablets were accounts, not stories. One lists rations for workers, with a sign of a person’s head and a bowl. The clay dried hard, so thousands of tablets have survived. The signs later became the wedge-shaped script called cuneiform. People used it for laws, letters and poems.',
    sources: [
      { label: 'Getty: where did writing come from?', url: 'https://www.getty.edu/news/where-did-writing-come-from/' },
      { label: 'Metropolitan Museum of Art: an early clay tablet', url: 'https://www.metmuseum.org/art/collection/search/327385' },
      { label: 'Cuneiform Digital Library Initiative: the first script', url: 'https://cdli.ox.ac.uk/wiki/doku.php?id=proto-cuneiform' },
    ],
  },
  Mathematics: {
    title: 'History of Mathematics', place: 'Babylonia and Egypt', period: 'From before 1600 BC',
    summary: 'The Babylonians wrote mathematics on clay tablets. The most famous tablet is called Plimpton 322 and was written before 1600 BC. It lists the sides of right-angled triangles in whole numbers, like 3, 4 and 5 but much larger. So the Babylonians knew the rule we name after Pythagoras long before he was born. Around 300 BC, Euclid taught at Alexandria in Egypt. His book, the Elements, put the rules of geometry in order and proved them. It was first printed in 1482 and has had more than 1,000 editions since.',
    sources: [
      { label: 'New York University: Plimpton 322', url: 'https://isaw.nyu.edu/exhibitions/before-pythagoras/items/plimpton-322/' },
      { label: 'University of St Andrews: Pythagoras’s theorem in Babylonia', url: 'https://mathshistory.st-andrews.ac.uk/HistTopics/Babylonian_Pythagoras/' },
      { label: 'University of St Andrews: Euclid', url: 'https://mathshistory.st-andrews.ac.uk/Biographies/Euclid/' },
      { label: 'Clay Mathematics Institute: Euclid’s Elements', url: 'https://www.claymath.org/library/historical/euclid/' },
      { label: 'Folger Shakespeare Library: the edition of 1482', url: 'https://www.folger.edu/explore/collection-highlights/mathematical-diagrams-from-1482/' },
    ],
  },
  Engineering: {
    title: 'History of Engineering', place: 'Rome', period: 'From 312 BC',
    summary: 'In 312 BC the Roman official Appius Claudius had the city’s first aqueduct built. It brought spring water about 16 kilometres to Rome, almost all of it underground. The Appian Way, one of the first great Roman roads, is named after him too. An aqueduct had no pumps. The channel sloped gently downhill all the way, so surveyors had to measure the land with care. The aqueduct of Nîmes in France is 50 kilometres long, yet it drops only about 17 metres. It crosses a river on the Pont du Gard. Rome itself came to have 11 aqueducts.',
    sources: [
      { label: 'Penn Museum: Roman aqueducts', url: 'https://www.penn.museum/sites/expedition/roman-aqueducts/' },
      { label: 'EBSCO: the first Roman aqueduct', url: 'https://ebsco.com/research-starters/anthropology/first-roman-aqueduct-built' },
      { label: 'National Geographic: aqueducts and Rome', url: 'https://www.nationalgeographic.com/history/history-magazine/article/roman-aqueducts-engineering-innovation' },
    ],
  },
  IronWorking: {
    title: 'History of Iron Working', place: 'China', period: 'By the 400s BC',
    summary: 'Smiths in most of the ancient world heated iron and hammered it into shape, one piece at a time. China found another way. By the 400s BC its workers were melting iron and pouring it into moulds. In time most Chinese iron came from blast furnaces, which could supply large workshops. The Han emperors later took over the whole trade, and state ironworks sold tools across the empire. In Europe, casting iron did not become common until the Middle Ages, more than 1,000 years later.',
    sources: [
      { label: 'Internet Archaeology: iron in China and the West', url: 'https://intarch.ac.uk/journal/issue69/14/full-text.html' },
      { label: 'Han Rubin and Chen Jianli: casting iron in ancient China', url: 'https://archaeology.pku.edu.cn/2013Casting-iron-in-ancient-China.pdf' },
      { label: 'Donald B. Wagner: iron in Han China', url: 'https://donwagner.dk/EncIt/EncIt.html' },
    ],
  },
  Horsemanship: {
    title: 'History of Horsemanship', place: 'The steppe, then Assyria', period: 'From about 2200 BC',
    summary: 'Scientists have compared the genes of 273 ancient horses. They found that today’s horses descend from herds tamed on the grasslands north of the Caucasus by about 2200 BC. Their genes suggest that they were calmer and had stronger backs than others. Within a few centuries they had replaced wild horses from the Atlantic to Mongolia. Fighting on horseback took longer to learn. Assyria’s first cavalry, in the 800s BC, rode in pairs. One man held the reins of both horses while the other shot a bow.',
    sources: [
      { label: 'CNRS: the origin of domestic horses', url: 'https://www.cnrs.fr/en/press/origin-domestic-horses-finally-established' },
      { label: 'University of Copenhagen: the same study', url: 'https://humanities.ku.dk/news/2021/origin-of-domestic-horses-finally-established/' },
      { label: 'EBSCO: the Assyrian army', url: 'https://ebsco.com/research-starters/military-history-and-science/assyrian-military-history' },
      { label: 'University of Pennsylvania: Andreas Fuchs on the Assyrian army', url: 'https://oracc.museum.upenn.edu/saao/aebp/downloads/fuchs_ohcc_2011.pdf#page=16' },
    ],
  },
  CodeOfLaws: {
    title: 'History of Code of Laws', place: 'Mesopotamia', period: 'About 2100 to 1750 BC',
    summary: 'The oldest law code we can still read is that of Ur-Nammu, king of Ur, from about 2100 BC. It made people pay fines for injuries. About three centuries later, King Hammurabi of Babylon had 282 judgements carved on a black stone more than 2 metres tall. They cover family, property, trade and work. They also bound the judges. One who changed a sealed verdict had to pay 12 times the sum in the case. An enemy king later carried the stone off to Susa, in Iran. It is now in the Louvre in Paris.',
    sources: [
      { label: 'Louvre: the Code of Hammurabi', url: 'https://www.louvre.fr/en/the-code-of-hammurabi' },
      { label: 'Live Science: the laws and the older codes', url: 'https://www.livescience.com/39393-code-of-hammurabi.html' },
      { label: 'EBSCO: the law code of Ur-Nammu', url: 'https://www.ebsco.com/research-starters/history/ur-nammu-establishes-code-law' },
    ],
  },
  Philosophy: {
    title: 'History of Philosophy', place: 'Athens', period: '399 BC and after',
    summary: 'In Athens, Socrates questioned people in public about what is right and what we can know. In 399 BC a court condemned him to death. His student Plato wrote down conversations in which Socrates is the main speaker. In the 380s BC Plato gathered a group of thinkers in a grove outside the city. The place was named after a hero, Academus, so the school was called the Academy. Our word “academic” comes from it. Aristotle arrived there as a student in 367 BC and became as famous as his teacher.',
    sources: [
      { label: 'Stanford Encyclopedia of Philosophy: Socrates', url: 'https://plato.stanford.edu/entries/socrates/' },
      { label: 'Internet Encyclopedia of Philosophy: Plato', url: 'https://iep.utm.edu/plato/' },
      { label: 'Internet Encyclopedia of Philosophy: the Academy', url: 'https://iep.utm.edu/plato-academy/' },
      { label: 'University of St Andrews: the Academy of Plato', url: 'https://mathshistory.st-andrews.ac.uk/Societies/Plato' },
      { label: 'University of Washington: Aristotle', url: 'https://faculty.washington.edu/smcohen/433/arintro.htm' },
    ],
  },
  Feudalism: {
    title: 'History of Feudalism', place: 'England', period: '1085 to 1086',
    summary: 'Under feudalism, a lord let another man hold land and protected him. In return the man swore loyalty and owed service, often as a soldier. In England all land was held from the king in the end. William the Conqueror wanted to know exactly who held what. At Christmas 1085 he ordered a survey, and it was made in 1086. The result, Domesday Book, names more than 13,000 places. For each estate it says who held it before the Norman Conquest of 1066 and who held it now. It was later used to settle quarrels over land.',
    sources: [
      { label: 'Lumen Learning: feudalism', url: 'https://courses.lumenlearning.com/atd-herkimer-westerncivilization/chapter/feudalism/' },
      { label: 'The National Archives: Domesday Book', url: 'https://www.nationalarchives.gov.uk/help-with-your-research/research-guides/domesday-book/' },
      { label: 'EBSCO: the Domesday survey', url: 'https://www.ebsco.com/research-starters/history/domesday-survey' },
    ],
  },
  Machinery: {
    title: 'History of Machinery', place: 'England', period: '1086 and after',
    summary: 'For most of history, people and animals did the heavy work. The water mill was one of the first machines to take over some of it. A stream turned a wheel, and the wheel turned heavy stones that ground grain into flour. Domesday Book, the English survey of 1086, lists about 6,000 mills. Some entries give a village only part of a mill, probably because it was shared. England had no windmills yet. Later, water power also drove machines that beat new cloth to thicken it. These mills helped England become a great maker of cloth.',
    sources: [
      { label: 'Windmill World: mills in Domesday Book', url: 'https://windmillworld.com/watermills/domesday.htm' },
      { label: 'Researching Historic Buildings: the history of mills', url: 'https://www.buildinghistory.org/buildings/mills.shtml' },
    ],
  },
  Guilds: {
    title: 'History of Guilds', place: 'Paris', period: '1200s',
    summary: 'A guild was a group of people in one craft who agreed on rules for it. In the 1200s Étienne Boileau, the king’s chief officer in Paris, had the rules of more than 100 trades written in one book. Young people learned as apprentices, then worked for wages, and some became masters with their own workshop. An apprentice rope maker served 4 years, a jeweller 10 and a maker of coral beads 12. Many crafts, such as weaving and lock making, were forbidden at night because the light was too poor for good work.',
    sources: [
      { label: 'Project Gutenberg: Craft-guilds of the thirteenth century in Paris', url: 'https://www.gutenberg.org/cache/epub/78623/pg78623-images.html' },
      { label: 'Medievalists.net: how medieval craft guilds worked', url: 'https://www.medievalists.net/2026/05/how-medieval-craft-guilds-worked/' },
    ],
  },
  Chivalry: {
    title: 'History of Chivalry', place: 'Western Europe', period: '1000s to 1300s',
    summary: 'Chivalry was the set of ideals that knights were meant to live by. In the 1000s the Church tried to limit private wars by forbidding fighting on certain days. It also asked warriors to swear to protect people who could not defend themselves. Boys of noble families learned to ride, fight and behave well at a lord’s court, and could become knights at about 21. In 1348 King Edward III of England founded the Order of the Garter, inspired by King Arthur’s Round Table. It still has the ruler, the heir and 24 companions.',
    sources: [
      { label: 'Catholic Encyclopedia: chivalry', url: 'https://www.newadvent.org/cathen/03691a.htm' },
      { label: 'Catholic Encyclopedia: the Truce of God', url: 'https://www.newadvent.org/cathen/15068a.htm' },
      { label: 'Fordham University: a Truce of God from 1063', url: 'https://sourcebooks.fordham.edu/source/t-of-god.asp' },
      { label: 'EBSCO: the Order of the Garter', url: 'https://www.ebsco.com/research-starters/history/royal-order-garter-founded' },
      { label: 'Encyclopedia.com: Order of the Garter', url: 'https://encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/garter-order' },
    ],
  },
  Education: {
    title: 'History of Education', place: 'Bologna, Italy', period: 'From about 1088',
    summary: 'The University of Bologna is often called the oldest in the Western world. Its founding is traditionally dated to 1088. Students started it: they formed groups, decided what should be taught and paid the teachers themselves. Many came from abroad to study law. In the 1150s Emperor Frederick I gave travelling students his protection. Later they had two large associations, one for Italians from outside Bologna and one for foreigners. Each was called a universitas, and each elected its own head from among the students.',
    sources: [
      { label: 'University of Bologna: how the university began', url: 'https://www.unibo.it/en/university/who-we-are/our-history/nine-centuries-of-history/the-birth-of-the-studium-and-the-commune' },
      { label: 'University of Bologna: the students’ universities', url: 'https://www.unibo.it/en/university/who-we-are/our-history/nine-centuries-of-history/the-students2019-universities' },
      { label: 'King’s College London: University of Bologna', url: 'https://www.kcl.ac.uk/study/abroad-outgoing/institutions/universita-degli-studi-di-bologna' },
    ],
  },
  CropRotation: {
    title: 'History of Crop Rotation', place: 'Northern Europe', period: 'From the 800s',
    summary: 'Land loses its strength if it grows the same crop every year. Farmers once left half of it empty each year to recover. From about the 800s, some in northern Europe divided their land into three fields instead. One grew wheat or rye, sown in autumn. The second grew oats, barley, peas or beans, sown in spring. The third rested. Each year farmers changed which field they planted and which they left to rest. Now only a third of the land lay empty. The oats also fed horses, which could plough faster than oxen. The change took about two centuries to spread, because whole villages had to agree.',
    sources: [
      { label: 'University of Houston: three-field rotation', url: 'https://engines.egr.uh.edu/episode/1318' },
      { label: 'Science Insights: the three-field system', url: 'https://scienceinsights.org/what-is-the-three-field-system-of-farming/' },
      { label: 'University of Nottingham: the open fields of Laxton', url: 'https://nottingham.ac.uk/manuscriptsandspecialcollections/learning/laxton/theme2/arablefarming.aspx' },
    ],
  },
};

/** What a technology gives, for its article: what it unlocks for this people (the game's own list, `unlocks`),
 * then its rule lines (`techCardEffectsFor`) and the resources it shows. Before a game there is no list and no people: Athens has the standard ones. */
export function techInGame(tech: TechId, faction: Faction | undefined, industry: boolean, unlocks?: readonly TechUnlock[]): string {
  const people = faction ?? 'Athens';
  if (!techHasBenefit(people, tech, industry)) return 'Your empire has no use for it, so you never research it.';
  const names = unlocks?.filter((unlock) => unlock.tech === tech).map((unlock) => unlock.name) ?? [
    ...BUILDING_KINDS.filter((building) => buildingRequires(building, industry) === tech).map((building) => ({ kind: 'Building', building }) as const),
    ...UNIT_KINDS.filter((unit) => unitRequires(unit, industry) === tech).map((unit) => ({ kind: 'Unit', unit }) as const),
  ].filter((item) => availableToPlayer(people, item, industry)).map((item) => itemName(item, faction));
  return [
    ...(names.length ? [`Unlocks ${andList(names)}`] : []),
    ...techCardEffectsFor(people, tech, industry),
    ...revealedByTech(tech, industry).map((resource) => `Reveals ${resource} on the map`),
  ].map((line) => `${line}.`).join(' ');
}
