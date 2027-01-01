import { BUILDING_KINDS, UNIT_KINDS, availableToPlayer, buildingRequires, itemName, techCardEffectsFor, techHasBenefit, unitRequires } from './data';
import { revealedByTech } from './resources';
import { andList } from './rivalWin';
import type { Faction, TechId, TechUnlock } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the technologies (#4839), earliest eras first. They hold history only: what each one does in the
 * game comes from `techInGame`. What each source supports is listed in docs/design/technology-history-sources.md and docs/design/technology-choices.md. */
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
    summary: 'Before coins, traders often paid with pieces of precious metal and had to weigh them each time. In the late 600s BC the kingdom of Lydia began to make small lumps of metal to a fixed weight and stamp them with a mark. People could then count the money instead of weighing it. The first coins were electrum, a natural mix of two precious metals found in Lydia’s rivers. The mix varied, so it was hard to tell how much of each metal a coin held. In the 500s BC King Croesus solved this with separate coins of pure metal.',
    sources: [
      { label: 'London Bullion Market Association: a Lydian electrum coin', url: 'https://www.lbma.org.uk/wonders-of-gold/items/lydian-electrum-coin' },
      { label: 'The Collector: the mint at Sardis', url: 'https://www.thecollector.com/ancient-city-sardis-gold-coinage/' },
      { label: 'Archaeological Exploration of Sardis: the coins of Sardis', url: 'https://sardisexpedition.org/en/essays/latw-kroll-coins-of-sardis' },
    ],
  },
  Writing: {
    title: 'History of Writing', place: 'Mesopotamia', period: 'Before 3000 BC',
    summary: 'Some of the earliest known writing comes from southern Mesopotamia, now part of Iraq. Before 3000 BC, officials in the city of Uruk pressed signs into soft clay tablets with a pointed tool. Most of the tablets were accounts, not stories. One lists rations for workers, with a sign of a person’s head and a bowl. The clay dried hard, so thousands of tablets have survived. The signs later became the wedge-shaped script called cuneiform. People used it for laws, letters and poems.',
    sources: [
      { label: 'Getty: where did writing come from?', url: 'https://www.getty.edu/news/where-did-writing-come-from/' },
      { label: 'Metropolitan Museum of Art: an early clay tablet', url: 'https://www.metmuseum.org/art/collection/search/327385' },
      { label: 'Cuneiform Digital Library Initiative: the first script', url: 'https://cdli.ox.ac.uk/wiki/doku.php?id=proto-cuneiform' },
      { label: 'University of Chicago: Visible Language', url: 'https://isac-idb-static.uchicago.edu/multimedia/81/OIMP%2032%20-%20Woods%2C%20Chris%20-%20Visible%20Language.pdf' },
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
    summary: 'In 312 BC the Roman official Appius Claudius had the city’s first aqueduct built. It brought spring water about 16 kilometres to Rome, almost all of it underground. The Appian Way, one of the first great Roman roads, is named after him too. An aqueduct had no pumps. Gravity moved the water, so surveyors had to measure the land with care. The aqueduct of Nîmes in France is 50 kilometres long, yet it drops only about 12 metres. It crosses a river on the Pont du Gard. Rome itself came to have 11 aqueducts.',
    sources: [
      { label: 'Penn Museum: Roman aqueducts', url: 'https://www.penn.museum/sites/expedition/roman-aqueducts/' },
      { label: 'EBSCO: the first Roman aqueduct', url: 'https://ebsco.com/research-starters/anthropology/first-roman-aqueduct-built' },
      { label: 'National Geographic: aqueducts and Rome', url: 'https://www.nationalgeographic.com/history/history-magazine/article/roman-aqueducts-engineering-innovation' },
      { label: 'Pont du Gard: the aqueduct of Nîmes', url: 'https://pontdugard.fr/sites/default/files/2025-06/Dossier%20de%20Presse%20Pont%20du%20Gard%20GB.pdf' },
    ],
  },
  Mining: {
    title: 'History of Mining', place: 'Norfolk, England', period: 'From about 2600 BC',
    summary: 'People dug mines long before they worked metal. At Grime’s Graves in the east of England, miners were after flint, a stone that breaks into sharp edges. They made it into arrowheads, axes and scrapers. From about 2600 BC they dug shafts as deep as 13 metres, down to the best layer. At the bottom they cut low tunnels and broke the flint out of the chalk with picks made from the antlers of red deer. The ground there still shows the hollows of 433 mines and pits.',
    sources: [
      { label: 'English Heritage: history of Grime’s Graves', url: 'https://www.english-heritage.org.uk/visit/places/grimes-graves-prehistoric-flint-mine/history/' },
      { label: 'Science Museum Group: an antler pick from Grime’s Graves', url: 'https://collection.sciencemuseumgroup.org.uk/objects/co45584/deer-antler-pick-used-in-flint-mining-from-grimes-graves-pick-hand-tool' },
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
    summary: 'The oldest law code we can still read is named after Ur-Nammu, king of Ur, and dates from about 2100 BC. It made people pay fines for injuries. About three centuries later, King Hammurabi of Babylon had 282 judgements carved on a black stone more than 2 metres tall. They cover family, property, trade and work. They also bound the judges. One who changed a sealed verdict had to pay 12 times the sum in the case. An enemy king later carried the stone off to Susa, in Iran. It is now in the Louvre in Paris.',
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
    summary: 'Under feudalism, a lord let another man hold land and protected him. In return the man swore loyalty and owed service, often as a soldier. In England all land was held from the king in the end. William the Conqueror wanted to know exactly who held what. At Christmas 1085 he ordered a survey, and it was made in 1086. The result, Domesday Book, names more than 13,000 places. For many estates it says who held the land before the Norman Conquest of 1066 and who held it in 1086. It was later used to settle quarrels over land.',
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
    summary: 'Chivalry was the set of ideals that knights were meant to live by. In the 1000s the Church tried to limit private wars by forbidding fighting on certain days. It also asked warriors to swear to protect people who could not defend themselves. Boys of noble families learned to ride, fight and behave well at a lord’s court, and could become knights at about 21. In 1348 King Edward III of England founded the Order of the Garter, inspired by King Arthur’s Round Table. It still has the ruler, the heir and up to 24 companions.',
    sources: [
      { label: 'Catholic Encyclopedia: chivalry', url: 'https://www.newadvent.org/cathen/03691a.htm' },
      { label: 'Catholic Encyclopedia: the Truce of God', url: 'https://www.newadvent.org/cathen/15068a.htm' },
      { label: 'Fordham University: a Truce of God from 1063', url: 'https://sourcebooks.fordham.edu/source/t-of-god.asp' },
      { label: 'EBSCO: the Order of the Garter', url: 'https://www.ebsco.com/research-starters/history/royal-order-garter-founded' },
      { label: 'Encyclopedia.com: Order of the Garter', url: 'https://encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/garter-order' },
      { label: 'The Royal Household: appointments to the Order of the Garter', url: 'https://www.royal.uk/new-appointments-order-garter-announced-0' },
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
  Banking: {
    title: 'History of Banking', place: 'Florence', period: '1397 to 1494',
    summary: 'Banks keep money safe, lend it out and move it from place to place. The Medici bank of Florence, which lasted from 1397 to 1494, became one of the largest in Europe. It had branches in Venice, Milan, Geneva, Bruges and London, and it served the pope. Carrying coins on long journeys was risky, so the bank dealt in bills of exchange. A sum lent in one city was paid back in another, in the money used there. Each branch was a separate partnership, so that one failure would not bring down the others.',
    sources: [
      { label: 'Encyclopedia.com: banking and credit', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/banking-and-credit' },
      { label: 'New Catholic Encyclopedia: the Medici', url: 'https://www.encyclopedia.com/people/history/italian-history-biographies/medici' },
      { label: 'EBSCO: the House of Medici', url: 'https://www.ebsco.com/research-starters/history/house-medici' },
    ],
  },
  Gunpowder: {
    title: 'History of Gunpowder', place: 'China and Europe', period: 'About 850 to 1453',
    summary: 'Gunpowder is a mixture of saltpetre, sulphur and charcoal. It was discovered in China, where a text from about 850 describes an early form. Chinese armies later used it in fire weapons and bombs. By the 1320s there were cannon in Europe. A picture of one, from 1326, is in a book made for the young King Edward III of England. Early cannon frightened people more than they hurt them, but they grew larger. In 1453 the Ottoman sultan Mehmed II used huge ones against Constantinople. They broke through its defences, and the city fell.',
    sources: [
      { label: 'University of Washington: gunpowder in China', url: 'https://depts.washington.edu/chinaciv/miltech/firearms.htm' },
      { label: 'Live Science: how gunpowder changed the world', url: 'https://www.livescience.com/7476-gunpowder-changed-world.html' },
      { label: 'Times Higher Education: the cannon of 1326', url: 'https://www.timeshighereducation.com/features/flight-of-fancy-reveals-truth-of-first-big-shot/152480.article' },
      { label: 'History of Science and Technology: cannon and fortresses', url: 'https://press.rebus.community/historyoftech/?p=450' },
      { label: 'EBSCO: the fall of Constantinople', url: 'https://www.ebsco.com/research-starters/history/fall-constantinople' },
    ],
  },
  Metallurgy: {
    title: 'History of Metallurgy', place: 'Saxony, Germany', period: '1556',
    summary: 'Metallurgy is the skill of getting metals out of rock and working them. In the 1500s Georgius Agricola, a scholar from Saxony, spent about twenty years writing down how it was done. His book, De re metallica, has twelve parts. They cover finding ore, digging mines, testing metals and smelting. Its pictures of real machines took years to prepare. The book came out in 1556, the year after Agricola died, and stayed the standard work for two centuries. In 1912 it was put into English by Lou and Herbert Hoover, who were married. He was a mining engineer, and later became President of the United States.',
    sources: [
      { label: 'Encyclopedia.com: Georgius Agricola', url: 'https://www.encyclopedia.com/people/science-and-technology/metallurgy-and-mining-biographies/georgius-agricola' },
      { label: 'Project Gutenberg: De re metallica, in the Hoovers’ English', url: 'https://www.gutenberg.org/files/38015/38015-h/38015-h.htm' },
    ],
  },
  PikeAndShot: {
    title: 'History of Pike and Shot', place: 'Cerignola, Italy', period: 'April 1503',
    summary: 'Early handguns were slow to load, and a soldier busy loading could not defend himself. The Spanish general Gonzalo Fernández de Córdoba put his gunners beside men with long pikes, who could hold off a charge. In April 1503 he met a French army at Cerignola in southern Italy, from behind a ditch. His gunpowder store blew up early in the battle, so his cannon were little use. The handguns stopped the French cavalry and Swiss pikemen without them, and the French commander was shot dead. Armies across Europe copied this mix of pikes and guns for more than a century.',
    sources: [
      { label: 'Encyclopedia.com: Gonzalo Fernández de Córdoba', url: 'https://encyclopedia.com/history/news-wires-white-papers-and-books/gonzalo-fernandez-de-cordoba' },
      { label: 'History of War: the battle of Cerignola', url: 'https://www.historyofwar.org/articles/battles_cerignola.html' },
      { label: 'War History: the Spanish tercio', url: 'https://warhistory.org/2019/05/21/spanish-tercio/' },
    ],
  },
  PrintingPress: {
    title: 'History of the Printing Press', place: 'Mainz, Germany', period: 'About 1455',
    summary: 'Printing with movable type means setting a page from separate letters, which can be used again for the next page. Bi Sheng made such type from baked clay in China in the 1000s. It was little used there, because Chinese has thousands of characters. In Mainz, Johann Gutenberg worked out how to cast letters in metal and print with them on a press. His Latin Bible, finished in about 1455, was the first great book printed this way in western Europe. Books no longer had to be copied by hand, so they became cheaper and ideas spread faster.',
    sources: [
      { label: 'Library of Congress: the Gutenberg Bible', url: 'https://www.loc.gov/exhibits/bibles/the-gutenberg-bible.html' },
      { label: 'EBSCO: Gutenberg and the printing press', url: 'https://www.ebsco.com/research-starters/history/gutenberg-pioneers-printing-press' },
      { label: 'Columbia University: printing in Song China', url: 'https://afe.easia.columbia.edu/songdynasty-module/tech-printing.html' },
      { label: 'Live Science: who invented the printing press?', url: 'https://www.livescience.com/43639-who-invented-the-printing-press.html' },
    ],
  },
  ScientificMethod: {
    title: 'History of the Scientific Method', place: 'Italy', period: '1609 to 1610',
    summary: 'The scientific method tests an idea against what can be seen and measured. In 1609 the Italian scholar Galileo heard of a new invention, the spyglass. He built a better one and pointed it at the sky. Most scholars believed that everything in the sky circled the Earth. In 1610 Galileo saw small points of light beside Jupiter. He watched them night after night as they changed places, and decided that they were moons circling Jupiter. He published this in March 1610, and other astronomers looked for themselves and agreed. He also saw that Venus circles the Sun.',
    sources: [
      { label: 'Stanford Encyclopedia of Philosophy: Galileo', url: 'https://plato.stanford.edu/entries/galileo/' },
      { label: 'NASA: Galileo discovers Jupiter’s moons', url: 'https://www.nasa.gov/general/410-years-ago-galileo-discovers-jupiters-moons/' },
      { label: 'NASA: what Galileo saw', url: 'https://solarsystem.nasa.gov/news/307/galileos-observations-of-the-moon-jupiter-venus-and-the-sun/' },
    ],
  },
  Cannonry: {
    title: 'History of Ballistics', place: 'England', period: '1742',
    summary: 'Ballistics is the study of how shots fly. It was hard to measure how fast a bullet left a gun. The English engineer Benjamin Robins found a way and described it in a book in 1742. He fired a bullet into a heavy block of wood that hung like a pendulum. The harder the bullet hit, the further the block swung, and from the swing he could work out the speed. He also showed that air slows a fast shot far more than people had thought. The great mathematician Euler translated the book into German in 1745 and added notes of his own.',
    sources: [
      { label: 'University of St Andrews: Benjamin Robins', url: 'https://mathshistory.st-andrews.ac.uk/Biographies/Robins/' },
      { label: 'Dictionary of Scientific Biography: Benjamin Robins', url: 'https://mathshistory.st-andrews.ac.uk/DSB/Robins.pdf' },
    ],
  },
  Industrialization: {
    title: 'History of Industrialization', place: 'Cromford, England', period: '1771',
    summary: 'Before factories, families spun thread by hand at home. In 1769 Richard Arkwright, once a barber and wig maker, patented a machine that spun strong cotton thread. It was too large to work by hand. In 1771 he leased land at Cromford in Derbyshire and built a cotton mill there, driven by water. He needed many workers, so he built cottages close by and brought in large families. Women and children worked in the mill, while weavers made cloth at home. Workers each did one part of the job. Factories in many places later followed this pattern.',
    sources: [
      { label: 'Encyclopedia.com: Sir Richard Arkwright', url: 'https://www.encyclopedia.com/people/science-and-technology/technology-biographies/sir-richard-arkwright' },
      { label: 'Derbyshire Historic Environment Record: Cromford Mill', url: 'https://her.derbyshire.gov.uk/Monument/MDR3068' },
      { label: 'BBC History: Sir Richard Arkwright', url: 'https://www.bbc.co.uk/history/historic_figures/arkwright_richard.shtml' },
    ],
  },
  MilitaryScience: {
    title: 'History of Military Science', place: 'Berlin', period: '1810 to 1832',
    summary: 'Some armies came to treat war as something to be studied, not only learned in battle. In the early 1800s General Scharnhorst set out to reform the Prussian army and the training of its officers. A war school for officers reopened in Berlin in 1810. One of its first teachers was Carl von Clausewitz, who had been Scharnhorst’s pupil. From 1818 he ran the school. The work left him time to write about what war is and why plans go wrong. He died in 1831. His widow Marie published his book, On War, in 1832.',
    sources: [
      { label: 'Encyclopedia.com: Karl von Clausewitz', url: 'https://www.encyclopedia.com/people/literature-and-arts/military-affairs-biographies/karl-von-clausewitz' },
      { label: 'Marie von Clausewitz: preface to On War, 1832', url: 'https://www.marxists.org/reference/archive/clausewitz/works/on-war/preface.htm' },
      { label: 'Preußen-Chronik: the war academy (in German)', url: 'https://www.preussenchronik.de/begriff_jsp/key=begriff_kriegsakademie.html' },
      { label: 'History of War: Clausewitz', url: 'https://www.historyofwar.org/articles/people_clausewitz.html' },
    ],
  },
  Railways: {
    title: 'History of Railways', place: 'Northern England', period: '27 September 1825',
    summary: 'On 27 September 1825 a steam train carried passengers on a public railway for the first time. George Stephenson drove his engine, Locomotion No. 1, on the new Stockton and Darlington Railway in northern England. A man on horseback rode ahead with warning flags. The train had one passenger carriage. Most people sat in goods wagons or simply climbed on, and as many as 600 may have been aboard. At Darlington some of the coal was given to the poor. For years afterwards, horses still pulled the line’s passenger coaches. In 1829 Stephenson’s Rocket won a contest for the best engine, and railways soon spread.',
    sources: [
      { label: 'Heritage Stockton: where passenger railways began', url: 'https://heritage.stockton.gov.uk/articles/stories/stockton-where-passenger-railways-began' },
      { label: 'National Railway Museum: Shildon and Locomotion No. 1', url: 'https://blog.railwaymuseum.org.uk/shildon-the-cradle-of-the-railways-and-locomotion-no-1/' },
      { label: 'EBSCO: the first passenger locomotive', url: 'https://www.ebsco.com/research-starters/history/first-passenger-locomotive-operated' },
      { label: 'BBC History: George Stephenson', url: 'https://www.bbc.co.uk/history/historic_figures/stephenson_george.shtml' },
      { label: 'Encyclopedia.com: George Stephenson', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/stephenson-george' },
    ],
  },
  Rifling: {
    title: 'History of Rifling', place: 'France', period: '1849',
    summary: 'Rifling is a set of spiral grooves inside a gun barrel. They spin the bullet, so it flies straighter and further. Rifles were known long before 1849, but the bullet had to fit tightly, which made them slow to load. That year the French captain Claude-Étienne Minié made a bullet with a hollow base. It was small enough to drop in easily. When the gun fired, the base swelled and gripped the grooves. An ordinary soldier could now have a rifle. A smoothbore musket was unreliable beyond about 70 metres, while a rifle could hit at 250 metres or more.',
    sources: [
      { label: 'HistoryNet: the Minié ball', url: 'https://www.historynet.com/minie-ball/' },
      { label: 'NRA Family: the Minié ball', url: 'https://www.nrafamily.org/content/throwback-thursday-minie-ball-america-s-civil-war/' },
      { label: 'American Battlefield Trust: small arms', url: 'https://www.battlefields.org/learn/articles/small-arms-civil-war' },
    ],
  },
  SteamPower: {
    title: 'History of Steam Power', place: 'Britain', period: '1712 to 1769',
    summary: 'Deep mines fill with water, and pumping it out by hand or with horses was slow and costly. In 1712 Thomas Newcomen, an ironmonger from Devon, built a steam engine that did the work at a coal mine near Dudley. It lifted ten gallons of water with each stroke, twelve times a minute. But it wasted much of its heat, because the cylinder was heated and cooled again every time. James Watt, a Scottish instrument maker, was given a model of the engine to repair. He added a separate chamber to cool the steam, and patented it in 1769. His engines later drove mills and factories too.',
    more: [
      'An early steam engine made sense at a coal mine for two reasons. The mine needed a pump, and the pump needed cheap fuel. Newcomen’s engines turned less than one hundredth of the energy in their coal into useful work. Paying to carry that much coal a long way could make an engine too expensive to run.',
      'Watt’s design saved enough fuel to change how engines were sold. Watt and Matthew Boulton let customers spread payments over several years, with charges tied to coal use. In Legatum, the benefit to mines recalls the work steam engines did before they drove factory machinery.',
    ],
    related: ['History of Coal', 'History of the Factory'],
    sources: [
      { label: 'Science Museum: Watt, fuel costs and engine payments', url: 'https://blog.sciencemuseum.org.uk/james-watt-high-street-fashion/' },
      { label: 'BBC History: Thomas Newcomen', url: 'https://www.bbc.co.uk/history/historic_figures/newcomen_thomas.shtml' },
      { label: 'BBC History: James Watt', url: 'https://www.bbc.co.uk/history/historic_figures/watt_james.shtml' },
      { label: 'Encyclopedia.com: Thomas Newcomen', url: 'https://www.encyclopedia.com/people/science-and-technology/technology-biographies/thomas-newcomen' },
      { label: 'Encyclopedia.com: James Watt', url: 'https://www.encyclopedia.com/people/science-and-technology/technology-biographies/james-watt' },
    ],
  },
  AssemblyLine: {
    title: 'History of the Assembly Line', place: 'Highland Park, Michigan', period: '1913 to 1914',
    summary: 'On an assembly line, the work moves and the workers stay in place. Henry Ford wanted to make a car that ordinary people could buy. His engineers had seen how carcasses moved past the workers in slaughterhouses. In 1913 they tried the same idea with cars at Ford’s factory in Highland Park, Michigan. At first a rope pulled each car along, and later a chain. Building a Model T had taken more than 12 hours. The moving line cut that to about 90 minutes. The work was dull and many people left, so in 1914 Ford raised pay to 5 dollars a day.',
    sources: [
      { label: 'The Henry Ford: the assembly line', url: 'https://askus.thehenryford.org/K12/faq/433848' },
      { label: 'Ford: the moving assembly line', url: 'https://corporate.ford.com/articles/history/moving-assembly-line.html' },
      { label: 'PBS: Ford installs the first moving assembly line', url: 'https://www.pbs.org/wgbh/aso/databank/entries/dt13as.html' },
    ],
  },
  Automobile: {
    title: 'History of the Automobile', place: 'Mannheim, Germany', period: 'August 1888',
    summary: 'The German engineer Karl Benz built and patented a light car with three wheels and a petrol engine. Few people wanted one. In August 1888 Bertha Benz, who was married to Karl, set out to show what it could do. Without telling him, she and their two sons drove from Mannheim to Pforzheim, about 100 kilometres away. No car had made such a long journey before. There were no petrol stations, so she bought fuel from pharmacies. She used her hatpin to clear a blockage. When the brakes wore down, a shoemaker fitted new leather. Then she drove home again.',
    sources: [
      { label: 'Mercedes-Benz Group: the first automobile', url: 'https://group.mercedes-benz.com/company/tradition/company-history/1885-1886.html' },
      { label: 'University of Houston: Bertha Benz', url: 'https://engines.egr.uh.edu/episode/2402' },
      { label: 'Microsoft: the woman who showed the world how to drive', url: 'https://blogs.microsoft.com/today-in-tech/the-woman-who-showed-the-world-how-to-drive/' },
    ],
  },
  Combustion: {
    title: 'History of Combustion', place: 'Germany', period: '1876',
    summary: 'A steam engine burns its fuel outside the cylinder. An internal combustion engine burns fuel inside the cylinder, so it needs no boiler. Early ones ran on gas. In 1876 the German inventor Nicolaus Otto built an engine that worked in four strokes. The piston draws in gas and air, squeezes them, is pushed back when they burn, and then pushes out the exhaust gases. Only one stroke in four gives power, but the engine was quiet and reliable. More than 30,000 were built in ten years. Most petrol cars still use these four strokes.',
    sources: [
      { label: 'US Energy Information Administration: Nicolaus Otto', url: 'https://www.eia.gov/kids/history-of-energy/famous-people/otto.php' },
      { label: 'Scientific American: the origin of the automobile engine', url: 'https://www.scientificamerican.com/article/the-origin-of-the-automobile-engine/' },
      { label: 'Encyclopedia.com: the internal combustion engine', url: 'https://www.encyclopedia.com/science-and-technology/technology/technology-terms-and-concepts/internal-combustion-engine' },
      { label: 'Technik Museum: Otto’s engine (in German)', url: 'https://stories.technik-museum.de/en/four-stroke-engine' },
    ],
  },
  Electricity: {
    title: 'History of Electricity', place: 'London and New York', period: '1831 to 1882',
    summary: 'In 1831 Michael Faraday, a bookbinder’s apprentice who had become a scientist, moved a magnet through a coil of wire in London. A current flowed. Most electricity is still made on this principle. On 4 September 1882 Thomas Edison opened a power station in Pearl Street, New York. Its six generators weighed 27 tons each, and its cables ran under the streets. About 400 lamps were lit on the first day. The station served only a small part of the city, around its business district.',
    sources: [
      { label: 'Royal Institution: Faraday’s generator', url: 'https://www.rigb.org/explore-science/explore/collection/michael-faradays-generator' },
      { label: 'BBC History: Michael Faraday', url: 'https://www.bbc.co.uk/history/historic_figures/faraday_michael.shtml' },
      { label: 'US Census Bureau: Pearl Street Station', url: 'https://www.census.gov/about/history/stories/monthly/2026/september-2026.html' },
      { label: 'IEEE: the start of the electrical age', url: 'https://life.ieee.org/2022/09/stamps-commemorate-the-start-of-the-electrical-age/' },
    ],
  },
  Flight: {
    title: 'History of Flight', place: 'North Carolina', period: '17 December 1903',
    summary: 'Wilbur and Orville Wright began their flying experiments in 1899. They tested a kite, then built gliders and learned to steer them. In 1902 alone they made at least 700 glides. Then they added an engine. On 17 December 1903, near Kitty Hawk in North Carolina, Orville flew for 12 seconds and covered 36 metres. It was the first controlled flight of a powered aeroplane. The brothers took turns and flew three more times that day. The longest flight, with Wilbur as pilot, lasted 59 seconds. Five people were there to see it, and one of them took a photograph of the first flight.',
    sources: [
      { label: 'National Air and Space Museum: the 1903 Wright Flyer', url: 'https://airandspace.si.edu/collection-objects/1903-wright-flyer/nasm_A19610048000' },
      { label: 'NASA: the Wright brothers at Kitty Hawk', url: 'https://www.nasa.gov/history/115-years-ago-wright-brothers-make-history-at-kitty-hawk/' },
      { label: 'US National Park Service: the first flight', url: 'https://www.nps.gov/wrbr/learn/historyculture/thefirstflight.htm' },
      { label: 'US National Park Service: American aviation (page 27)', url: 'https://irma.nps.gov/DataStore/FileSource/Get/2303612?filename=NHL_Theme_Study-American_Aviation_Heritage_508.pdf#page=27' },
    ],
  },
  ReplaceableParts: {
    title: 'History of Replaceable Parts', place: 'Harpers Ferry, United States', period: '1819 to 1824',
    summary: 'A gunsmith once made each gun by hand, so a part from one would not fit another. In 1819 John Hall signed a contract to make 1,000 rifles for the United States Army with parts that could be swapped. He spent about five years at Harpers Ferry building machines to cut and shape the metal exactly. In 1824 Hall began producing the rifles. Army inspectors later took 100 of them apart, mixed up the pieces and put the rifles together again without trouble. Manufacturers also used interchangeable parts in sewing machines and farm machinery.',
    sources: [
      { label: 'US National Park Service: John H. Hall', url: 'https://www.nps.gov/hafe/learn/historyculture/john-h-hall.htm' },
      { label: 'National Firearms Museum: Hall’s rifle', url: 'https://nramuseum.org/the-museum/the-galleries/the-prospering-new-republic/case-34-the-mexican-war/us-hall-model-1819-breechloading-percussion-rifle.aspx' },
      { label: 'Shooting Illustrated: Hall’s rifle', url: 'https://shootingillustrated.com/content/the-classics-hall-s-rifle-carbine' },
      { label: 'Digital History: interchangeable parts', url: 'https://www.digitalhistory.uh.edu/exhibits/ahd/lincoln10.html' },
    ],
  },
  // The Industry tree shows `Steel` as Indirect Fire (`techName`).
  Steel: {
    title: 'History of Indirect Fire', place: 'France and Belgium', period: 'First World War',
    summary: 'Indirect fire means shooting at something the gunners cannot see. Before the First World War, many officers still expected to line up their guns beside the infantry. When war came, this made them easy targets, so the guns were moved back out of sight. Observers climbed trees, buildings and hills to report where the shells fell. Observers often had to use tourist maps. By the end of the war, printers in England had sent about 32 million maps to France. The British also found hidden guns by their sound, using microphones, to within about 25 metres.',
    sources: [
      { label: 'Australian War Memorial: finding the German guns', url: 'https://www.awm.gov.au/index.php/Wartime/84/article-three' },
      { label: 'HistoryNet: finding guns by sound', url: 'https://historynet.com/arms-men-returning-fire/' },
    ],
  },
  AirPower: {
    title: 'History of Air Power', place: 'Southern England', period: 'July to October 1940',
    summary: 'Air power means using aircraft to control the sky. In the summer of 1940 Germany tried to defeat the Royal Air Force so that it could invade Britain. British radar stations along the south and east coasts gave warning of the raids. They could miss aircraft that flew low, so smaller stations and volunteer observers helped. Reports went to one headquarters. Fighters could often wait until a raid was close before they took off, which spared pilots and aircraft. By one estimate Britain lost about 1,023 aircraft and Germany about 1,887. Germany did not win control of the sky, and the invasion never came.',
    sources: [
      { label: 'BBC: the Battle of Britain', url: 'https://www.bbc.co.uk/history/worldwars/wwtwo/battle_of_britain_01.shtml' },
      { label: 'Imperial War Museums: Battle of Britain factsheet', url: 'https://www.iwm.org.uk/sites/default/files/press-release/Battle_of_Britain_and_Blitz_Factsheet.pdf' },
      { label: 'RAF Benevolent Fund: radar and the Dowding System', url: 'https://www.rafbf.org/news-and-stories/raf-history/dowding-system-and-role-radar-battle-britain' },
      { label: 'The Battle of Britain: radar stations in July 1940', url: 'https://battleofbritain1940.com/chain-home/' },
    ],
  },
  ArmouredWarfare: {
    title: 'History of Armoured Warfare', place: 'The Somme, France', period: '15 September 1916',
    summary: 'The armies in France were stuck in trenches. Britain secretly built an armoured vehicle on tracks to break through them, and called it the tank. Tanks first fought on 15 September 1916, on the Somme. The army sent 49, but not all of them got into the battle. One drove up the main street of the village of Flers with the infantry behind it. Many of the crews had never been in a battle before. The advance that day was only about 2.3 kilometres. Even so, the British commander asked for as many more tanks as could be made.',
    sources: [
      { label: 'The Tank Museum: tanks at Flers', url: 'https://tankmuseum.org/article/tanks-at-flers' },
      { label: 'National Army Museum: attack of the tanks', url: 'https://www.nam.ac.uk/explore/attack-tanks' },
      { label: 'History of War: the Battle of Flers-Courcelette', url: 'https://www.historyofwar.org/articles/battles_flers_courcelette.html' },
    ],
  },
  Electronics: {
    title: 'History of Electronics', place: 'Bletchley Park, England', period: '1944',
    summary: 'Early calculating machines used switches with moving metal parts. Electronic valves worked much faster, but people thought they failed too often to use in large numbers. Tommy Flowers, an engineer at the British Post Office, had found that valves lasted if nobody switched them off. His team built Colossus, a machine with more than a thousand of them. It helped to break a German cipher from early 1944. It read the messages from a loop of paper tape and found the settings of the German cipher machine. By the end of the war Bletchley Park had ten. Colossus stayed secret for many years afterwards.',
    related: ['Bletchley Park'],
    sources: [
      { label: 'IEEE Spectrum: Colossus', url: 'https://spectrum.ieee.org/colossus-computer-ieee-milestone' },
      { label: 'The National Museum of Computing: Colossus', url: 'https://www.tnmoc.org/colossus' },
      { label: 'Stanford University: the Lorenz cipher and Colossus', url: 'https://cs.stanford.edu/people/eroberts/courses/soco/projects/colossus/history.html' },
    ],
  },
  MassMobilisation: {
    title: 'History of Mass Mobilisation', place: 'France, then Britain', period: '1793 to 1916',
    summary: 'Mass mobilisation puts a whole people to work for a war. In 1793 France was a new republic with enemy armies closing in. On 23 August its government ordered everyone to help. Young men would fight. Married men would make weapons and carry supplies. Women would sew tents and clothes, and work in hospitals. Children would turn old linen into bandages, and old men would make speeches to raise courage. The army grew to more than a million men. Britain relied on volunteers at the start of the First World War. In 1916, after terrible losses, it too began to call men up.',
    sources: [
      { label: 'Fordham University: the decree of 1793', url: 'https://sourcebooks.web.fordham.edu/mod/1793levee.asp' },
      { label: 'HistoryNet: the levée en masse', url: 'https://historynet.com/laws-of-war-levee-en-masse/' },
      { label: 'The Gazette: conscription in the First World War', url: 'https://www.thegazette.co.uk/all-notices/content/100501' },
      { label: 'Encyclopedia.com: conscription', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/conscription-1' },
    ],
  },
  Penicillin: {
    title: 'History of Penicillin', place: 'London, Oxford and Peoria', period: '1928 to 1944',
    summary: 'In 1928 Alexander Fleming found mould growing by accident on a dish of bacteria in London. Around the mould the bacteria had gone. He named the substance it made penicillin. Years later Howard Florey’s team at Oxford showed that it could treat infections in people. But they could barely make enough for one patient. In 1941 Florey asked for help in the United States, and work began in Peoria, Illinois. The best mould found there came from a melon from a local shop. By the landings in Normandy in June 1944, there were millions of doses for the wounded.',
    sources: [
      { label: 'Nobel Prize: Alexander Fleming', url: 'https://www.nobelprize.org/prizes/medicine/1945/fleming/biographical/' },
      { label: 'Science History Institute: Alexander Fleming', url: 'https://www.sciencehistory.org/education/scientific-biographies/alexander-fleming/' },
      { label: 'University of Wisconsin–Madison: penicillin and D-Day', url: 'https://news.cals.wisc.edu/2017/06/05/d-day-invasion-was-bolstered-by-uw-madison-penicillin-project' },
      { label: 'HistoryNet: penicillin comes to Peoria', url: 'https://www.historynet.com/here-is-where-penicillin-comes-to-peoria.htm' },
    ],
  },
  Refrigeration: {
    title: 'History of Refrigeration', place: 'New Zealand to London', period: '1882',
    summary: 'Before refrigeration, it was difficult to send fresh meat long distances. On 15 February 1882 the sailing ship Dunedin left New Zealand for London with the country’s first cargo of frozen meat. It carried almost 5,000 sheep and lambs, sewn into cloth bags. A cooling machine on board burned about three tons of coal a day. The machine had already broken down once, while the ship was being loaded. After 98 days at sea, only one of the animals was judged unfit to eat. Later New Zealand sent abroad about two million sheep a year.',
    sources: [
      { label: 'Lloyd’s Register Foundation: the Dunedin', url: 'https://hec.lrfoundation.org.uk/whats-on/blogs/first-and-famous-dunedin' },
      { label: 'RNZ: 140 years since the first shipment', url: 'https://www.rnz.co.nz/news/country/467732/meat-industry-celebrates-140-years-since-first-frozen-shipment-to-the-uk' },
      { label: 'New Zealand Herald: the first frozen meat shipment', url: 'https://www.nzherald.co.nz/the-country/news/pastures-past-new-zealands-first-frozen-meat-shipment-in-1882/MGWJDDCAFNGTXJHC7S36BDFICQ' },
    ],
  },
  GreenRevolution: {
    title: 'History of the Green Revolution', place: 'Mexico, India and Pakistan', period: '1944 to 1970',
    summary: 'In 1944 the American plant expert Norman Borlaug went to Mexico to fight rust, a disease that attacks wheat. His team crossed thousands of kinds of wheat to find one that resisted it. The new wheat gave so much grain that it fell over. So they crossed it again with a short wheat from Japan, which stayed upright. By 1956 Mexico grew all the wheat it needed. In the 1960s the new wheat went to India and Pakistan, where wheat yields doubled. Borlaug won the Nobel Peace Prize in 1970. He warned that hunger could still return.',
    sources: [
      { label: 'Nobel Prize: Norman Borlaug', url: 'https://www.nobelprize.org/prizes/peace/1970/borlaug/facts/' },
      { label: 'Nobel Prize: the presentation speech, 1970', url: 'https://www.nobelprize.org/prizes/peace/1970/ceremony-speech/' },
      { label: 'Scientific American: Norman Borlaug', url: 'https://www.scientificamerican.com/blog/news-blog/norman-borlaug-wheat-breeder-who-av-2009-09-14/' },
    ],
  },
  GuidedMissiles: {
    title: 'History of Guided Missiles', place: 'Germany and Britain', period: '1942 to 1944',
    summary: 'A guided missile is steered in flight. An early one was Germany’s V-2 rocket. Its first successful flight was on 3 October 1942, from Peenemünde on the Baltic coast. It was 14 metres long and used spinning gyroscopes to hold its course. It could carry a one-ton warhead about 320 kilometres. The attacks on Britain began in September 1944. One rocket hit a shop in London and killed 168 people. Prisoners from concentration camps were forced to build the V-2, and thousands of them died. The large rockets that later reached space were descended from it.',
    sources: [
      { label: 'National Air and Space Museum: the V-2', url: 'https://airandspace.si.edu/collection-objects/v-2-missile/nasm_A19600342000' },
      { label: 'Australian War Memorial: the V-2', url: 'https://www.awm.gov.au/articles/blog/v2' },
      { label: 'Astronomy: the V-2 flies, 1942', url: 'https://www.astronomy.com/today-in-the-history-of-astronomy/oct-3-1942-the-v-2-successfully-launches' },
    ],
  },
  JetEngines: {
    title: 'History of Jet Engines', place: 'Germany and Britain', period: '1930 to 1941',
    summary: 'A jet engine drives an aircraft forward with a fast stream of hot gas instead of a propeller. In Britain Frank Whittle, a young air force officer, took out a patent for one in 1930. The Air Ministry had shown no interest. In Germany Hans von Ohain worked out his own design without help from Whittle’s. On 27 August 1939 a Heinkel He 178 with his engine became the first aircraft to fly under jet power alone. An aircraft with Whittle’s engine flew on 15 May 1941. By then the two countries were fighting each other. Both had jet fighters before the war ended. Whittle had known nothing of the German work.',
    sources: [
      { label: 'Air & Space Forces Magazine: Whittle and von Ohain', url: 'https://www.airandspaceforces.com/article/0106engines/' },
      { label: 'BBC: Frank Whittle', url: 'https://www.bbc.co.uk/history/historic_figures/whittle_frank.shtml' },
      { label: 'History of War: the Heinkel He 178', url: 'https://www.historyofwar.org/articles/weapons_heinkel_he_178.html' },
      { label: 'Stanford University: jet aircraft in the Second World War', url: 'https://cs.stanford.edu/people/eroberts/courses/ww2/projects/jet-airplanes/planes.html' },
    ],
  },
  MechanisedWarfare: {
    title: 'History of Mechanised Warfare', place: 'United States and Soviet Union', period: '1940s to 1960s',
    summary: 'Tanks cross rough ground faster than soldiers can walk. Armies needed a way for the infantry to keep up. In the Second World War the United States used half-tracks, which had wheels in front and tracks behind. Their light armour protected soldiers from shell fragments. Later the Soviet Union went further with the BMP, which entered production in 1966. It carried eight soldiers as well as its crew, and had a gun and an anti-tank missile. The soldiers could shoot from inside, through small openings in the sides. It could also cross water. The United States, Germany and Britain later built vehicles of the same kind.',
    sources: [
      { label: 'National WWII Museum: vehicles of the war', url: 'https://www.nationalww2museum.org/node/912' },
      { label: 'History of War: the BMP-1', url: 'https://www.historyofwar.org/articles/weapons_bmp1.html' },
      { label: 'HistoryNet: the BMP', url: 'https://www.historynet.com/bmp-infantry-fighting-vehicle-a-cold-war-era-contaminant-proof-conveyance.htm' },
      { label: 'US Army: the BMP-1', url: 'https://www.army.mil/article/220341/ria_self_guided_tour_bmp_1_armored_personnel_carrier' },
    ],
  },
  Semiconductors: {
    title: 'History of Semiconductors', place: 'New Jersey, United States', period: 'December 1947',
    summary: 'A semiconductor carries electricity less well than a metal, but better than glass. Telephone networks once needed glass valves, which were unreliable. At Bell Labs, John Bardeen and Walter Brattain looked for something better. In December 1947 they pressed two tiny metal contacts onto a small piece of germanium, a semiconductor. A weak signal went in and a stronger one came out. The new device was named the transistor. Later transistors were smaller and more reliable than valves, and used less power. Bardeen, Brattain and William Shockley, who led their group, shared the Nobel Prize in Physics in 1956 for this work.',
    more: [
      'A transistor can also act as a switch. Engineers learned to put many switches and their connections on one chip. In 1961 engineers at MIT began testing integrated circuits for the computer that would guide Apollo spacecraft. By 1969 a set of just four chips did the calculations in a portable calculator made by Sharp.',
      'In Legatum, Semiconductors covers the rise of computers as well as the devices inside them. Researchers can learn to make chips before they know how to build a jet fighter. That gives you time to build a Chip Fab while your researchers are still working on the aircraft.',
    ],
    related: ['History of Silicon', 'History of Microchips', 'History of the Chip Fab'],
    sources: [
      { label: 'Computer History Museum: logic circuits', url: 'https://www.computerhistory.org/siliconengine/glossary/' },
      { label: 'MIT: choosing circuits for the Apollo guidance computer', url: 'https://archive.computerhistory.org/resources/access/text/2019/01/102649288-05-01-acc.pdf#page=24' },
      { label: 'Computer History Museum: chips for calculators', url: 'https://www.computerhistory.org/siliconengine/first-commercial-mos-ic-introduced/' },
      { label: 'Computer History Museum: the transistor, 1947', url: 'https://www.computerhistory.org/siliconengine/invention-of-the-point-contact-transistor/' },
      { label: 'PBS: the invention of the first transistor', url: 'https://www.pbs.org/transistor/background1/events/miraclemo.html' },
      { label: 'Computer History Museum: 75 years of the transistor', url: 'https://computerhistory.org/blog/the-surface-state-job/' },
      { label: 'Nobel Prize: physics and information technology', url: 'https://www.nobelprize.org/prizes/physics/2000/popular-information/' },
      { label: 'Nobel Prize: physics, 1956', url: 'https://www.nobelprize.org/prizes/physics/1956/summary/' },
    ],
  },
  AutonomousSystems: {
    title: 'History of Autonomous Systems', place: 'Deserts of the United States', period: '2004 to 2005',
    summary: 'An autonomous vehicle drives itself. In 2004 an agency of the United States military held a race for such vehicles in the desert, with a prize of $1 million. Fifteen started. None finished, and the best got only about 12 kilometres. The agency held a second race in 2005. This time no person could steer or help once a vehicle had started. Five vehicles reached the end of the 212-kilometre course. The winner was Stanley, a car changed by a team from Stanford University. It took a little under seven hours and won $2 million. It is now in a museum.',
    sources: [
      { label: 'DARPA: the Grand Challenge, ten years later', url: 'https://www.darpa.mil/news/2014/grand-challenge-ten-years-later' },
      { label: 'IEEE Spectrum: the DARPA Grand Challenge', url: 'https://spectrum.ieee.org/darpa-grand-challenge' },
    ],
  },
  FusionPower: {
    title: 'History of Fusion Power', place: 'Livermore, California', period: 'December 2022',
    summary: 'Fusion joins two light atoms into a heavier one and lets out a great deal of energy. It is what makes the Sun shine. On 5 December 2022 a laboratory in California fired 192 lasers at a target the size of a small pellet. The target held two heavy kinds of hydrogen. For a fraction of a second they fused. The lasers brought 2.05 megajoules to the target, and the fusion gave out 3.15. Researchers there had worked towards this for 60 years. Many more advances are still needed before fusion can power homes and businesses.',
    sources: [
      { label: 'US Department of Energy: fusion ignition', url: 'https://www.energy.gov/articles/doe-national-laboratory-makes-history-achieving-fusion-ignition' },
      { label: 'Lawrence Livermore National Laboratory: the shot', url: 'https://www.llnl.gov/article/49301/shot-ages-fusion-ignition-breakthrough-hailed-one-most-impressive-scientific-feats-21st' },
    ],
  },
  RecursiveAi: {
    title: 'History of Recursive AI', place: 'New York', period: '1997 to 2017',
    summary: 'Some computer programs improve by playing against themselves. In May 1997 IBM’s computer Deep Blue beat the world chess champion, Garry Kasparov, in New York. Chess experts had advised its builders. Later the company DeepMind built AlphaGo, which learned the board game Go from millions of moves by human experts. In 2017 a new version, AlphaGo Zero, began with only the rules. It played against itself, and each round of games made its next version stronger. After three days and about five million games, it beat the earlier AlphaGo by 100 games to 0.',
    sources: [
      { label: 'IBM: Deep Blue', url: 'https://www.ibm.com/history/deep-blue' },
      { label: 'Computer History Museum: 1997', url: 'https://www.computerhistory.org/timeline/1997/' },
      { label: 'Google DeepMind: AlphaGo Zero', url: 'https://deepmind.google/blog/alphago-zero-starting-from-scratch/' },
      { label: 'University of Queensland: AlphaGo Zero', url: 'https://qbi.uq.edu.au/node/6093' },
    ],
  },
  Robotics: {
    title: 'History of Robotics', place: 'New Jersey, United States', period: '1961',
    summary: 'A robot is a machine that can do a job by following stored steps. In 1961 General Motors put one called Unimate to work in a factory in New Jersey. George Devol had the idea, and Joseph Engelberger helped him to build a business from it. Unimate’s arm weighed about 1,800 kilograms. It picked up hot pieces of metal, such as door and window handles, and dropped them into cooling liquid. The steps were stored on a magnetic drum. Teaching it a job took about an hour. That robot now belongs to The Henry Ford museum in Michigan.',
    sources: [
      { label: 'The Henry Ford: the first Unimate on an assembly line', url: 'https://artsandculture.google.com/asset/robot-first-unimate-robot-ever-installed-on-an-assembly-line-1961/GQHHgKp0XejHeg' },
      { label: 'Assembly Magazine: 50 years of the industrial robot', url: 'https://www.assemblymag.com/blogs/14-assembly-blog/post/89323-happy-big-5-0-robot' },
      { label: 'Assembly Magazine: a robot history mystery', url: 'https://www.assemblymag.com/blogs/14-assembly-blog/post/93487-robot-history-mystery' },
      { label: 'Guinness World Records: the first industrial production robot', url: 'https://www.guinnessworldrecords.com/world-records/411563-first-industrial-production-robot' },
    ],
  },
  StealthTechnology: {
    title: 'History of Stealth Technology', place: 'United States', period: '1977 to 1991',
    summary: 'Radar finds an aircraft by the radio waves that bounce back from it. The Russian physicist Pyotr Ufimtsev worked out how to calculate this for flat surfaces. His own country ignored the idea. An American engineer used it in a computer program, and a test aircraft flew in 1977. Lockheed’s stealth fighter followed in 1981. Its flat panels sent radar waves off in other directions, and a coating soaked some of them up. For years the United States kept it secret. In the Gulf War of 1991, 42 of these aircraft flew almost 1,300 missions.',
    sources: [
      { label: 'Air & Space Forces Magazine: the history of stealth', url: 'https://www.airandspaceforces.com/article/history-of-stealth-from-out-of-the-shadows/' },
      { label: 'Air & Space Forces Magazine: a strike by stealth, 1991', url: 'https://www.airandspaceforces.com/article/0392stealth/' },
      { label: 'Lockheed Martin: the F-117', url: 'https://www.lockheedmartin.com/en-us/news/features/history/f-117.html' },
      { label: 'PBS Frontline: the F-117A in the Gulf War', url: 'https://www.pbs.org/wgbh/pages/frontline/gulf/weapons/stealth.html' },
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
  ].map((line) => line.endsWith('.') ? line : `${line}.`).join(' ');
}
