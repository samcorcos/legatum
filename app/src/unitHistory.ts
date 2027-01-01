import { SPECIAL_UNIT, availableToPlayer, itemDescription, itemName, specialUnitEdge, techName, unitRequires } from './data';
import type { Faction, UnitKind } from './types';
import type { HistoryReading } from './wonderHistory';

/** History articles for the units (#4839), earliest eras first. They hold history only: what each one does in the game
 * comes from `unitInGame`. What each source supports is listed in docs/design/unit-history-sources.md. */
export const UNIT_HISTORY: Partial<Record<UnitKind, HistoryReading>> = {
  Scout: {
    title: 'History of the Scout', place: 'Kadesh, Syria', period: 'About 1274 BC',
    summary: 'About 1274 BC the pharaoh Ramesses II marched north from Egypt to Kadesh, in Syria, to fight the Hittites. Two men told him that the enemy was still far away, near Aleppo. It was a lie, and the Hittite king had sent them to tell it. As the Egyptians made camp, one of their scouts brought in two Hittite scouts. They were beaten until they talked. The Hittite army, they said, was hidden behind Kadesh, ready to fight. The pharaoh scolded his officers for not knowing. It was almost too late, for the Hittites attacked before the rest of his army had arrived.',
    sources: [
      { label: 'Fordham University: the Egyptian account of Kadesh', url: 'https://sourcebooks.web.fordham.edu/ancient/1294BC-egypt-kadesh.asp' },
      { label: 'The Collector: the Battle of Kadesh', url: 'https://www.thecollector.com/battle-of-kadesh/' },
      { label: 'Biblical Archaeology Society: the Battle of Kadesh', url: 'https://library.biblicalarchaeology.org/sidebar/the-battle-of-kadesh/' },
      { label: 'Warlord Games: the Battle of Kadesh', url: 'https://warlordgames.com/?p=55720' },
    ],
  },
  Settler: {
    title: 'History of the Settler', place: 'Thera to Cyrene, now in Libya', period: 'About 630 BC',
    summary: 'Herodotus tells how people from the Greek island of Thera founded the city of Cyrene, in Libya, about 630 BC. No rain had fallen on Thera for seven years. An oracle told the islanders to found a city in Libya, so they chose men to go, and brothers drew lots. Two ships set out, but the settlers soon gave up and came home. The people on the shore threw things at the ships and would not let them land. So they sailed back. They lived for two years on an island and six on the coast before they moved to Cyrene. It became the chief city of its region.',
    sources: [
      { label: 'Fordham University: Herodotus on the founding of Cyrene', url: 'https://sourcebooks.web.fordham.edu/ancient/630cyrene.asp' },
      { label: 'Livius: Cyrene', url: 'https://livius.org/articles/place/cyrene' },
    ],
  },
  Spearman: {
    title: 'History of the Spearman', place: 'Lagash, now in Iraq', period: 'About 2450 BC',
    summary: 'About 2450 BC the city of Lagash fought its neighbour Umma over land on their border. Both cities were in what is now Iraq. Lagash won, and its ruler Eannatum had the victory carved on a slab of stone. In one scene he leads his soldiers forward in a tight block. They have helmets, shields and long spears, and they walk over the bodies of their enemies. In another, vultures carry off the heads of the dead, so the stone is known today as the Stele of the Vultures. Seven pieces of it survive, and they are kept in the Louvre in Paris.',
    sources: [
      { label: 'Louvre: the Stele of the Vultures', url: 'https://collections.louvre.fr/en/ark:/53355/cl010121794' },
      { label: 'Archaeology magazine: cuneiform and warfare', url: 'https://archaeology.org/issues/may-june-2016/collection/cuneiform-warfare' },
      { label: 'University of Oxford, Cuneiform Digital Library: Eannatum', url: 'https://cdli.ox.ac.uk/wiki/doku.php?id=eanatum' },
    ],
  },
  Archer: {
    title: 'History of the Archer', place: 'Nubia and Egypt', period: 'About 2000 BC',
    summary: 'The ancient Egyptians called Nubia, the country to their south, Ta-Seti, the Land of the Bow. They saw how well Nubians could shoot, and took Nubian archers into their own army. About 2000 BC a governor named Mesehti was buried at Asyut, in Egypt, with a wooden model of forty of them. The archers march barefoot in ten rows of four. Each man has a bow in one hand and a bunch of arrows in the other. The artist gave them different faces and heights. The model is now in the Egyptian Museum in Cairo.',
    sources: [
      { label: 'Egypt Museum: model of Nubian archers', url: 'https://egypt-museum.com/model-of-nubian-archers/' },
      { label: 'American Society of Overseas Research: Nubian archery', url: 'https://www.asor.org/wp-content/uploads/2022/04/Zielinkski_New_insights_into_Nubian_archery.pdf' },
      { label: 'Ancient Egypt and Archaeology: the tomb of Mesehti', url: 'https://www.ancient-egypt.co.uk/cairo%20museum/cm,%20models/pages/egpytian_museum_cairo_5010.htm' },
    ],
  },
  Horseman: {
    title: 'History of the Horseman', place: 'Scythia, now mostly in Ukraine', period: 'About 513 BC',
    summary: 'The Scythians lived on the grasslands north of the Black Sea. They had no towns to defend, they lived in wagons, and they could all shoot a bow from horseback. About 513 BC King Darius of Persia invaded their land. They would not stand and fight. They rode away, and the Persians followed and ran short of supplies. Herodotus says that the Scythians then sent Darius a bird, a mouse, a frog and five arrows. Darius thought that they were giving up. One of his men read it another way: unless you can fly, dig or swim away, these arrows will kill you. The Persians went home.',
    sources: [
      { label: 'Perseids: Herodotus on the gifts', url: 'https://cts.perseids.org/read/greekLit/tlg0016/tlg001/perseus-eng2/4.131.1-4.132.3' },
      { label: 'Fordham University: Herodotus, the Histories', url: 'https://sourcebooks.web.fordham.edu/ancient/herodotus-history.txt' },
      { label: 'Livius: the Scythians', url: 'https://www.livius.org/articles/people/scythians-sacae/' },
      { label: 'The Collector: who were the Scythians?', url: 'https://www.thecollector.com/who-were-the-scythians/' },
    ],
  },
  Phalangite: {
    title: 'History of the Phalangite', place: 'Macedonia and Greece', period: '338 BC',
    summary: 'King Philip II of Macedonia gave his men on foot a much longer spear, the sarissa. It was about six metres long and took both hands to hold, so their shields had to be smaller. They fought in a phalanx, a close block many rows deep. The Greek historian Polybius worked out that the points of the first five rows all reached past the front man. In 338 BC Philip beat Athens and Thebes at Chaeronea, and Greece lost its independence. Alexander the Great led the same kind of army as far as India. The phalanx had one great weakness: it needed flat, open ground.',
    sources: [
      { label: 'Livius: the phalanx', url: 'https://www.livius.org/articles/concept/phalanx/' },
      { label: 'Livius: the Battle of Chaeronea', url: 'https://www.livius.org/articles/battle/chaeronea-338-bce/' },
      { label: 'Fordham University: Polybius on the phalanx', url: 'https://sourcebooks.web.fordham.edu/ancient/polybius-maniple.asp' },
    ],
  },
  CompositeArcher: {
    title: 'History of the Composite Archer', place: 'Hadrian’s Wall, England', period: 'AD 130s to 160s',
    summary: 'The Roman army took many of its archers from the east, where shooting a bow was a lifelong skill. The Hamian archers came from around Hama, in Syria. In the AD 130s their First Cohort was at Carvoran, a fort on Hadrian’s Wall in the north of England. Its men used composite bows, made from several materials instead of wood alone. These shot arrows faster and harder than other bows. Wet weather was bad for the glue, so in Britain the bows had leather cases. The archers kept their own gods. One of their altars, from the AD 160s, is to the Syrian Goddess.',
    sources: [
      { label: 'Roman Army Museum: the Syrian archers on Hadrian’s Wall', url: 'https://romanarmymuseum.com/about/the-syrian-archers-on-hadrians-wall/' },
      { label: 'Roman Inscriptions of Britain: altar to Fortune', url: 'https://romaninscriptionsofbritain.org/inscriptions/1778' },
      { label: 'Roman Inscriptions of Britain: altar to the Syrian Goddess', url: 'https://romaninscriptionsofbritain.org/inscriptions/1792' },
      { label: 'Roman Britain: Carvoran', url: 'https://www.roman-britain.co.uk/places/magnis_carvetiorum' },
    ],
  },
  Cataphract: {
    title: 'History of the Cataphract', place: 'Carrhae, now in Turkey', period: '53 BC',
    summary: 'In 53 BC the Roman general Crassus marched into the Parthian Empire with about 40,000 men. Near Carrhae he met about 10,000 horsemen. Most were archers, but about a thousand were cataphracts, armoured men with long spears on armoured horses. Plutarch says that they hid their armour under coats and skins. At a signal they threw these off and “shone like lightning”. The Romans had to stand close together to keep the armoured riders out, which made them an easy target for the archers. Crassus was killed, and about 20,000 of his men died.',
    sources: [
      { label: 'Plutarch: Life of Crassus', url: 'https://classics.mit.edu/Plutarch/crassus.html' },
      { label: 'HistoryNet: the Battle of Carrhae', url: 'https://historynet.com/what-we-learned-from-the-battle-of-carrhae/' },
      { label: 'EBSCO: the Battle of Carrhae', url: 'https://www.ebsco.com/research-starters/military-history-and-science/battle-carrhae' },
      { label: 'Livius: Carrhae', url: 'https://www.livius.org/articles/battle/carrhae-53-bce/' },
    ],
  },
  Pikeman: {
    title: 'History of the Pikeman', place: 'Switzerland and Lorraine', period: '1476 to 1477',
    summary: 'Charles the Bold, Duke of Burgundy, had a modern army, with armoured horsemen, archers and hundreds of guns. The Swiss met it on foot. Most of them carried long pikes or halberds, and they advanced in large, tight blocks. They beat Charles at Grandson in March 1476, where they captured about 400 of his guns and a rich treasure. They beat him again at Murten in June. In January 1477 they helped the Duke of Lorraine to fight him at Nancy, and Charles was killed. After that, rulers all over Europe hired Swiss soldiers, and other countries trained pikemen like them.',
    sources: [
      { label: 'Swiss National Museum: the Battle of Grandson', url: 'https://blog.nationalmuseum.ch/en/2020/06/the-battle-of-grandson/' },
      { label: 'Swiss National Museum: the Battle of Murten', url: 'https://blog.nationalmuseum.ch/en/2024/06/the-battle-of-murten/' },
      { label: 'Historical Dictionary of Switzerland: the Burgundian Wars (in German)', url: 'https://hls-dhs-dss.ch/de/articles/008881/' },
      { label: 'Warfare in the Medieval World: the Burgundian Wars', url: 'https://erenow.org/ww/warfareinthemedievalworld/29.php' },
    ],
  },
  Crossbowman: {
    title: 'History of the Crossbowman', place: 'Crécy, France', period: '26 August 1346',
    summary: 'Crossbowmen from Genoa, in Italy, were famous, and rulers across Europe hired them. A crossbow hit hard but was slow to load, so each man had a large shield, the pavise, to protect him meanwhile. On 26 August 1346 King Philip VI of France sent his Genoese against the English at Crécy. They were tired from a long march, and their shields were still with the baggage. The English archers could shoot much faster. A chronicler wrote that their arrows flew so thickly that “it seemed snow”. The Genoese turned back, and the French knights rode them down.',
    sources: [
      { label: 'Fordham University: Froissart on Crécy', url: 'https://sourcebooks.web.fordham.edu/source/froissart1.asp' },
      { label: 'History Hit: the Battle of Crécy', url: 'https://www.historyhit.com/facts-about-the-battle-of-crecy/' },
      { label: 'British Battles: the Battle of Crécy', url: 'https://www.britishbattles.com/one-hundred-years-war/battle-of-crecy/' },
      { label: 'War History: the Battle of Crécy', url: 'https://warhistory.org/2015/12/26/battle-of-crecy-august-26-1346/' },
    ],
  },
  Knight: {
    title: 'History of the Knight', place: 'Courtrai, now in Belgium', period: '11 July 1302',
    summary: 'On 11 July 1302 French knights attacked an army of townsmen at Courtrai, in Flanders. The townsmen were weavers and other workers, and they fought on foot. Ditches and soft ground spoiled the knights’ charge. The Flemings held their line with pikes and with a heavy spiked staff called the goedendag, which means “good day”. The Flemings pulled the French commander, Robert of Artois, from his horse and killed him. The winners took hundreds of pairs of golden spurs from the dead, so this is called the Battle of the Golden Spurs. It was an early sign that men on foot could stop knights.',
    sources: [
      { label: 'EBSCO: the Battle of Courtrai', url: 'https://www.ebsco.com/research-starters/military-history-and-science/battle-courtrai' },
      { label: 'EBSCO: the Battle of the Golden Spurs', url: 'https://www.ebsco.com/research-starters/military-history-and-science/battle-golden-spurs' },
      { label: 'War History: Courtrai, 1302', url: 'https://warhistory.org/article/courtrai-1302?amp=0' },
    ],
  },
  Musketman: {
    title: 'History of the Musketman', place: 'The Netherlands', period: '1594',
    summary: 'A musket was slow to load. In the 1590s the Dutch, who were fighting Spain, found a way round this. On 8 December 1594 Count William Louis of Nassau wrote to his cousin Maurice with an idea. A Roman army manual told how ranks of men threw their javelins in turn. Musketeers could do the same. The first rank would fire together and march to the back to reload while the next rank fired. He drew the men as rows of little dots. If Maurice found the idea funny, he asked him to laugh about it only in private, among friends.',
    sources: [
      { label: 'Militaire Spectator: Geoffrey Parker on the letter of 1594', url: 'https://militairespectator.nl/sites/default/files/teksten/bestanden/2003-0177-01-0052.PDF' },
      { label: 'The Collector: changes in early modern warfare', url: 'https://www.thecollector.com/developments-revolutionized-early-modern-european-warfare/' },
    ],
  },
  Arquebusier: {
    title: 'History of the Arquebusier', place: 'Nagashino, Japan', period: '1575',
    summary: 'Portuguese traders brought matchlock guns to Japan a few decades before 1575. In that year Takeda Katsuyori, whose cavalry was famous, besieged the castle of Nagashino. Oda Nobunaga came to save it. He had a wooden fence built and put his gunners behind it. The popular account says that there were 3,000 of them, in three rows. One row fired while the others loaded, so the shooting hardly stopped. The Takeda army charged, and after about eight hours it broke and fled. For the next fifty years guns were the most important weapon for Japanese soldiers on foot.',
    sources: [
      { label: 'Japan Tourism Agency: the Battle of Nagashino', url: 'https://www.mlit.go.jp/tagengo-db/common/001654005.pdf' },
      { label: 'HistoryNet: what we learned from Nagashino', url: 'https://www.historynet.com/learned-nagashino-1575' },
      { label: 'Aichi Prefecture: the gun battle of Nagashino', url: 'https://www.aichinow.pref.aichi.jp/en/columns/detail/37' },
      { label: 'Militaire Spectator: Geoffrey Parker on volley fire', url: 'https://militairespectator.nl/sites/default/files/teksten/bestanden/2003-0177-01-0052.PDF' },
    ],
  },
  Cuirassier: {
    title: 'History of the Cuirassier', place: 'Roundway Down, England', period: '13 July 1643',
    summary: 'By the English Civil War few soldiers still wore full armour. Sir Arthur Hesilrige’s horsemen, who fought for Parliament, did. The overlapping plates made people call the men “Lobsters”. On 13 July 1643 the King’s cavalry charged them at Roundway Down, in Wiltshire. The Lobsters got in the way of their own side’s cannon, which could not fire, and they were driven from the field. Captain Richard Atkyns chased Hesilrige and fired at him, but the bullets bounced off his armour. Atkyns took him prisoner, and then Hesilrige’s men rescued him. They later gave up their armour.',
    sources: [
      { label: 'British Battles: the Battle of Roundway Down', url: 'https://britishbattles.com/the-battle-of-roundway-down' },
      { label: 'Newcastle University: the Battle of Roundway Down', url: 'https://britishcivilwars.ncl.ac.uk/?p=729' },
      { label: 'Osprey Publishing: Steel Lobsters', url: 'https://www.ospreypublishing.com/ca/steel-lobsters-9781472863577/' },
    ],
  },
  Rifleman: {
    title: 'History of the Rifleman', place: 'Britain', period: 'From 1800',
    summary: 'In 1800 the British Army set up a small corps to try out a new rifle, made by Ezekiel Baker of London. It was slower to load than a musket, but it was much more accurate and shot further. Baker wrote that he could fire it “with certainty” at 200 yards, about 180 metres. The riflemen wore green jackets instead of red ones, so they were harder to see. They were taught to work in pairs and to decide things for themselves, not to stand in a line and wait for orders. The corps was soon known as the 95th, and Baker’s rifle stayed in use until the late 1830s.',
    sources: [
      { label: 'National Army Museum: the Rifle Brigade', url: 'https://www.nam.ac.uk/explore/rifle-brigade-prince-consorts-own' },
      { label: 'Pitt Rivers Museum: the Baker rifle', url: 'https://england.prm.ox.ac.uk/englishness-baker-rifle.html' },
      { label: 'American Rifleman: the Baker rifle', url: 'https://www.americanrifleman.org/content/mine-beat-them-all-great-britain-s-baker-infantry-rifle' },
    ],
  },
  FieldCannon: {
    title: 'History of the Field Cannon', place: 'Valmy, France', period: '20 September 1792',
    summary: 'In September 1792 a Prussian army marched on Paris to crush the French Revolution. On the 20th the French blocked its way on a ridge at Valmy, beside a windmill. There was little close fighting. For hours the two sides fired cannon at each other. Many of the French were new volunteers, but the gunners were trained men from the old royal army. The Prussians came forward, stopped under the cannon fire and went back. About 500 men were killed or wounded. The next day France became a republic. The poet Goethe, who was with the Prussians, wrote that a new age of the world began there.',
    sources: [
      { label: 'EBSCO: the Battle of Valmy', url: 'https://ebsco.com/research-starters/military-history-and-science/battle-valmy' },
      { label: 'War History: the Battle of Valmy', url: 'https://warhistory.org/2018/04/10/battle-of-valmy-20-september-1792/' },
      { label: 'New World Encyclopedia: the Battle of Valmy', url: 'https://newworldencyclopedia.org/entry/Battle_of_Valmy' },
    ],
  },
  Cavalry: {
    title: 'History of Cavalry', place: 'Balaklava, Crimea', period: '25 October 1854',
    summary: 'On 25 October 1854, in the Crimean War, Lord Raglan saw Russian soldiers taking away guns that they had captured. He sent the British cavalry an order to stop them. It did not say clearly which guns he meant. From the valley the commanders could see only a Russian battery at the far end. So about 670 men of the Light Brigade rode more than a mile towards it, while guns fired at them from three sides. Some reached the battery but had to turn back. About 260 men were killed or wounded. Tennyson’s poem, The Charge of the Light Brigade, made their ride famous.',
    sources: [
      { label: 'National Army Museum: the Battle of Balaklava', url: 'https://www.nam.ac.uk/explore/battle-balaklava' },
      { label: 'Historic UK: the Charge of the Light Brigade', url: 'https://www.historic-uk.com/HistoryUK/HistoryofBritain/The-Charge-of-the-Light-Brigade/' },
      { label: 'The Collector: the Charge of the Light Brigade', url: 'https://www.thecollector.com/charge-light-brigade-valley-death/' },
    ],
  },
};

/** What a unit does in the game, from the live rules: the technology it needs, its numbers and what it is good at. A
 * people's own unit is named, with what sets it apart. */
export function unitInGame(unit: UnitKind, faction: Faction | undefined, industry: boolean): string {
  const item = { kind: 'Unit', unit } as const;
  if (faction && !availableToPlayer(faction, item, industry)) return 'Your people can’t train it.';
  const own = itemName(item, faction);
  const tech = unitRequires(unit, industry);
  const text = itemDescription(item, faction, industry).replace(`${own} replaces ${itemName(item)}: `, '').replace(/^0 strength, /, '');
  return [
    ...(own === itemName(item) ? [] : [`Your people train the ${own} instead`, ...(faction && SPECIAL_UNIT[faction] === unit ? [specialUnitEdge(faction)] : [])]),
    ...(tech && !text.includes(`Needs ${techName(tech, industry)}`) ? [`Needs ${techName(tech, industry)}`] : []),
    text,
  ].map((line) => line.endsWith('.') ? line : `${line}.`).join(' ');
}
