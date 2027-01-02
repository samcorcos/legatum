import type { HistoryReading } from './wonderHistory';
import type { Faction } from './types';

// Claim notes and geographical identifications are in docs/design/city-reading-sources.md.
export const cityReadings: Record<string, HistoryReading & { people: Faction }> = {
  'Bern': {
    title: 'History of the city of Bern', people: 'Switzerland',
    place: 'Bern, Switzerland', period: '12th to 14th centuries',
    summary: 'The Aare makes a tight bend around a hill in western Switzerland. From the 1100s, the people of Bern built their town along the ridge, with the river below them on three sides. As the town grew, builders extended its streets along the hill. You can still follow the medieval plan through the old town today. The broad streets gave people room to hold markets. In 1353 Bern joined the Swiss Confederation as its eighth member, bringing a largely self-governing town into the alliance.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/0267/' },
      { label: 'Bern Welcome', url: 'https://bern.com/en/news/stories-and-recommendations/battles-wars-attacks-discover-bern-s-turbulent-history' },
    ],
  },
  'Zürich': {
    title: 'History of the city of Zürich', people: 'Switzerland',
    place: 'Zürich, Switzerland', period: '14th century',
    summary: 'Today swimmers float down the Limmat through the heart of Zürich in northern Switzerland. In the 1300s this river town was one of several cities that joined an alliance of communities in the mountains of central Switzerland. Lucerne had joined in 1332. Zürich followed in 1351, then Glarus and Zug the next year and Bern the year after that. In just three years the alliance had gained four members. The growing Swiss Confederation now brought the towns along these rivers and lakes into partnership with rural valleys.',
    sources: [
      { label: 'Zürich Tourism', url: 'https://www.zuerich.com/en/visit/nature/flussbad-oberer-letten' },
      { label: 'Swiss federal history of the late Middle Ages', url: 'https://www.aboutswitzerland.eda.admin.ch/dam/en/sd-web/48kztvvLZMNQ/sptemittelalter_EN.pdf#page=3' },
    ],
  },
  'Lucerne': {
    title: 'History of the city of Lucerne', people: 'Switzerland',
    place: 'Lucerne, Switzerland', period: '14th century',
    summary: 'Chapel Bridge crosses the Reuss in the centre of Lucerne, Switzerland. The timber bridge once formed part of the town’s defences. In the 1300s the people of Lucerne had to decide which neighbours they could count on for help. The Habsburgs were trying to strengthen their hold on central Switzerland. In 1332 Lucerne joined the alliance of the nearby valleys of Uri, Schwyz and Unterwalden. It was the first town to join them. Nearly twenty years passed before Zürich followed Lucerne into the Swiss Confederation.',
    sources: [
      { label: 'Lucerne Tourism', url: 'https://www.luzern.com/en/poi/chapel-bridge' },
      { label: 'Swiss federal history', url: 'https://www.aboutswitzerland.eda.admin.ch/dam/en/sd-web/48kztvvLZMNQ/sptemittelalter_EN.pdf#page=3' },
    ],
  },
  'Agra': {
    title: 'History of the city of Agra', people: 'India',
    place: 'Agra, India', period: '16th and 17th centuries',
    summary: 'On the Yamuna in northern India, Agra Fort’s walls run for more than two kilometres. The Mughal emperors enclosed a small city inside them. A visitor passing through the red sandstone defences could reach palaces, audience halls and mosques. Emperors held court here and received people who came to petition them. Among the buildings that survive are the Jahangir Palace and the Khas Mahal. A short distance away, the gardens of the Taj Mahal mark another part of Agra’s history under the Mughals.',
    sources: [
      { label: 'Agra district', url: 'https://agra.nic.in/about-district/' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/251/' },
    ],
  },
  'Delhi': {
    title: 'History of the city of Delhi', people: 'India',
    place: 'Old Delhi, India', period: '17th century',
    summary: 'Shah Jahan gave his new Mughal capital his own name. Shahjahanabad survives as Old Delhi in India, where the high sandstone walls of the Red Fort still mark the site of his palace. Inside, the emperor’s builders arranged pavilions along a channel of flowing water. They drew on building traditions from Persia, Central Asia and India. Their way of bringing water, gardens and living quarters together influenced the design of other palaces and gardens across northern India, including those in Agra and Rajasthan.',
    sources: [
      { label: 'Central Delhi district', url: 'https://dccentral.delhi.gov.in/en/dccentral/general-information' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/231/' },
    ],
  },
  'Lahore': {
    title: 'History of the city of Lahore', people: 'India',
    place: 'Lahore, Pakistan', period: '16th and 17th centuries',
    summary: 'The Ravi River passes along the northern side of Lahore in Pakistan. At Lahore Fort, several generations of Mughal emperors left their mark on the same complex of buildings. Under Akbar, builders used red sandstone and carved figures of animals into the stone. Under Shah Jahan, they made extensive use of marble and decorated palace rooms with mosaics and inlaid stones. The changes are visible within a single fort. Lahore and the cities of Delhi and Agra in present-day India all belonged to the same empire.',
    sources: [
      { label: 'Lahore district', url: 'https://lahore.punjab.gov.pk/index.php/geographic_conditions' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/171' },
    ],
  },
  'Constantinople': {
    title: 'History of the city of Constantinople', people: 'Byzantium',
    place: 'Istanbul, Türkiye', period: '4th to 15th centuries',
    summary: 'The Bosphorus separates Europe from Asia at Istanbul in present-day Türkiye. In 330 the Roman emperor Constantine made a city on its European shore his new capital. Constantinople became the seat of emperors who ruled the eastern part of the Roman Empire. Greek eventually became the main language of their government, but the people continued to call themselves Romans. Historians now call their empire Byzantine. Hagia Sophia, built as a church under the emperor Justinian, still stands above the waters of the strait.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/356' },
      { label: 'The Metropolitan Museum of Art', url: 'https://www.metmuseum.org/de/essays/byzantium-ca-330-1453' },
    ],
  },
  'Thessalonica': {
    title: 'History of the city of Thessalonica', people: 'Byzantium',
    place: 'Thessaloniki, Greece', period: '4th to 15th centuries',
    summary: 'The churches of Byzantine Thessalonica stand among the streets of modern Thessaloniki on the Thermaic Gulf in northern Greece. From the fourth century to the fifteenth, builders tried several ways to arrange space for worship. Some churches have long halls divided into aisles by rows of columns. Others have arms of equal length that form a cross. Inside, artists covered walls with paintings and mosaics. So many examples survive in one city that we can follow changes in Byzantine religious art over a thousand years.',
    sources: [
      { label: 'Visit Greece', url: 'https://www.visitgreece.gr/en/mainland/central-macedonia/thessaloniki' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/456/' },
    ],
  },
  'Nicaea': {
    title: 'History of the city of Nicaea', people: 'Byzantium',
    place: 'İznik, Türkiye', period: '1204 to 1261',
    summary: 'In 1204 the army of the Fourth Crusade captured Constantinople. Byzantine leaders who escaped set up rival governments elsewhere. One of them took shape at Nicaea, now İznik on the eastern shore of Lake İznik in Türkiye. From this walled city the rulers of Nicaea claimed the right to govern the Byzantine Empire. For more than half a century the old capital remained in other hands. In 1261 a general serving Emperor Michael VIII led his men into Constantinople and recovered the city.',
    sources: [
      { label: 'Türkiye’s UNESCO tentative listing', url: 'https://whc.unesco.org/en/tentativelists/5900' },
      { label: 'World History Encyclopedia', url: 'https://www.worldhistory.org/timeline/Empire_of_Nicaea/' },
      { label: "World History Encyclopedia: the recovery of Constantinople", url: "https://www.worldhistory.org/Empire_of_Nicaea/" },
    ],
  },
  'Berlin': {
    title: 'History of the city of Berlin', people: 'Germany',
    place: 'Berlin, Germany', period: 'Late 19th century',
    summary: 'In 1871 Berlin became the capital of the newly united German Empire. The city on the Spree had already served as the capital of Prussia. Now decisions taken there affected people across Germany. The imperial parliament, the Reichstag, needed a permanent meeting place. Work on its new building began in 1884 and the deputies moved in ten years later. The change in government was only part of Berlin’s growth. The city also became a centre for German industry and scientific research.',
    sources: [
      { label: 'Visit Berlin', url: 'https://www.visitberlin.de/en/going-out-holzmarkt' },
      { label: 'Berlin’s city history', url: 'https://www.berlin.de/en/history/8479394-8619314-the-imperial-capital.en.html' },
      { label: 'German Bundestag', url: 'https://www.bundestag.de/dokumente/textarchiv/1894-12-05-125-jahre-reichstag-670328' },
    ],
  },
  'Cologne': {
    title: 'History of the city of Cologne', people: 'Germany',
    place: 'Cologne, Germany', period: '13th to 19th centuries',
    summary: 'From the Hohenzollern Bridge over the Rhine in Cologne, Germany, the twin towers of the cathedral rise above the riverbank. Work on this Gothic church began in 1248. Generations of builders worked on it before construction came to a long halt. When work resumed in the nineteenth century, the builders followed the medieval plans closely enough to give the building a consistent appearance. They finished the cathedral in 1880, more than six centuries after the first workers laid its foundations and nine years after German unification.',
    sources: [
      { label: 'Cologne Tourism', url: 'https://www.cologne-tourism.com/arts-culture/sights/detail/hohenzollern-bridge' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/292/' },
    ],
  },
  'Hamburg': {
    title: 'History of the city of Hamburg', people: 'Germany',
    place: 'Hamburg, Germany', period: 'Late 19th and early 20th centuries',
    summary: 'Ships from the North Sea can reach Hamburg in northern Germany by sailing up the Elbe. In the late nineteenth century builders used a group of narrow islands in the port to create a district called the Speicherstadt. Canals gave boats access to rows of warehouses where merchants stored goods. Bridges carried people and freight between the islands. In the neighbouring Kontorhaus district, businesses involved in shipping and trade took offices in large blocks. Much of the work of running a port took place on land.',
    sources: [
      { label: 'Hamburg’s city portal', url: 'https://www.hamburg.com/visitors/explore/outdoors/elbe-river-17110' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/1467' },
    ],
  },
  'Alesia': {
    title: 'History of the city of Alesia', people: 'Celts',
    place: 'Alise-Sainte-Reine, France', period: '52 BC',
    summary: 'On Mont Auxois above the village of Alise-Sainte-Reine in France stood the stronghold of Alesia. In 52 BC the Gallic leader Vercingetorix gathered his forces there during the war against Julius Caesar. The Romans surrounded the hill and faced a second Gallic army that came to help the defenders. Caesar defeated the coalition and Vercingetorix surrendered. Centuries later, the location of the siege became a subject of debate. Excavations around Alise-Sainte-Reine in the 1860s uncovered evidence that helped archaeologists identify the battlefield.',
    sources: [
      { label: 'MuséoParc Alésia', url: 'https://alesia.com/parcours-decouverte/' },
      { label: 'France’s Ministry of Culture', url: 'https://archeologie.culture.gouv.fr/sources-archeologie/fr/glossary/alesia' },
      { label: 'World History Encyclopedia', url: 'https://www.worldhistory.org/vercingetorix/' },
    ],
  },
  'Bibracte': {
    title: 'History of the city of Bibracte', people: 'Celts',
    place: 'Mont Beuvray, France', period: 'First century BC',
    summary: 'On Mont Beuvray in eastern France, the Aedui built a town that served as their capital. They were one of several peoples who lived in Gaul when Julius Caesar led his armies there in the first century BC. Caesar himself spent a winter at Bibracte. Centuries later, historians disagreed over which hill had been the site of the town. In the nineteenth century Jacques-Gabriel Bulliot, a wine merchant interested in local history, investigated the site. His excavations helped establish that Mont Beuvray was the home of Bibracte.',
    sources: [
      { label: 'The site museum', url: 'https://www.bibracte.fr/infos-pratiques' },
      { label: 'France’s Ministry of Culture', url: 'https://archeologie.culture.gouv.fr/sources-archeologie/fr/gabriel-bulliot-1817-1902' },
      { label: 'Bibracte’s site history', url: 'https://www.bibracte.fr/en/bibracte-throughout-time' },
    ],
  },
  'Lugdunum': {
    title: 'History of the city of Lugdunum', people: 'Celts',
    place: 'Lyon, France', period: 'First century BC',
    summary: 'The Rhône and Saône meet at Lyon in France. Travellers following either river could reach the same stretch of the Rhône valley here. Celtic communities had already settled in the area when the Roman Senate sent Lucius Munatius Plancus to establish a colony in 43 BC. Among the settlers were veterans of the Roman army. Archaeologists have found evidence of two earlier Celtic settlements, probably home to a people called the Segusiavi. We know the Roman colony as Lugdunum. What the earlier inhabitants called their settlements is less certain.',
    sources: [
      { label: 'Lugdunum Museum', url: 'https://lugdunum.grandlyon.com/en/a-museum-of-sites/lyon-s-origins' },
      { label: 'Livius', url: 'https://www.livius.org/articles/place/lugdunum-lyon' },
    ],
  },
  'Sarai': {
    title: 'History of the city of Sarai', people: 'Mongols',
    place: 'Lower Volga, Russia', period: '13th and 14th centuries',
    summary: 'Batu, a grandson of Genghis Khan, established a capital called Sarai on the lower Volga in what is now Russia. He ruled the western part of the Mongol conquests that became known as the Golden Horde. The khans travelled with their courts, so the place where a ruler conducted business could change with the seasons. Travellers left descriptions of Sarai, but archaeologists have found many settlements from the same period along the river. Researchers still debate which ruins belonged to the places called Old and New Sarai.',
    sources: [
      { label: 'California State University, Northridge', url: 'https://www.csun.edu/~kaddison/MongolRus.htm' },
      { label: 'Encyclopaedia Iranica', url: 'https://www.iranicaonline.org/articles/golden-horde/' },
      { label: 'Archaeology', url: 'https://archaeology.org/issues/may-june-2024/collection/palaces-of-the-golden-horde/lost-cities/' },
    ],
  },
  'Khanbaliq': {
    title: 'History of the city of Khanbaliq', people: 'Mongols',
    place: 'Beijing, China', period: '13th century',
    summary: 'When Khubilai Khan moved his capital south into China, he chose a site in what is now Beijing. The city appears in accounts of the Mongol court as Khanbaliq. Its Chinese name was Dadu, also written Daidu. Khubilai’s builders laid out the capital of the Yuan dynasty around a line running north to south. Later rulers extended that line and built new palaces and ceremonial spaces along it. The northern part of the central axis that crosses Beijing today dates back to the Mongol city.',
    sources: [
      { label: 'UNESCO’s Silk Roads study', url: 'https://en.unesco.org/silkroad/sites/default/files/knowledge-bank-article/the%20silk%20route%20of%20the%20mongols.pdf#page=6' },
      { label: 'Columbia University', url: 'https://afe.easia.columbia.edu/mongols/china/china3_e.htm' },
      { label: 'UNESCO’s Beijing listing', url: 'https://whc.unesco.org/en/list/1714' },
    ],
  },
  'Sparta': {
    title: 'History of the city of Sparta', people: 'Sparta',
    place: 'Sparta, Greece', period: 'Fifth century BC',
    summary: 'Mount Taygetus rises to the west of Sparta in southern Greece. Across the fertile valley of the Eurotas lies the Parnon range. The Spartans drew much of their grain from land worked by people they held in bondage, known as helots. Their labour allowed male citizens to spend much of their time training and serving as soldiers. In the fifth century BC Sparta led an alliance against Athens in the Peloponnesian War. The Spartans eventually defeated Athens, which had long dominated the seas around Greece.',
    sources: [
      { label: 'Visit Greece', url: 'https://www.visitgreece.gr/en/islands/Peloponneso/sparta' },
      { label: 'World History Encyclopedia', url: 'https://www.worldhistory.org/sparta/' },
    ],
  },
  'Amyclae': {
    title: 'History of the city of Amyclae', people: 'Sparta',
    place: 'Amykles, Greece', period: 'Archaic Greece',
    summary: 'Five kilometres south of Sparta in Greece, a hill called Agia Kyriaki rises near the village of Amykles. Here the people of ancient Amyclae worshipped Apollo. They also honoured a young man from Greek legend named Hyacinthus. Pausanias wrote that people believed Hyacinthus lay buried in the base of Apollo’s statue. When Amyclae became part of Sparta, the sanctuary remained an important place of worship. Each year Spartans mourned Hyacinthus at a festival held in his honour. How early the festival began remains uncertain.',
    sources: [
      { label: "Pausanias, Description of Greece, 3.19.3", url: "https://www.theoi.com/Text/Pausanias3B.html" },
      { label: 'The Amyklaion field survey', url: 'https://amyklaion.gr/download.php?fen=stories%2Fstories_0176_1540_1_en.pdf#page=1' },
      { label: 'The excavation project', url: 'https://amyklaion.gr/en/' },
      { label: 'British School at Athens study', url: 'https://www.cambridge.org/core/journals/annual-of-the-british-school-at-athens/article/celebrating-death-at-the-sanctuary-of-orthia-a-prothesis-scene-the-ivory-corpus-and-ritual-landscapes-in-the-archaic-period/07F6B7576E4B69DDFCB051DBF9C07257' },
    ],
  },
  'Therapne': {
    title: 'History of the city of Therapne', people: 'Sparta',
    place: 'Near Sparta, Greece', period: 'Ancient Greece',
    summary: 'Across the Eurotas from Sparta in southern Greece, a group of hills overlooks the plain. Archaeologists have long associated these hills with the place ancient writers called Therapne. Here they found the remains of a shrine known as the Menelaion. The Spartans came to honour Helen and Menelaus, the queen and king whose story Greek poets told in accounts of the Trojan War. The shrine helps us understand how the Spartans remembered those stories. Whether a historical Helen and Menelaus ever lived here is a separate question.',
    sources: [
      { label: 'Sparta excavation report', url: 'https://www.cambridge.org/core/journals/annual-of-the-british-school-at-athens/article/abs/iexcavations-at-sparta-1909-6the-menelaion/F8BD48DDD7AD62456E071F96DBBE592D' },
      { label: 'British School at Athens', url: 'https://www.bsa.ac.uk/2022/02/24/sparta-begins-1906-1910-bsa-sparta-excavations-in-the-sphs-collection/' },
    ],
  },
  'Athens': {
    title: 'History of the city of Athens', people: 'Athens',
    place: 'Athens, Greece', period: 'Fifth century BC',
    summary: 'In Athens, Greece, the Parthenon stands high above the city on the Acropolis. In the fifth century BC the Athenians built temples on this rocky hill to honour Athena, the goddess who protected their city. Much of the daily work of their democracy took place down below in the Agora, an open square surrounded by public buildings. Here members of the council prepared business for the assembly of citizens. Excavations around the square have revealed the meeting places where these officials worked.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/404/' },
      { label: 'Athenian Agora excavations', url: 'https://www.agathe.gr/file?field=PDF&id=Agora%3APublication%3AAgora+Picture+Book+16&path=%2FAgora%2FPDFs%2FPicture+Books%2FAgora+Picture+Book+16.pdf#page=5' },
    ],
  },
  'Piraeus': {
    title: 'History of the city of Piraeus', people: 'Athens',
    place: 'Piraeus, Greece', period: 'Fifth century BC',
    summary: 'Today the port of Piraeus in Greece has three harbours. One of them, Zea, once sheltered Athenian warships. Ancient Athens stood several kilometres inland, leaving a stretch of open country between the city and the ships that supplied it. In the fifth century BC the Athenians built the Long Walls across that gap. Even when an enemy army occupied the countryside, people could still travel between Athens and Piraeus behind those walls. As long as ships could reach the harbour, supplies could reach Athens.',
    sources: [
      { label: 'Visit Greece', url: 'https://www.visitgreece.gr/en/mainland/Attica/Piraeus' },
      { label: 'World History Encyclopedia’s map', url: 'https://www.worldhistory.org/image/1254/piraeus--the-long-walls/' },
      { label: 'World History Encyclopedia’s port history', url: 'https://www.worldhistory.org/Piraeus/' },
    ],
  },
  'Eleusis': {
    title: 'History of the city of Eleusis', people: 'Athens',
    place: 'Elefsina, Greece', period: 'Classical Greece',
    summary: 'At Elefsina in Greece the remains of a road lead into a sanctuary dedicated to Demeter and Persephone. The road was the Sacred Way, which linked ancient Eleusis with Athens. During a festival called the Eleusinian Mysteries, a procession carried sacred objects from Eleusis to the Agora in Athens. Participants later made the journey back to the sanctuary. The two goddesses were closely associated with the growth of crops. Those admitted to the rites promised to keep parts of the ceremony secret.',
    sources: [
      { label: 'Visit Greece', url: 'https://www.visitgreece.gr/en/experiences/culture/archaeological-sites-monuments/archaeological-site-of-elefsina' },
      { label: 'World History Encyclopedia', url: 'https://www.worldhistory.org/Eleusis/' },
    ],
  },
  'Tenochtitlan': {
    title: 'History of the city of Tenochtitlan', people: 'Aztecs',
    place: 'Mexico City, Mexico', period: '14th to 16th centuries',
    summary: 'Where the centre of Mexico City stands today, the Mexica built Tenochtitlan on an island in Lake Texcoco. Causeways linked the island to towns on the shore. In the heart of the city stood the Templo Mayor, a great pyramid with two shrines at its summit. From Tenochtitlan the Mexica ruled an empire with their allies in Texcoco and Tlacopan. After the Spanish conquest, builders raised Mexico City over the old capital. Much of the lake has disappeared, but the foundations of the temple survive.',
    sources: [
      { label: 'Smarthistory', url: 'https://smarthistory.org/templo-mayor-at-tenochtitlan-the-coyolxauhqui-stone-and-an-olmec-mask/' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/412' },
      { label: 'Smarthistory on the Mexica', url: 'https://smarthistory.org/introduction-mexica' },
    ],
  },
  'Texcoco': {
    title: 'History of the city of Texcoco', people: 'Aztecs',
    place: 'Texcoco, Mexico', period: '15th century',
    summary: 'Texcoco was both the name of a lake in the Valley of Mexico and the name of a city on its eastern shore. The city, also written Tetzcoco, became the capital of the Acolhua people. Accounts disagree about when it took that position from a neighbouring town called Coatlinchan. In the fifteenth century Texcoco joined Tenochtitlan and Tlacopan in the Triple Alliance. The three cities ruled much of central Mexico together. The modern town of Texcoco still bears the name of the lake that once lay beside it.',
    sources: [
      { label: 'An Ethnohistory study hosted by UNAM', url: 'https://www.iia.unam.mx/sites/default/files/2022-08/2022-Ethnohistory-Texcoco.pdf#page=5' },
      { label: 'The study of the Aztec Triple Alliance', url: 'https://people.clas.ufl.edu/sgillesp/files/Aztec-Triple-Alliance-1998.pdf#page=4' },
    ],
  },
  'Tlacopan': {
    title: 'History of the city of Tlacopan', people: 'Aztecs',
    place: 'Tacuba, Mexico City, Mexico', period: '15th century',
    summary: 'The name of a long road in Mexico City, the Calzada México-Tacuba, preserves the name of a town that once stood on the western shore of Lake Texcoco. The Spanish called it Tacuba. Its earlier name was Tlacopan, and its rulers were Tepanecs. In the fifteenth century they joined the Mexica of Tenochtitlan and the Acolhua of Texcoco in the Triple Alliance. The three partners came from different peoples. Tlacopan was one of the centres from which they governed the empire we call Aztec.',
    sources: [
      { label: 'The Triple Alliance study', url: 'https://people.clas.ufl.edu/sgillesp/files/Aztec-Triple-Alliance-1998.pdf#page=4' },
      { label: 'Mexico’s National Institute of Anthropology and History', url: 'https://revistas.inah.gob.mx/index.php/antropologia/article/view/20636' },
      { label: 'Mexico City’s cultural directory', url: 'https://mexicocity.cdmx.gob.mx/venues/bajo-puente-de-tacuba-pilares-tlacopan/' },
    ],
  },
  'Memphis': {
    title: 'History of the city of Memphis', people: 'Egypt',
    place: 'Mit Rahina, Egypt', period: 'Old Kingdom',
    summary: 'Near the village of Mit Rahina in Egypt lie the remains of Memphis. During the Old Kingdom officials based here helped the kings govern Egypt. According to a later tradition, a king called Menes founded the city when he united the country. The evidence for Memphis as a capital is firmer than the story of its founding. Across a long stretch of desert from the Giza plateau to Saqqara and beyond, successive generations of rulers built pyramids and tombs in the burial grounds of Memphis.',
    sources: [
      { label: 'Egypt’s Ministry of Tourism and Antiquities', url: 'https://egymonuments.gov.eg/world-heritage/memphis-and-its-necropolis' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/086/' },
    ],
  },
  'Thebes': {
    title: 'History of the city of Thebes', people: 'Egypt',
    place: 'Luxor, Egypt', period: 'Middle and New Kingdoms',
    summary: 'The ancient Egyptians called the city Waset. The Greeks called it Thebes, and today we know it as Luxor in Egypt. On the east bank of the Nile, houses once surrounded the temples of Luxor and Karnak. Generations of Egyptian rulers added buildings and monuments to these temples, making Thebes a centre of religious life for much of Egypt’s history. Across the river on the west bank, workers cut tombs into the rock for generations of pharaohs in the Valley of the Kings.',
    sources: [
      { label: 'Egypt’s Ministry of Tourism and Antiquities', url: 'https://egymonuments.gov.eg/collections/thebes/' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/87' },
    ],
  },
  'Heliopolis': {
    title: 'History of the city of Heliopolis', people: 'Egypt',
    place: 'Cairo, Egypt', period: 'Middle Kingdom',
    summary: 'An obelisk of the pharaoh Senwosret I still stands in the Matariya district of Cairo, Egypt. It once belonged to a temple where the ancient Egyptians worshipped the sun god Ra. They called the town Iunu. The Greeks called it Heliopolis, meaning City of the Sun. The shape of the monument carried a religious meaning too. Egyptians understood the tall shaft of an obelisk as a ray of sunlight made visible in stone. Much of the ancient town now lies beneath the streets of northeast Cairo.',
    sources: [
      { label: 'The Harvard-hosted excavation project', url: 'https://whitelevy.fas.harvard.edu/heliopolis-excavations-italian-archaeological-mission-1903-1906' },
      { label: 'Egypt’s Ministry of Tourism and Antiquities', url: 'https://egymonuments.gov.eg/archaeological-sites/ayn-shams-city/' },
    ],
  },
  'Rome': {
    title: 'History of the city of Rome', people: 'Rome',
    place: 'Rome, Italy', period: 'Roman Republic and Empire',
    summary: 'The Tiber runs through Rome in central Italy. Roman tradition placed a pair of brothers, Romulus and Remus, at the beginning of the city’s history. The story belongs to legend. The buildings that survive beside the river tell us more about how Romans governed the territories they conquered. Under the Republic, the Roman Forum was a meeting place for public business. Later, emperors built a series of new forums nearby. The ruins of these public squares still occupy a large part of central Rome.',
    sources: [
      { label: 'Turismo Roma', url: 'https://www.turismoroma.it/en/page/river-tiber' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/pg.cfm?CID=31&ID_SITE=91&l=EN' },
      { label: 'Turismo Roma on the Forum', url: 'https://www.turismoroma.it/en/places/roman-forum-and-palatine' },
    ],
  },
  'Ostia': {
    title: 'History of the city of Ostia', people: 'Rome',
    place: 'Ostia Antica, Italy', period: 'Roman Republic and Empire',
    summary: 'The ruins of Rome’s ancient port now lie inland from the coast of Italy. When Romans built a fort at Ostia, the Tiber reached the sea here. Soldiers could guard the river mouth and the approach to Rome. As Roman trade grew, merchants used the port to bring goods into the city upriver. Warehouses and apartment buildings filled the town around the old fort. Over the centuries the Tiber deposited so much sand and mud at its mouth that the shoreline moved away from Ostia.',
    sources: [
      { label: 'The archaeological park', url: 'https://ostiaantica.cultura.gov.it/siti-musei/scavi-di-ostia-e-museo-ostiense/' },
      { label: 'World History Encyclopedia', url: 'https://www.worldhistory.org/Ostia/' },
    ],
  },
  'Capua': {
    title: 'History of the city of Capua', people: 'Rome',
    place: 'Santa Maria Capua Vetere, Italy', period: 'Roman Empire',
    summary: 'To find the amphitheatre of ancient Capua in southern Italy, look in the town now called Santa Maria Capua Vetere. Roman builders gave the city one of the largest arenas in the empire. Only the Colosseum in Rome was larger. An inscription found at the site helps explain how two emperors contributed to the building we see today. Hadrian had the amphitheatre restored and decorated with columns and statues. The formal opening of the renovated arena took place under his successor, Antoninus Pius.',
    sources: [
      { label: 'Italy’s national tourism board', url: 'https://www.italia.it/en/campania/things-to-do/5-day-itinerary-for-the-province-of-caserta' },
      { label: 'Italy’s Ministry of Culture', url: 'https://cultura.gov.it/luogo/anfiteatro-campano' },
      { label: 'national guide to the Campanian amphitheatre', url: 'https://www.italia.it/it/campania/santa-maria-capua-vetere/luoghi-della-cultura/anfiteatro-campano' },
    ],
  },
  'Moscow': {
    title: 'History of the city of Moscow', people: 'Russia',
    place: 'Moscow, Russia', period: '12th to 15th centuries',
    summary: 'On the bank of the Moskva River in Russia stands the fortified centre of Moscow, the Kremlin. A chronicle records a meeting between two princes in Moscow in 1147. That tells us the settlement already existed by then. As Moscow’s rulers gained power, the fortress grew into a residence for the grand prince and a centre of religious life. Inside its walls the princes built palaces and churches. Over time they brought in architects from abroad to work alongside Russian builders on the complex.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/545/' },
      { label: 'The Kremlin Museums', url: 'https://kreml.ru/ru/museums/arxitekturnyi-ansambl-moskovskogo-kremlia/istoriia' },
    ],
  },
  'Saint Petersburg': {
    title: 'History of the city of Saint Petersburg', people: 'Russia',
    place: 'Saint Petersburg, Russia', period: 'Early 18th century',
    summary: 'In 1703 Russia began building a fortress on Hare Island in the delta of the Neva. The river flows into the Gulf of Finland, giving ships a route to the Baltic Sea. Russia and Sweden were then fighting for control of these waters. The first walls of the Peter and Paul Fortress were made of earth and timber. Around the fortress grew Saint Petersburg, Russia’s new capital. Architects used the wide stretches of water between the islands as open spaces when they planned the city’s squares.',
    sources: [
      { label: 'The State Museum of the History of St Petersburg', url: 'https://spbmuseum.ru/themuseum/museum_complex/peterpaul_fortress/ppk.php?lang_ui=en' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/0540' },
    ],
  },
  'Novgorod': {
    title: 'History of the city of Novgorod', people: 'Russia',
    place: 'Veliky Novgorod, Russia', period: '12th to 15th centuries',
    summary: 'In Veliky Novgorod in Russia, the Volkhov River separates the fortified Kremlin from the site of the medieval market. Merchants from the trading towns of northern Europe maintained an office here. It was one of four major foreign trading posts of the Hanseatic League, alongside those in London, Bruges and Bergen. Local people also gathered near the market to take part in a public assembly. Many of the churches that stand in the city today date from the centuries when Novgorod governed itself as a republic.',
    sources: [
      { label: 'The Novgorod Museum', url: 'https://novgorodmuseum.ru/visit/sobytiya/i-drevnij-torg-i-knyazhij-dvor' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/0604' },
      { label: 'The Hanseatic League’s trading history', url: 'https://www.hanse.org/en/the-medieval-hanseatic-league/die-kontore' },
    ],
  },
  'Cusco': {
    title: 'History of the city of Cusco', people: 'Inca',
    place: 'Cusco, Peru', period: '15th and 16th centuries',
    summary: 'High in the Andes of Peru, the Inca ruler Pachacuti reshaped Cusco into an imperial capital. The city had places for religious ceremonies and buildings where officials conducted the business of government. Skilled masons fitted large blocks of stone together to form these walls. When Spanish conquerors took Cusco, they built churches and palaces on the stone foundations of Inca buildings. In some streets you can still see the change from one kind of masonry to the other. Cusco remained an important city under Spanish rule.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/273/' },
      { label: 'Smarthistory', url: 'https://smarthistory.org/reframing-art-history/colonial-andes-viceroyalty-of-peru/' },
    ],
  },
  'Ollantaytambo': {
    title: 'History of the city of Ollantaytambo', people: 'Inca',
    place: 'Ollantaytambo, Peru', period: '15th and 16th centuries',
    summary: 'Near the point where the Patakancha joins the Urubamba in Peru, broad stone terraces climb the hills above Ollantaytambo. Inca builders cut channels to carry water through the complex. They made space on the slopes for farming and raised buildings for religious ceremonies. The steep ground also gave defenders an advantage when Spanish forces under Hernando Pizarro attacked in the sixteenth century. Manco Inka defeated them here. The terraces and water channels that survive help explain why the same place could support farmers and shelter an army.',
    sources: [
      { label: 'Peru’s tourism inventory', url: 'https://consultasenlinea.mincetur.gob.pe/fichaInventario/index.aspx?cod_Ficha=938' },
      { label: 'Peru’s tourism board', url: 'https://www.peru.travel/stories/ollantaytambo-an-architectural-jewel-on-the-way-to-machu-picchu' },
    ],
  },
  'Machu Picchu': {
    title: 'History of the city of Machu Picchu', people: 'Inca',
    place: 'Machu Picchu, Peru', period: '15th century',
    summary: 'On a ridge above the Urubamba River in Peru, two mountain peaks rise on either side of Machu Picchu. Inca builders made room for fields and buildings on the steep slopes by constructing terraces. They also brought water from a spring along a channel to a series of fountains. One explanation for the work involved is that Machu Picchu served as a country estate for the emperor Pachacuti and his household. The terraces, fountains and stone buildings give us a clearer picture of how people lived here than of who commissioned the settlement.',
    sources: [
      { label: 'Smarthistory', url: 'https://smarthistory.org/machu-picchu/' },
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/274' },
    ],
  },
  'Timbuktu': {
    title: 'History of the city of Timbuktu', people: 'Mali',
    place: 'Timbuktu, Mali', period: '14th to 16th centuries',
    summary: 'Just north of the Niger River bend in Mali, Timbuktu stood where desert camel caravans met river canoes. Under the Mali and Songhai empires, its mosques at Djinguereber, Sankore and Sidi Yahia drew scholars from across West and North Africa. Families assembled private libraries of manuscripts on law, astronomy, medicine and history, funded by trans-Saharan trade in salt, bullion and paper. Centuries later, local archivists preserved hundreds of thousands of those manuscripts.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/119/' },
      { label: 'Encyclopædia Britannica: Timbuktu', url: 'https://www.britannica.com/place/Timbuktu-Mali' },
    ],
  },
  'Djenné': {
    title: 'History of the city of Djenné', people: 'Mali',
    place: 'Djenné, Mali', period: '250 BCE to 16th century',
    summary: 'On the Inland Niger Delta floodplain in Mali, the older mound of Djenné-Djenno grew from about 250 BCE. Its people traded river rice and dried fish for iron ore, stone and copper. Its successor town of Djenné became a major market linking southern woodlands with Timbuktu and the Sahara. Builders raised mosques and courtyard houses from sun-dried earth bricks, replastering the facades each year after seasonal rains.',
    sources: [
      { label: 'UNESCO', url: 'https://whc.unesco.org/en/list/116/' },
      { label: 'Encyclopædia Britannica: Djenné', url: 'https://www.britannica.com/place/Djenne' },
    ],
  },
  'Gao': {
    title: 'History of the city of Gao', people: 'Mali',
    place: 'Gao, Mali', period: '11th to 16th centuries',
    summary: 'On the eastern bend of the Niger River in Mali, Gao linked trans-Saharan caravan tracks to river transport running west toward Timbuktu and Djenné. Brought into the orbit of the Mali Empire in the fourteenth century, the city later became the capital of the Songhai Empire. Its stepped mud-brick Tomb of Askia, built at the end of the fifteenth century, marks the wealth and reach of Niger-bend states.',
    sources: [
      { label: 'UNESCO: Tomb of Askia', url: 'https://whc.unesco.org/en/list/1139/' },
      { label: 'Encyclopædia Britannica: Gao', url: 'https://www.britannica.com/place/Gao' },
    ],
  },
};
