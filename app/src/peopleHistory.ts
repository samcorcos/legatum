import { sheetPairs } from './factionSheets';
import type { Faction, RuleSwitches } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the peoples (#4839), earliest first. They hold history only: how each one plays comes from
 * `peopleInGame`. What each source supports is listed in docs/design/people-history-sources.md. */
export const PEOPLE_HISTORY: Record<Faction, HistoryReading> = {
  Egypt: {
    title: 'History of Egypt', place: 'The Nile, Egypt', period: 'About 3100 BC',
    summary: 'Egypt was once two lands. Upper Egypt lay along the Nile in the south, and Lower Egypt lay in the delta in the north. About 3100 BC a southern king named Narmer seems to have joined them. A carved stone from his time was found in the 1890s, in the ruins of a temple at Hierakonpolis. On one side he wears the tall white crown of the south. On the other he wears the red crown of the north. It is the first known picture of one king in both. Scholars still argue about whether it shows a real battle. Later kings joined the two crowns into one.',
    sources: [
      { label: 'National Geographic: who was Egypt’s first pharaoh?', url: 'https://www.nationalgeographic.com/history/history-magazine/article/who-was-egypts-first-pharaoh' },
      { label: 'Lumen Learning: the Palette of Narmer', url: 'https://courses.lumenlearning.com/suny-ncc-zeliart/chapter/the-palette-of-narmer/' },
      { label: 'Australian Museum: ancient Egyptian timeline', url: 'https://australian.museum/learn/cultures/international-collection/ancient-egyptian/ancient-egyptian-timeline/' },
      { label: 'EBSCO: the unification of Lower and Upper Egypt', url: 'https://www.ebsco.com/research-starters/history/unification-lower-and-upper-egypt' },
    ],
  },
  Athens: {
    title: 'History of Athens', place: 'Athens, Greece', period: '487 to about 482 BC',
    summary: 'Each year the people of Athens could decide to send one man away for ten years. He did not have to have done anything wrong. He only had to seem too powerful. Each voter scratched a name on a piece of broken pot, called an ostrakon, and the vote needed 6,000 pieces. The first man was sent away in 487 BC. Plutarch tells of a voter who could not write. He asked a stranger to put down the name of Aristides. Had Aristides harmed him? No, he said, but he was tired of hearing him called the Just. The stranger was Aristides. He wrote his own name.',
    sources: [
      { label: 'Livius: ostracism', url: 'https://www.livius.org/articles/concept/ostracism/' },
      { label: 'California State University: ostracism at Athens', url: 'https://www.csun.edu/~hcfll004/ostracis.html' },
      { label: 'Cambridge University Press: the practice of ostracism at Athens', url: 'https://cambridge.org/core/journals/antichthon/article/practice-of-ostracism-at-athens/3B82787D6C44FAA755F1F14BAF3C483E' },
      { label: 'MIT: Plutarch’s life of Aristides', url: 'https://classics.mit.edu/Plutarch/aristide.html' },
    ],
  },
  Celts: {
    title: 'History of the Celts', place: 'Rome, Italy', period: 'About 390 BC',
    summary: 'The Gauls were a Celtic people. About 390 BC an army of them, led by Brennus, marched on Rome. It beat the Romans at the river Allia and walked into the city. Most people had fled, but some held out on the Capitoline Hill until they had nothing left to eat. They agreed to pay the Gauls to leave. It is said that the Romans watched the treasure being weighed and complained that the weights were false. Brennus threw his sword on the scales too and said, “Woe to the vanquished.” The story was written down centuries later. Archaeologists have found no sign of the great fire that it describes.',
    sources: [
      { label: 'National Geographic: the first sack of Rome', url: 'https://www.nationalgeographic.com/premium/article/first-sack-of-rome-gaul' },
      { label: 'History of War: the sack of Rome', url: 'https://www.historyofwar.org/articles/sack_rome_390bc.html' },
      { label: 'The Collector: how the Gauls sacked Rome', url: 'https://www.thecollector.com/gauls-sack-rome-390-bce/' },
    ],
  },
  Sparta: {
    title: 'History of Sparta', place: 'Leuctra and Messene, Greece', period: 'From 371 BC',
    summary: 'Spartan citizens could train for war because other people farmed for them. These were the helots, who were not free. Many came from Messenia, which Sparta had conquered. In 371 BC a Spartan army met the army of Thebes at Leuctra. Only 700 of its men were full citizens, and about 400 of those were killed. A festival was under way when the news reached Sparta, and the women were told not to cry out. Then the Theban general Epaminondas marched into Sparta’s land. He freed the helots of Messenia, and a walled city, Messene, was built for them. Sparta was never a great power again.',
    sources: [
      { label: 'Fordham University: Xenophon on Leuctra', url: 'https://sourcebooks.web.fordham.edu/ancient/371leuctra.asp' },
      { label: 'History of War: the Battle of Leuctra', url: 'https://www.historyofwar.org/articles/battles_leuctra.html' },
      { label: 'University of Cincinnati: the liberation of Messenia', url: 'https://classics.uc.edu/prap/messenia/meslib.html' },
      { label: 'The Collector: ancient Messene', url: 'https://www.thecollector.com/ancient-messene-sparta-rivalry/' },
      { label: 'History Hit: how significant was Leuctra?', url: 'https://www.historyhit.com/how-significant-was-the-battle-of-leuctra/' },
    ],
  },
  Rome: {
    title: 'History of Rome', place: 'Timgad, Algeria', period: 'From AD 100',
    summary: 'Rome sometimes settled its old soldiers together in a new town. In AD 100 the emperor Trajan founded Thamugadi, in what is now Algeria, for men who had served in the Third Augustan Legion. It was planned like an army camp. It was almost square, and its straight streets crossed like the lines on a chessboard. The town did well and spread far outside its first walls. At its height about 15,000 people lived there. In the end everyone left, and sand from the Sahara covered it. Today it is called Timgad. It is one of the few Roman towns that have been dug up whole.',
    sources: [
      { label: 'National Geographic: the Roman city the Sahara buried', url: 'https://www.nationalgeographic.com/history/history-magazine/article/thamugadi-roman-outpost-ruins' },
      { label: 'Great Danish Encyclopedia: Thamugadi (in Danish)', url: 'https://lex.dk/Thamugadi' },
      { label: 'Livius: Thamugadi', url: 'https://livius.org/articles/place/thamugadi-timgad' },
      { label: 'Loyola University Chicago: Thamugadi', url: 'https://specialcollections.luc.edu/exhibits/show/schoder-romanafrica/romanafrica-intro/thamugadi' },
    ],
  },
  Byzantium: {
    title: 'History of Byzantium', place: 'Constantinople, now Istanbul', period: '532 to 537',
    summary: 'The Byzantine Empire grew out of the eastern half of the Roman Empire. In January 532 the people of its capital, Constantinople, rose against the emperor Justinian. They shouted “Nika”, which means “conquer”, and chose another man to rule. Justinian’s court talked of escaping by ship. The writer Procopius says that the empress Theodora refused. She told them that she would rather die an empress. Soldiers then killed more than 30,000 people at the racecourse. The great church of Hagia Sophia had burned down. Justinian had a new one built, which opened in December 537 and still stands.',
    sources: [
      { label: 'Fordham University: Procopius on the Nika revolt', url: 'https://sourcebooks.web.fordham.edu/source/procop-wars1.asp' },
      { label: 'American Society of Civil Engineers: Hagia Sophia', url: 'https://www.asce.org/about-civil-engineering/history-and-heritage/historic-landmarks/hagia-sophia' },
      { label: 'EBSCO: Hagia Sophia is built', url: 'https://www.ebsco.com/research-starters/religion-and-philosophy/hagia-sophia-built' },
      { label: 'Oxford University Press: Hagia Sophia', url: 'https://blog.oup.com/2011/12/hagia-sophia/' },
    ],
  },
  Switzerland: {
    title: 'History of Switzerland', place: 'The Gotthard Pass, Switzerland', period: 'About 1230 to 1291',
    summary: 'The Gotthard Pass is a way over the Alps to Italy. For a long time few people used it, because on the north side the river Reuss fills a narrow gorge. By the 1230s there was a way through. A path of planks ran along the cliff, and a wooden bridge crossed in the spray of the river. Traders came with pack animals, and the valleys earned money from carrying goods and from duties. In 1291 three of these valleys, Uri, Schwyz and Nidwalden, promised to help each other against any attack. The Swiss now count that promise as the start of their country.',
    more: [
      'The Swiss cantons fought to extend their borders as well as to defend them. In 1536 Bern conquered Vaud from Savoy. Its army took Chillon Castle on Lake Geneva, and a Bernese official moved in to govern the surrounding district. Bern ruled Vaud for more than two centuries.',
      'Swiss soldiers also fought for foreign rulers. The cantons kept local militias at home while hiring out soldiers to powers such as France. Much later, in the First World War, Swiss volunteers fought alongside French soldiers while Switzerland itself stayed neutral.',
      'In 1815 the European powers recognised Switzerland’s permanent neutrality. Switzerland stays out of wars between other states and maintains an army to defend its own territory. Today Swiss men have a duty to serve. Some serve in civil protection, and conscientious objectors can do civilian service. Swiss women can volunteer for the army.',
      'The Swiss missions span these different periods. In “Hire out the pikes” you station soldiers on a partner’s land. In “Man the mountain forts” you garrison a city and defeat enemies nearby. In “Fight for a second home” you send soldiers abroad. The Swiss who fought for France in the First World War volunteered as individuals.',
    ],
    sources: [
      { label: 'Historical Dictionary of Switzerland: the Gotthard Pass (in German)', url: 'https://hls-dhs-dss.ch/articles/007466' },
      { label: 'Figures of Speech: the Gotthard Pass', url: 'https://figures-of-speech.com/2017/08/gotthard.htm' },
      { label: 'Swiss government: the Federal Charter of 1291', url: 'https://www.admin.ch/en/federal-charter-1291' },
      { label: 'Swissinfo: the Gotthard Pass', url: 'https://www.swissinfo.ch/eng/culture/the-gotthard-pass-a-swiss-national-symbol/28284454' },
      { label: 'Canton of Vaud: the Bernese conquest (in French)', url: 'https://www.vd.ch/fileadmin/user_upload/organisation/chancellerie/bic/Publications/CantonVaud-francais_web2020.pdf#page=9' },
      { label: 'Swiss National Museum: Chillon Castle', url: 'https://blog.nationalmuseum.ch/en/2021/11/chillon-castle/' },
      { label: 'Swiss National Museum: mercenaries and the Battle of Grandson', url: 'https://blog.nationalmuseum.ch/en/2020/06/the-battle-of-grandson/' },
      { label: 'Swissinfo: Swiss volunteers in the First World War', url: 'https://www.swissinfo.ch/eng/society/wwi_ceremony-pays-tribute-to-swiss-volunteers-who-fought-in-first-world-war/44535688' },
      { label: 'Swiss foreign ministry: armed neutrality', url: 'https://www.eda.admin.ch/dam/en/sd-web/Ni6D7YB3fIZ4/neutralitaet-schweiz_EN.pdf#page=6' },
      { label: 'Swiss government: the history of neutrality', url: 'https://www.admin.ch/en/switzerlands-policy-of-neutrality' },
      { label: 'Swiss government: who has a duty to serve', url: 'https://www.admin.ch/en/civic-duty-initiative' },
    ],
  },
  Mongols: {
    title: 'History of the Mongols', place: 'Karakorum, Mongolia', period: 'From late 1253',
    summary: 'At the end of 1253 a friar named William of Rubruck reached the court of Möngke Khan, a grandson of Genghis Khan. In the Mongol capital, Karakorum, he met people from as far away as France and Syria. One was a goldsmith from Paris, Guillaume Boucher. He had made the khan a tree of silver. Four silver lions at its foot poured out mare’s milk. Pipes in the branches poured wine, honey drink and rice drink. At the top stood an angel with a trumpet. When more drink was wanted, a man hidden underneath blew into a pipe, and the trumpet sounded.',
    sources: [
      { label: 'University of Washington: William of Rubruck’s account', url: 'https://depts.washington.edu/silkroad/texts/rubruck.html' },
      { label: 'The Public Domain Review: the khan’s drinking fountain', url: 'https://publicdomainreview.org/essay/the-khans-drinking-fountain' },
    ],
  },
  Inca: {
    title: 'History of the Inca', place: 'The Apurímac River, Peru', period: 'From about 500 years ago',
    summary: 'The roads of the Inca Empire crossed deep valleys on bridges made of rope. One of them still hangs over the Apurímac River in Peru, and it is made of grass. Every June people from four communities meet to build it again. Families twist the grass into cords and the cords into ropes. The thickest cables are as wide as a person’s thigh. They let the old bridge fall into the gorge, and in three days they weave a new one. Nobody expects to be paid. There is a metal bridge close by now, but people have gone on making the grass one, on and off, for about 500 years.',
    sources: [
      { label: 'National Geographic: a bridge made from grass', url: 'https://www.nationalgeographic.com/travel/article/inca-grass-rope-bridge-qeswachaka-unesco' },
      { label: 'Global Voices: the last Inca bridge', url: 'https://globalvoices.org/2018/06/29/qeswachaka-the-last-inca-bridge-that-keeps-communities-together/' },
      { label: 'PBS SoCal: the Q’eswachaka rope bridge', url: 'https://pbssocal.org/shows/big-cities/perus-qeswachaka-rope-bridge-testament-of-a-millennial-practice-and-sustainable-survival-strategy' },
      { label: 'Smithsonian Folklife Festival: the Q’eswachaka Bridge', url: 'https://festival.si.edu/2015/peru/traditional-knowledge/qeswachaka-bridge/smithsonian' },
    ],
  },
  Aztecs: {
    title: 'History of the Aztecs', place: 'Near Tenochtitlan, now Mexico City', period: '1507',
    summary: 'The Aztecs counted time in rounds of 52 years. At the end of each round they feared that the world might end too. People cleaned their houses and threw out their old pots. When night came they put out every fire and waited in the dark. Priests climbed a hill outside the city and watched the stars. If the Pleiades reached the right place, the world was safe. One priest then lit a great new fire, and people could see it from their rooftops. From there fire was carried to the temples and then to every home. The last of these ceremonies was held in 1507, before the Spanish came.',
    sources: [
      { label: 'University of South Florida: caves and New Fire ceremonies', url: 'https://digitalcommons.usf.edu/kip_articles/983/' },
      { label: 'Mexico City: the New Fire Museum', url: 'https://mexicocity.cdmx.gob.mx/venues/museo-fuego-nuevo/?lang=en' },
      { label: 'Mexico City: Cerro de la Estrella', url: 'https://mexicocity.cdmx.gob.mx/venues/zona-arqueologica-cerro-de-la-estrella/?lang=en' },
      { label: 'History Cooperative: Aztec religion', url: 'https://historycooperative.org/aztec-religion-rituals-sacrifices/' },
    ],
  },
  India: {
    title: 'History of India', place: 'The Mughal Empire', period: '1556 to 1605',
    summary: 'Akbar became emperor of the Mughals in 1556, when he was thirteen. By the time he died in 1605 he ruled much of India. In 1580 he divided his empire into twelve provinces. Each had a governor, but other officials looked after the money, the army and the law, and one sent reports to the court. Akbar was a Muslim, and many of the people he ruled were Hindus. In 1564 he ended a tax that only people who were not Muslims had to pay. It is said that he never learned to read, yet he collected a large library.',
    sources: [
      { label: 'EBSCO: Akbar', url: 'https://ebsco.com/research-starters/history/akbar' },
      { label: 'Next IAS: Akbar', url: 'https://www.nextias.com/blog/akbar/' },
      { label: 'Tutorials Point: Akbar’s organisation of government', url: 'https://www.tutorialspoint.com/medieval_indian_history/akbars_organization_of_government.htm' },
    ],
  },
  Germany: {
    title: 'History of Germany', place: 'Essen, Germany', period: '1811 to 1887',
    summary: 'In 1811 Friedrich Krupp helped to start a small steel works in Essen. It lost money, and when he died in 1826 it had only a handful of workers. His widow kept it open with the help of their son Alfred, who was fourteen. Then the railways came. Alfred Krupp found a way to make steel tyres for train wheels with no join, so that they did not crack. He also sold guns to the Prussian army. The works grew from about 240 people to almost 12,000. When Alfred died in 1887, his firm had more than 20,000.',
    sources: [
      { label: 'Encyclopedia.com: Krupp', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/krupp-0' },
      { label: 'Thyssenkrupp: the history of Krupp', url: 'https://www.thyssenkrupp.com/en/company/history/krupp-and-thyssen-history/krupp-corporate-history' },
      { label: 'German History in Documents and Images: Krupp’s steel works', url: 'https://germanhistorydocs.org/forging-an-empire-bismarckian-germany-1866-1890/alfred-krupp-s-steel-works-in-essen-1890' },
    ],
  },
  Russia: {
    title: 'History of Russia', place: 'Moscow, Russia', period: 'June to December 1812',
    summary: 'On 24 June 1812 Napoleon led more than 500,000 men into Russia. The Russian army fell back and burned or took the crops and stores on the way. It fought him at Borodino in September, then fell back again. On 14 September Napoleon entered Moscow. Almost all of its people had gone. Fires broke out that night, and in a few days most of the city had burned down. Many people blamed the governor of Moscow, who denied it. Napoleon waited a month for the tsar to ask for peace. Then he had to turn back. Hunger, cold and Russian attacks destroyed most of his army.',
    sources: [
      { label: 'History.com: Napoleon enters Moscow', url: 'https://www.history.com/this-day-in-history/September-14/napoleon-enters-moscow' },
      { label: 'History.com: Napoleon retreats from Moscow', url: 'https://www.history.com/this-day-in-history/October-19/napoleon-retreats-from-moscow' },
      { label: 'In Your Pocket: the Patriotic War of 1812', url: 'https://www.inyourpocket.com/russia/articles/the-patriotic-war-of-1812' },
    ],
  },
  Mali: {
    title: 'History of Mali', place: 'Niani, Timbuktu and Cairo', period: '1235 to 1337',
    summary: 'Around 1235 Sundiata Keita defeated the Sosso king at Kirina and founded the Mali Empire along the upper Niger. Mali grew rich on the goldfields of Bambuk and Buré, trading bullion across the Sahara for salt, copper, horses and books. In 1324 Mansa Musa led a vast caravan to Cairo and Mecca. Writing twelve years later, the Arab scholar al-Umari reported that his gifts lowered Cairo’s bullion price for years, though historians still debate how long the drop lasted.',
    sources: [
      { label: 'World History Commons: al-Umari’s account of Mansa Musa’s visit to Cairo', url: 'https://worldhistorycommons.org/al-umaris-account-mansa-musas-visit-cairo' },
      { label: 'Encyclopædia Britannica: Mali Empire', url: 'https://www.britannica.com/place/Mali-historical-empire-Africa' },
      { label: 'UNESCO: Timbuktu', url: 'https://whc.unesco.org/en/list/119/' },
    ],
  },
};

/** How a people plays, from its live faction sheet: its first strength, then what it pays. */
export function peopleInGame(faction: Faction, rules?: RuleSwitches): string {
  const pairs = sheetPairs(faction, rules).filter((pair) => !pair.onCard);
  return `Strength: ${pairs.find((pair) => pair.strength)?.strength} Price: ${pairs.map((pair) => pair.price).filter(Boolean).join(' ')}`;
}
