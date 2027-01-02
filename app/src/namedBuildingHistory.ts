import type { HistoryReading } from './wonderHistory';

// The names follow factionNames. See docs/design/named-building-history-sources.md for the evidence.
export const namedBuildingHistory: Record<string, HistoryReading> = {
  'Alpine Redoubt': {
    title: 'History of the Alpine Redoubt', place: 'Swiss Alps', period: 'Second World War',
    summary: 'On 25 July 1940, General Henri Guisan gathered Swiss officers on the Rütli meadow above Lake Lucerne. Germany had defeated France. If the Axis powers invaded Switzerland, where should the Swiss army make its stand? Guisan proposed concentrating much of the army in the Alps. From there it could cut the routes through the mountains between Germany and Italy. The plan, known as the Réduit, came at a terrible cost. It would leave many of the people in the centre of the country exposed to attack.',
    more: [
      'The Gotthard was at the heart of the plan. As long as Switzerland stayed out of the war, goods could continue to cross the Alps. An invader might take Swiss towns and still lose the very routes that made the country valuable.',
      'After the war, the Réduit became a symbol of Swiss determination to resist. What would have happened in an invasion remains open to debate. Legatum gives Swiss cities a defence named after this national plan long before the war in which Guisan proposed it.',
    ],
    sources: [
      { label: 'Swiss Federal Archives: Guisan’s address and the risks', url: 'https://www.bar.admin.ch/en/memories-of-active-service-and-reduit' },
      { label: 'Swiss foreign ministry: the Alpine routes', url: 'https://www.eda.admin.ch/dam/PRS-Web/en/dokumente/schweiz-weltkriege_EN.pdf#page=6' },
      { label: 'Swissinfo: the Gotthard and the National Redoubt', url: 'https://www.swissinfo.ch/eng/culture/interview-with-peter-von-matt_-the-gotthard-is-a-symbol-of-openness-to-the-world/42179128' },
    ],
  },
  'Revenue Office': {
    title: 'History of the Revenue Office', place: 'Mughal India', period: 'Late 1500s',
    summary: 'Much of the money that paid for the Mughal Empire came from taxes on farmland. How much could a field yield in an ordinary year? A single bad harvest could give a misleading answer. Todar Mal, a minister of the emperor Akbar, drew on ten years of records. Officials measured the land under cultivation and recorded what grew on it, how much the farmers harvested and what their crops sold for. They used the averages to draw up a schedule of taxes for each crop.',
    more: [
      'This way of assessing land revenue was called zabt. It depended on a great deal of work in each district. Officials had to distinguish a large harvest on a large field from a large harvest on a small one. Prices mattered too, since the same quantity of grain could be worth different amounts of money.',
      'Local officials and those at the centre kept their records in Persian. Where the government could not survey the land and keep detailed accounts, it could not use the same system. The Revenue Office in Legatum stands for the local part of that work.',
    ],
    sources: [
      { label: 'NCERT: Akbar, Todar Mal and land surveys', url: 'https://ncert.nic.in/textbook/pdf/gess104.pdf#page=5' },
      { label: 'Encyclopaedia Iranica: Akbar’s tax reforms', url: 'https://www.iranicaonline.org/articles/akbar-i-mughal-india/' },
      { label: 'NCERT: how the empire collected land revenue', url: 'https://www.ncert.nic.in/textbook/pdf/lehs204.pdf#page=18' },
    ],
  },
  'Ruhr Foundry': {
    title: 'History of the Ruhr Foundry', place: 'Essen, Germany', period: '1800s',
    summary: 'Three overlapping rings became the mark of the Krupp steelworks in 1875. Each ring stood for a railway tyre, the metal rim around a wheel. As trains ran faster, a rim that broke at speed put everyone on board in danger. Alfred Krupp found a way to make the rim as a single piece of steel, with no joint to come apart. Railways gave the steelmakers of Essen, in the Ruhr region of Germany, a growing market for these tyres, as well as for axles and springs.',
    more: [
      'Friedrich Krupp and two partners had started the business in 1811. Their aim was to make cast steel of the kind then made in England. Alfred Krupp tried many uses for it, from piano wire and machine parts to guns. In 1859 the Prussian military ordered steel for hundreds of gun barrels.',
      'A railway could buy several parts for a single train from the same works. The three rings on the company’s products told customers which of those parts had made its name. Legatum uses the Ruhr Foundry for Germany’s Forge, so it appears much earlier than the industry that inspired it.',
    ],
    sources: [
      { label: 'German Historical Museum: Alfred Krupp and seamless tyres', url: 'https://www.dhm.de/lemo/biografie/alfred-krupp' },
      { label: 'Thyssenkrupp: cast steel, railways and guns', url: 'https://www.thyssenkrupp.com/en/company/history/krupp-and-thyssen-history/krupp-corporate-history' },
    ],
  },
  Lyceum: {
    title: 'History of the Lyceum', place: 'Athens, Greece', period: 'From about 335 BC',
    summary: 'Athenians went to the Lyceum to exercise long before Aristotle began to teach there. The gymnasium took its name from a nearby temple of Apollo Lykeios. It had open ground and shady groves, and people came there to talk as well as to train. Around 335 BC Aristotle returned to Athens and rented buildings at the Lyceum. There he began a school where the study of philosophy included questions about living creatures. What did different animals have in common? How did their bodies work?',
    more: [
      'Aristotle left Athens in 323 BC. After his death the following year, his colleague Theophrastus took charge of the school and continued its research. The site itself offered subjects for study. In a work on plants, Theophrastus described how far the roots of a great plane tree at the Lyceum had spread.',
      'The school lasted beyond the life of its founder because other people could carry on asking questions and comparing observations. In Legatum the Lyceum takes the place of a Library. In Athens, a visitor could have recognised the place as a gymnasium without knowing anything about Aristotle’s school.',
    ],
    sources: [
      { label: 'Internet Encyclopedia of Philosophy: the grounds and the school', url: 'https://iep.utm.edu/lyceum/' },
      { label: 'Stanford Encyclopedia of Philosophy: Aristotle’s biology', url: 'https://plato.stanford.edu/entries/aristotle-biology/' },
      { label: 'Stanford Encyclopedia of Philosophy: Theophrastus', url: 'https://plato.stanford.edu/entries/theophrastus/' },
      { label: 'Tufts University: the Greek name of the Lyceum', url: 'https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n64078/' },
    ],
  },
  'Royal Granary': {
    title: 'History of the Royal Granary', place: 'Egypt', period: 'Middle Kingdom, around 1980 BC',
    summary: 'An Egyptian granary was a place to keep accounts as well as to store grain. A model from the tomb of a man named Meketre shows how much work went into counting the harvest. Six little figures carry sacks of grain. Nine others measure it or record how much has arrived. The model even has a room set aside for the accounts. In the royal storehouses of Egypt, officials needed to know how much people owed in taxes and how much they had actually delivered.',
    more: [
      'Grain could change hands several times before anyone ate it. An official collecting a tax had to record what came in. Someone issuing rations from a storehouse had to know how much to give out and who was entitled to receive it.',
      'Surviving accounts tell us how officials supplied provisions for members of the royal family and the people who depended on them when they travelled. The model and the accounts answer different questions. One shows how work could be divided inside a granary. The other shows where some of those supplies went.',
    ],
    sources: [
      { label: 'Metropolitan Museum of Art: Meketre’s model granary', url: 'https://www.metmuseum.org/art/collection/search/545281' },
      { label: 'Accounting Historians Journal: taxes, storage and royal provisions', url: 'https://egrove.olemiss.edu/aah_journal/vol29/iss1/4/' },
    ],
  },
  Castrum: {
    title: 'History of the Castrum', place: 'Roman army and frontier forts in Britain', period: 'Roman Republic and Empire',
    summary: 'How did a Roman army find room for thousands of men at the end of a march? The Greek historian Polybius describes how the Romans set out a camp. First they chose the spot for the commander’s tent and marked it with a flag. They measured out a square around it. Then they laid out the tents of the officers and the places for the soldiers. The gaps between the rows formed streets. Soldiers arriving on a new patch of ground would find a familiar plan.',
    more: [
      'A fort that held a garrison for years could attract a settlement outside its walls. At Housesteads on Hadrian’s Wall in Britain, civilians and traders lived close to the soldiers. The remains of the barracks still show where the soldiers slept.',
      'At Hardknott, another fort in Britain, three gates each had two passages. The north gate had only one, probably because the slope there was so steep. Even an army used to a regular plan had to adapt to the ground. In Legatum the Castrum serves as the defences of a Roman city.',
    ],
    sources: [
      { label: 'Polybius: laying out a Roman camp, Book 6', url: 'https://penelope.uchicago.edu/Thayer/E/Roman/Texts/Polybius/6%2A.html' },
      { label: 'English Heritage: Housesteads and its civilian neighbours', url: 'https://www.english-heritage.org.uk/visit/places/housesteads-roman-fort-hadrians-wall/history/description' },
      { label: 'English Heritage: the gates at Hardknott', url: 'https://www.english-heritage.org.uk/visit/places/hardknott-roman-fort/history/' },
    ],
  },
  Zemstvo: {
    title: 'History of the Zemstvo', place: 'Russian Empire', period: '1864 to 1917',
    summary: 'Who should pay for a road that crossed several villages? In much of the Russian Empire, that was the kind of question a local council called a zemstvo could decide. A law of 1864 allowed these councils to be set up at district and provincial level. The first began work the following year. They built roads, opened schools and arranged medical care. Local taxes paid for much of the work. A landowner might help pay for a school through a tax on farmland.',
    more: [
      'The assembly made decisions and a smaller board carried them out. There were both elected and appointed members. The councils could also tax businesses and industrial property. Government grants grew in importance after 1905.',
      'The reform spread unevenly. Some provinces in what is now Ukraine waited until 1911 for their first zemstvos. The councils lasted until the revolution of 1917. In Legatum the Zemstvo takes the place of a Mill and arrives with Feudalism, centuries before the historical councils.',
    ],
    sources: [
      { label: 'Cambridge University Press: the 1864 law', url: 'https://www.cambridge.org/core/books/abs/liberation-movement-in-russia-19001905/origins-of-zemstvo-radicalism/ABFA5BE0C8012E497B07C6240598066B' },
      { label: 'Encyclopedia of Ukraine: zemstvo membership and finance', url: 'https://www.encyclopediaofukraine.com/display.asp?linkpath=pages%5CZ%5CE%5CZemstvo.htm' },
      { label: 'Digital Humanities conference: zemstvo schools', url: 'https://dh-abstracts.library.virginia.edu/works/9435' },
    ],
  },
  Tambos: {
    title: 'History of Tambos', place: 'Andes and Pacific coast of South America', period: 'Inca Empire, 1400s',
    summary: 'A traveller on an Inca road could spend the night at a lodging called a tampu, or tambo. Some travellers came alone. Others arrived with an army or a caravan of llamas. At a stop they could cook and eat in an open courtyard and sleep under cover in a room with a single door. The keeper’s household also lived at the tambo. A traveller arriving tired and hungry could find water and provisions waiting at the end of the day.',
    more: [
      'The roads leading out of Cusco crossed very different landscapes. Builders used stone they could gather in the mountains and bricks of sun-dried earth on the coast. A traveller could recognise much the same arrangement of rooms and open space in both places.',
      'The Inca built on roads that earlier communities had laid out. By the 1400s their network reached from high passes to the coast. Knowing where the next meal and shelter would come from made a long journey easier to plan. Legatum represents those stops by extending the reach of Inca roads.',
    ],
    sources: [
      { label: 'Smithsonian: Ramiro Matos describes a tambo', url: 'https://americanindian.si.edu/inkaroad/engineering/video/tampus.html' },
      { label: 'Smithsonian: how the Inca built lodgings', url: 'https://americanindian.si.edu/inkaroad/engineering/question/where-were-inka-travelers-housed.html' },
      { label: 'UNESCO: the Andean road system', url: 'https://whc.unesco.org/en/list/1459' },
    ],
  },
  'Sankore Madrasa': {
    title: 'History of Sankore Madrasa', place: 'Timbuktu, Mali', period: '1300s to 1500s',
    summary: 'In the Sankore quarter of Timbuktu, a mud-brick mosque and network of family teaching circles grew into one of the leading centres of scholarship in West Africa. Students studied law, grammar, astronomy, medicine and history with independent masters rather than in a single European-style college. Merchants trading bullion, salt, copper and paper helped fund copying workshops and private libraries.',
    more: [
      'Manuscripts copied and collected by Timbuktu families survive by the hundreds of thousands, recording centuries of West African debate, trade contracts and legal rulings.',
      'Legatum gives Sankore Madrasa the place of the University, adding extra Science for each working strategic deposit on its city’s land.',
    ],
    sources: [
      { label: 'UNESCO World Heritage Centre: Timbuktu', url: 'https://whc.unesco.org/en/list/119/' },
      { label: 'UNESCO: Safeguarding Timbuktu Manuscripts', url: 'https://www.unesco.org/en/articles/safeguarding-timbuktu-manuscripts' },
    ],
  },
};
