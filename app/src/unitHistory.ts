import { earlyUnitReading } from './earlyUnitReading';
import { modernUnitReading } from './modernUnitReading';
import { availableToPlayer, itemDescription, itemName, specialUnit, specialUnitEdge, techName, unitRequires } from './data';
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
    summary: 'The Scythians lived on the grasslands north of the Black Sea. Many were nomads who lived in wagons and could shoot a bow from horseback. These nomads had no towns to defend. About 513 BC King Darius of Persia invaded their land. They would not stand and fight. They rode away, and the Persians followed and ran short of supplies. Herodotus says that the Scythians then sent Darius a bird, a mouse, a frog and five arrows. Darius thought that they were giving up. One of his men read it another way: unless you can fly, dig or swim away, these arrows will kill you. The Persians went home.',
    sources: [
      { label: 'Perseids: Herodotus on the gifts', url: 'https://cts.perseids.org/read/greekLit/tlg0016/tlg001/perseus-eng2/4.131.1-4.132.3' },
      { label: 'Fordham University: Herodotus, the Histories', url: 'https://sourcebooks.web.fordham.edu/ancient/herodotus-history.txt' },
      { label: 'Livius: the Scythians', url: 'https://www.livius.org/articles/people/scythians-sacae/' },
      { label: 'The Collector: who were the Scythians?', url: 'https://www.thecollector.com/who-were-the-scythians/' },
      { label: 'Max Planck Institute: how the Scythians lived', url: 'https://www.shh.mpg.de/1968873/miller-scythian-people' },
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
    summary: 'The Roman army took many of its archers from the east, where shooting a bow was a lifelong skill. The Hamian archers came from around Hama, in Syria. In the AD 130s their First Cohort was at Carvoran, a fort just south of Hadrian’s Wall in the north of England. Its men used composite bows, made from several materials instead of wood alone. These shot arrows faster and harder than other bows. Wet weather was bad for the glue, so in Britain the bows had leather cases. The archers kept their own gods. One of their altars, from the AD 160s, is to the Syrian Goddess.',
    sources: [
      { label: 'Roman Army Museum: the Syrian archers on Hadrian’s Wall', url: 'https://romanarmymuseum.com/about/the-syrian-archers-on-hadrians-wall/' },
      { label: 'Roman Inscriptions of Britain: altar to Fortune', url: 'https://romaninscriptionsofbritain.org/inscriptions/1778' },
      { label: 'Roman Inscriptions of Britain: altar to the Syrian Goddess', url: 'https://romaninscriptionsofbritain.org/inscriptions/1792' },
      { label: 'Roman Britain: Carvoran', url: 'https://www.roman-britain.co.uk/places/magnis_carvetiorum' },
      { label: 'Historic England: Carvoran Roman fort', url: 'https://historicengland.org.uk/listing/the-list/list-entry/1010991' },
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
    summary: 'Portuguese traders brought matchlock guns to Japan a few decades before 1575. In that year Takeda Katsuyori, whose cavalry was famous, besieged the castle of Nagashino. Oda Nobunaga came to save it. He had a wooden fence built and put his gunners behind it. The popular account says that 3,000 gunners stood in three rows, one firing while the others loaded, so that the shooting hardly stopped. The Takeda army charged, and after about eight hours it broke and fled. For the next fifty years guns were the most important weapon for Japanese soldiers on foot.',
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
    summary: 'In September 1792 a Prussian army marched on Paris to crush the French Revolution. The Prussians got past the French. On the 20th, French soldiers on a ridge beside the windmill at Valmy threatened the Prussian supply lines. There was little close fighting. For hours the two sides fired cannon at each other. Many of the French were new volunteers, but the gunners were trained men from the old royal army. The Prussians came forward, stopped under the cannon fire and went back. About 500 men were killed or wounded. The next day France became a republic. The poet Goethe, who was with the Prussians, wrote that a new age of the world began there.',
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
  TrenchInfantry: {
    title: 'History of Trench Infantry', place: 'The Western Front, in Belgium and France', period: 'December 1914',
    summary: 'By December 1914 the armies in France and Belgium had dug in. They faced each other from long trenches with open ground between. On Christmas Eve German soldiers in some places put up fir trees and sang carols, and the British sang back. The next day men climbed out without their weapons and met in the middle. They talked, swapped presents and buried their dead. A few kicked a ball about. Nobody had planned it, and it was dangerous. One British sergeant who went out with cigarettes was shot. The truce did not last. The fighting soon began again and went on for almost four more years.',
    sources: [
      { label: 'Oxford University Press: Peter Hart on the Christmas truce', url: 'https://blog.oup.com/2014/12/first-world-war-christmas-truce/' },
      { label: 'National Geographic: the Christmas truce', url: 'https://www.nationalgeographic.com/premium/article/christmas-truce-world-war-i' },
    ],
  },
  Howitzer: {
    title: 'History of the Howitzer', place: 'Liège, Belgium', period: 'August 1914',
    summary: 'A howitzer throws a heavy shell high into the air, so that it drops on its target from above. In August 1914 a ring of twelve forts at Liège, in Belgium, held up the German army. Germany sent two huge new howitzers, later nicknamed Big Bertha. Each shell was 42 centimetres wide and weighed about 800 kilograms. On 15 August they fired at Fort Loncin. The 25th shell set off the fort’s own store of ammunition, and the fort blew up. The last two forts gave up the next day.',
    sources: [
      { label: 'History of War: the 42 cm howitzer', url: 'https://www.historyofwar.org/articles/weapons_42cm_big_bertha.html' },
      { label: 'HistoryNet: the original Big Bertha', url: 'https://historynet.com/42cm-m-gerat-howitzer-the-original-big-bertha/' },
    ],
  },
  EarlyTank: {
    title: 'History of the Early Tank', place: 'Near Soissons, France', period: '31 May 1918',
    summary: 'The first British and French tanks were big, with large crews. The French car maker Louis Renault tried something else. His FT was small and needed only two men. The driver sat in front and the engine was at the back. The other man worked the gun, in a turret that could turn all the way round. The FT first fought on 31 May 1918 near Soissons, against a German advance. More than 3,000 were built before the war ended that November. Most tanks since then have had the same layout.',
    sources: [
      { label: 'The Tank Museum: the Renault FT', url: 'https://tankmuseum.org/ft-17/' },
      { label: 'History of War: the Renault FT', url: 'https://www.historyofwar.org/articles/weapons_ft17.html' },
      { label: 'Australian War Memorial: the FT 17', url: 'https://www.awm.gov.au/visit/exhibitions/bigthingsinstore/tank' },
    ],
  },
  Biplane: {
    title: 'History of the Biplane', place: 'The Western Front', period: '1915 to 1917',
    summary: 'Pilots in the First World War wanted to fire a gun straight ahead, but the propeller was in the way. In April 1915 the French pilot Roland Garros flew into combat with metal wedges on his propeller to turn bullets aside. He shot down several aircraft, then came down behind German lines. His aircraft was captured. Anthony Fokker, a Dutch designer working for Germany, found a better way: a part turned by the engine fired the gun only when no blade was in front of it. For months these guns gave German pilots a great advantage. The most successful British fighter of the war, the Sopwith Camel biplane of 1917, had two. The metal hump over them gave it the name.',
    sources: [
      { label: 'Air & Space Forces Magazine: bullets between the blades', url: 'https://www.airandspaceforces.com/article/0408blades/' },
      { label: 'EBSCO: Fokker aircraft are equipped with machine guns', url: 'https://www.ebsco.com/research-starters/history/fokker-aircraft-are-equipped-machine-guns' },
      { label: 'Spartacus Educational: the Sopwith Camel', url: 'https://spartacus-educational.com/FWWcamel.htm' },
      { label: 'Government of Canada: the Sopwith Camel', url: 'https://www.canada.ca/en/air-force/services/aircraft/sopwith-camel.html' },
      { label: 'Osprey: Austro-Hungarian fighters in 1915', url: 'https://api.pageplace.de/preview/DT0400.9781849087483_A24195592/preview-9781849087483_A24195592.pdf' },
    ],
  },
  Infantry: {
    title: 'History of Infantry', place: 'Omaha Beach, Normandy, France', period: '6 June 1944',
    summary: 'On 6 June 1944 the Allies landed in Normandy to free France from Germany. The hardest beach was the one they called Omaha. Steep slopes rose behind it, and the Germans had built strongpoints there that could fire along the sand. Two American infantry divisions, the 1st and the 29th, came ashore in small boats. Many men in the first wave were hit before they could cross the beach. Small groups, led by sergeants and young officers, found ways up the slopes between the strongpoints. About 2,400 Americans were killed, wounded or missing there by the end of the day. But 34,000 men were ashore.',
    sources: [
      { label: 'U.S. Army: D-Day', url: 'https://www.army.mil/d-day/history.html' },
      { label: 'History of War: Omaha Beach', url: 'https://www.historyofwar.org/articles/battles_omaha_beach.html' },
    ],
  },
  Artillery: {
    title: 'History of Artillery', place: 'El Alamein, Egypt', period: '23 October 1942',
    summary: 'In October 1942 a German and Italian army stood at El Alamein, in Egypt, behind wide minefields. At 9.40 in the evening of 23 October the British Eighth Army opened fire with about 900 guns at the same moment. For fifteen minutes they fired at the enemy’s guns, and silenced most of them. Then there was a short pause. At ten o’clock they began again, and the infantry went forward behind the shells. The battle lasted until 4 November and was a clear Allied victory.',
    sources: [
      { label: 'The London Gazette: the official report on the battle', url: 'https://www.thegazette.co.uk/London/issue/38196/supplement/853/data.pdf' },
      { label: 'Australian War Memorial: El Alamein, 80 years on', url: 'https://www.awm.gov.au/wartime/101/elalamein-80-years-on' },
      { label: 'National Army Museum: the Second Battle of El Alamein', url: 'https://www.nam.ac.uk/explore/battle-alamein' },
    ],
  },
  Tank: {
    title: 'History of the Tank', place: 'Prokhorovka, Russia', period: '12 July 1943',
    summary: 'On 12 July 1943, during the Battle of Kursk, Soviet tanks charged a German tank force near Prokhorovka, in Russia. For decades it was called the biggest tank battle in history. People said that up to 2,000 tanks had met there, and the Soviet commander wrote that the Germans had lost more than 400. Later, historians could read the records of both armies. They found about 900 tanks on the field itself. The Soviets had lost far more than the Germans, and a battle in 1941 had been bigger. The Germans still failed to win at Kursk.',
    sources: [
      { label: 'The Tank Museum: Prokhorovka and the myth of the largest tank battle', url: 'https://tankmuseum.org/?p=12801' },
      { label: 'HistoryNet: a new look at Prokhorovka', url: 'https://historynet.com/a-new-deconstruction-of-prokhorovka/' },
      { label: 'The Past: Prokhorovka', url: 'https://the-past.com/feature/prokhorovka-the-greatest-tank-battle-in-history/' },
    ],
  },
  Fighter: {
    title: 'History of the Fighter', place: 'Over Germany', period: '1943 to 1944',
    summary: 'In 1943 American bombers flew deep into Germany by day and lost many crews. Their fighters could not carry enough fuel to go with them all the way. The answer was the P-51 Mustang, an American aircraft first built for Britain. The British tried it with their own Rolls-Royce Merlin engine, and it became much better at height. With extra fuel tanks it could fly to Berlin and back. On 4 March 1944 Mustangs went with the bombers to Berlin. Hermann Göring, the head of the German air force, later said that this was when he knew the war was lost.',
    sources: [
      { label: 'The National WWII Museum: the P-51 Mustang', url: 'https://www.nationalww2museum.org/visit/museum-campus/us-freedom-pavilion/warbirds/north-american-p-51-mustang' },
      { label: 'History of War: the Mustang as an escort', url: 'https://www.historyofwar.org/articles/weapons_P-51_escort.html' },
      { label: 'History of War: 4 March 1944', url: 'https://www.historyofwar.org/secondworldwar/date/1944_03_04.html' },
      { label: 'Vintage Aviation News: Don Blakeslee’s war', url: 'https://vintageaviationnews.com/warbird-articles/don-blakeslees-war-how-americas-fighting-est-fighter-pilot-shaped-the-legendary-fourth-fighter-group.html' },
    ],
  },
  Bomber: {
    title: 'History of the Bomber', place: 'The Ruhr, Germany', period: '16 to 17 May 1943',
    summary: 'On the night of 16 May 1943, 19 British Lancaster bombers set out to break dams in Germany. They carried a new bomb, designed by Barnes Wallis. It was dropped spinning from very low over the water, and bounced along the surface until it hit the dam. Two dams broke, the Möhne and the Eder. The floods killed more than 1,200 people. Eight of the bombers were lost, and 53 of the 133 men who flew were killed. The raid raised spirits in Britain, but the dams were soon repaired.',
    sources: [
      { label: 'Royal Air Force Museum: the Dams Raid', url: 'https://www.rafmuseum.org.uk/documents/podcasts/transcripts/the_dams_raid.pdf' },
      { label: 'Durham University: the cost of the Dambusters raid', url: 'https://dur.ac.uk/research/current/thought-leadership/2025/01/dambusters-raid-a-feat-of-courage-and-skill-whose-cost-outweighed-its-achievement/' },
      { label: 'History Hit: the Dambusters raid', url: 'https://www.historyhit.com/what-was-the-dambusters-raid-in-world-war-two/' },
    ],
  },
  MechanisedInfantry: {
    title: 'History of Mechanised Infantry', place: 'Vietnam', period: 'From 1960',
    summary: 'The American M113 was a metal box on tracks that carried eleven soldiers and a crew of two. It was made of aluminium, which kept it light enough to travel by air and to float across slow rivers. Production began in 1960. South Vietnam’s army used it from 1962, and its enemies called it the green dragon. At first many of them ran from it. At Ap Bac on 2 January 1963 they stood their ground and shot the gunners, who sat in the open on top. Armies still used M113s sixty years later.',
    sources: [
      { label: 'HistoryNet: the M113 from Vietnam to Ukraine', url: 'https://historynet.com/m113-apc-ukraine-war/' },
      { label: 'HistoryNet: the green dragon', url: 'https://www.historynet.com/the-green-dragon-puts-the-scare-in-the-viet-cong.htm' },
      { label: 'HistoryNet: the M113A1', url: 'https://www.historynet.com/arsenal-m113a1-personnel-carrier.htm' },
      { label: 'U.S. Department of State: the battle of Ap Bac', url: 'https://history.state.gov/historicaldocuments/frus1961-63v03/d1' },
    ],
  },
  RocketArtillery: {
    title: 'History of Rocket Artillery', place: 'Iraq and Kuwait', period: 'February 1991',
    summary: 'Most guns fire one shell at a time. A rocket launcher can fire many rockets almost at once. The United States, Britain, Germany and France developed one together, called the MLRS, and it entered service in 1983. It carries twelve rockets on a tracked vehicle and can fire them all in less than a minute, then drive away. It was first used in war in February 1991, against Iraq’s army. Each rocket scattered hundreds of small bombs. The Iraqis are said to have called it “steel rain”.',
    sources: [
      { label: 'Lockheed Martin: thunder in the desert', url: 'https://lockheedmartin.com/en-us/news/features/history/mlrs.html' },
      { label: 'War History: the Multiple Launch Rocket System', url: 'https://warhistory.org/2015/08/30/multiple-launch-rocket-system-227-mm-mlrs-the-gridsmasher/' },
      { label: 'US Army: MLRS chronology', url: 'https://history.redstone.army.mil/miss-mlrs.html' },
    ],
  },
  MainBattleTank: {
    title: 'History of the Main Battle Tank', place: 'The desert of southern Iraq', period: '26 February 1991',
    summary: 'On 26 February 1991, in the Gulf War, a small American force drove through a sandstorm in the Iraqi desert. It had nine Abrams tanks and some lighter vehicles, led by Captain H. R. McMaster. The crews could see very little by eye, but their sights showed the heat of other vehicles. Coming over a low rise, they found Iraqi tanks dug in and facing another way. McMaster wrote that his men destroyed about 50 tanks in 23 minutes and lost nobody. The battle is called 73 Easting, after a line on the map.',
    sources: [
      { label: 'HistoryNet: H. R. McMaster on 73 Easting', url: 'https://www.historynet.com/learned-battle-73-easting.htm' },
      { label: 'John D. Gresham: the Battle of 73 Easting', url: 'https://www.defensemedianetwork.com/stories/gulf-war-battle-of-73-easting-and-the-road-to-the-synthetic-battlefield/' },
    ],
  },
  JetFighter: {
    title: 'History of the Jet Fighter', place: 'North Korea', period: '1950 to 1953',
    summary: 'The Korean War was the first in which jets on both sides often fought each other. In November 1950 a fast new fighter with swept-back wings, the Soviet MiG-15, appeared near the Chinese border. The United States sent its own swept-wing jet, the F-86 Sabre. They met so often in one corner of North Korea that pilots named it MiG Alley. The Sabres came from so far away that they had fuel for only about 20 minutes there. Many of the MiG pilots were secretly Russian. Both governments knew, but neither said so in public for about 40 years.',
    sources: [
      { label: 'Air & Space Forces Magazine: MiG Alley', url: 'https://www.airandspaceforces.com/article/0410alley/' },
      { label: 'Forces News: how Korea changed aerial warfare', url: 'https://www.forcesnews.com/news/jets-fore-how-korea-changed-aerial-warfare' },
    ],
  },
  JetBomber: {
    title: 'History of the Jet Bomber', place: 'Dayton, Ohio, and Seattle, Washington', period: '1948 to 1952',
    summary: 'In October 1948 Boeing engineers came to Dayton, Ohio, with plans for a big bomber driven by propellers. The officer in charge told them that it would never fly, and that he wanted jets. They shut themselves in a hotel room for the weekend. By Monday they had a new plan, with swept-back wings and eight jet engines, and a small wooden model. They were not starting from nothing, for they had already built a smaller jet bomber. The B-52 first flew on 15 April 1952. Boeing built more than 740, and some are still flying.',
    sources: [
      { label: 'U.S. Air Force history office: the B-52’s first flight', url: 'https://www.dvidshub.net/news/562881/b-52s-first-flight-future-failure-living-legend' },
      { label: 'HistoryLink: the B-52 takes its first flight', url: 'https://www.historylink.org/file/3565' },
      { label: 'MiGFlug: the B-52 was designed in a hotel room', url: 'https://migflug.com/afterburner/b-52-stratofortress-designed-weekend-hotel-van-cleve-1948/' },
    ],
  },
  HunterKiller: {
    title: 'History of the Hunter-Killer', place: 'United States', period: '2014 to 2015',
    summary: 'One real forerunner of the game’s Hunter-Killer was a four-legged robot built to carry military supplies. It was made by Boston Dynamics, in the United States. It could take about 180 kilograms over rough ground and find its own way. Marines tried it on an exercise in Hawaii in 2014. It walked well, but its petrol engine was so loud that it gave away where they were. A smaller electric one, called Spot, was quiet but could carry only about 18 kilograms. At the end of 2015 the Marines put both into storage.',
    sources: [
      { label: 'The Register: the Marines and the noisy robot', url: 'https://www.theregister.co.uk/2015/12/29/us_marines_kill_off_bigdog_robot/' },
      { label: 'Stars and Stripes: the Marines’ robot dogs', url: 'https://www.stripes.com/branches/marine_corps/marines-send-robodogs-to-the-pound-1.386627' },
    ],
  },
  CombatDrone: {
    title: 'History of the Combat Drone', place: 'United States, Bosnia and Afghanistan', period: '1995 to 2001',
    summary: 'The Predator was a small American aircraft with no one on board. Its crew flew it from the ground. In 1995 it was sent to watch the war in Bosnia, and for several years it only watched. It could find a target, but something else had to come and hit it. So in early 2001 the Air Force tested one with a missile under its wing. After the attacks of 11 September it went to Afghanistan. Predator number 3034 was the first Predator to fire a Hellfire missile in combat there. It now hangs in a museum in Washington.',
    sources: [
      { label: 'Air & Space Forces Magazine: how the Predator grew teeth', url: 'https://www.airandspaceforces.com/article/0709predator/' },
      { label: 'Air & Space Forces Magazine: elegy for the Predator', url: 'https://www.airandspaceforces.com/article/Elegy-for-the-Predator' },
    ],
  },
  AutonomousArmour: {
    title: 'History of Autonomous Armour', place: 'Germany and Poland', period: '1942 to 1944',
    summary: 'Armies wanted tanks without crews long before computers could drive them. In 1942 Germany began to use the Goliath, a tracked vehicle just over half a metre high and packed with explosives. It was steered from a distance with a joystick, through a cable about 650 metres long. It was meant to blow up tanks and strongpoints, and itself with them. More than 7,500 were built, but they were slow and easy to stop. In the Warsaw Uprising of 1944 Polish fighters cut the cables. The Goliath was an early remote-controlled military vehicle, but a soldier still had to steer it.',
    sources: [
      { label: 'HistoryNet: the Goliath tracked mine', url: 'https://historynet.com/goliath-tracked-mine-the-beetle-that-started-the-rov-craze/' },
      { label: 'Military History Matters: the Goliath tracked mine', url: 'https://military-history.org/articles/back-to-the-drawing-board.htm' },
      { label: 'GRYF Museum: a Goliath', url: 'https://muzeumgryf.pl/en/eksponaty/sd-kfz-302-goliath-en/' },
    ],
  },
  StealthFighter: {
    title: 'History of the Stealth Fighter', place: 'United States and Syria', period: '1997 to 2014',
    summary: 'The American F-22 Raptor was made to be very hard to see on radar. It can also fly faster than sound for a long time without the extra burst of fuel that most fighters need. It first flew on 7 September 1997 and entered service in December 2005. After the Cold War the United States cut its plans, as budgets shrank and people argued about how many it needed. Only 195 were built, counting test aircraft. It was designed to fight other aircraft. Yet when it first went into battle, over Syria in September 2014, its target was a command centre on the ground.',
    sources: [
      { label: 'Air & Space Forces Magazine: the F-22 Raptor', url: 'https://www.airandspaceforces.com/weapons-platforms/f-22/' },
      { label: 'U.S. Air Force: twenty years of the F-22', url: 'https://www.dvidshub.net/news/printable/562494' },
      { label: 'Lockheed Martin: the F-22', url: 'https://lockheedmartin.com/en-us/news/features/history/f-22.html' },
      { label: 'Air & Space Forces Magazine: the F-22 in Syria', url: 'https://www.airandspaceforces.com/PDF/MagazineArchive/Magazine%20Documents/2015/November%202015/1115quarterback.pdf' },
    ],
  },
  StealthBomber: {
    title: 'History of the Stealth Bomber', place: 'Missouri to Afghanistan', period: '1989 to 2001',
    summary: 'The American B-2 Spirit has no tail and almost no body. It is one wide wing, shaped so that radar can hardly find it. It first flew on 17 July 1989. Each one cost so much that only 21 were built. In October 2001 B-2s flew from Missouri to bomb Afghanistan. They crossed the Pacific, and other aircraft gave them fuel in the air on the way. One flight lasted more than 44 hours. The two pilots took turns to rest on a camp bed behind their seats.',
    sources: [
      { label: 'Air & Space Forces Magazine: the B-2 Spirit', url: 'https://www.airandspaceforces.com/weapons/b-2/' },
      { label: 'Air & Space Forces Magazine: B-2 facts and flights', url: 'https://www.airandspaceforces.com/PDF/MagazineArchive/Magazine%20Documents/2016/March%202016/0316classics.pdf' },
      { label: 'USO: inside the longest bombing run ever', url: 'https://www.uso.org/stories/253-inside-the-longest-bombing-run-ever' },
    ],
  },
};

// A unit has one introduction and one source list, including the longer reading.
for (const [kind, reading] of Object.entries({ ...earlyUnitReading, ...modernUnitReading })) {
  const article = UNIT_HISTORY[kind as UnitKind]!;
  article.more = reading.more;
  article.sources = [...article.sources, ...reading.sources];
}

/** What a unit does in the game, from the live rules: the technology it needs, its numbers and what it is good at. A
 * people's own unit is named, with what sets it apart. */
export function unitInGame(unit: UnitKind, faction: Faction | undefined, industry: boolean): string {
  const item = { kind: 'Unit', unit } as const;
  if (faction && !availableToPlayer(faction, item, industry)) return 'Your people can’t train it.';
  const own = itemName(item, faction);
  const tech = unitRequires(unit, industry);
  const edge = faction && specialUnit(faction) === unit ? specialUnitEdge(faction) : '';
  const text = itemDescription(item, faction, industry).replace(`${own} replaces ${itemName(item)}: `, '').replace(/^0 strength, /, '');
  return [
    ...(own === itemName(item) ? [] : [`Your people train the ${own} instead`, ...(edge ? [edge.charAt(0).toUpperCase() + edge.slice(1)] : [])]),
    ...(tech && !text.includes(`Needs ${techName(tech, industry)}`) ? [`Needs ${techName(tech, industry)}`] : []),
    text,
  ].map((line) => line.endsWith('.') ? line : `${line}.`).join(' ');
}
