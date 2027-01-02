import type { HistoryReading } from './wonderHistory';

// The names used by unit_name_for. See docs/design/named-unit-history-sources.md.
export const namedUnitHistory: Record<string, HistoryReading> = {
  'Tagmatic Soldier': {
    title: 'History of the Tagmatic Soldier', place: 'Constantinople, Byzantine Empire', period: 'From the 700s',
    summary: 'A soldier in the Byzantine tagmata served in a standing army in and around the imperial capital of Constantinople. In the eighth century Emperor Constantine V took guards whose work was largely ceremonial and made them a force ready to fight. He had reason to keep men he could trust close at hand. An army under a rival commander could threaten his throne. With the tagmata at his side, he could put down a revolt or defend the capital against an attack from outside.',
    more: [
      'Most of the men in the early tagmata were heavy cavalry. A column of armoured riders could cover ground faster than a force that had to keep pace with men marching on foot.',
      'When the emperor took the field, other soldiers joined the tagmata. Someone had to move the army’s baggage too. Another corps supplied men to lead the mules that carried it.',
      'Legatum gives the Tagmatic Soldier the place of the Pikeman. The historical name tells us which part of the army a man served in. It tells us little about the weapon he carried.',
    ],
    related: ['History of Byzantium', 'History of the Cataphract'],
    sources: [
      { label: 'Brian Salas: Constantine V and the tagmata', url: 'https://knowledge.uchicago.edu/record/12940/files/Brian%20Salas%20-%20Dissertation.pdf#page=90' },
      { label: 'George Dennis: the Byzantine army in the time of Leo the Deacon', url: 'https://www.math.umd.edu/~sullivan/LeoTheDeacon.pdf#page=24' },
    ],
  },
  'Spartan Hoplite': {
    title: 'History of the Spartan Hoplite', place: 'Thermopylae, Greece', period: '480 BC',
    summary: 'A Spartan hoplite carried a long spear with an iron point and a large shield on his left arm. In a formation called a phalanx the men stood so close that their shields overlapped. An opponent facing the front of the line saw a row of shields with spear points reaching past them. In 480 BC the Spartan king Leonidas and his Greek allies chose a place where it would be hard for the Persian army to reach them from the side.',
    more: [
      'The sea came much closer to the mountains at Thermopylae than it does today. The Greeks held the narrow road between the two. By blocking it they could also keep the Persians from reaching the rear of the Greek fleet.',
      'A path ran over the mountain. Persian soldiers followed it at night and attacked the men guarding it. The defenders on the road now faced the prospect of an attack from behind.',
      'The Spartans are the best remembered of the Greeks who stayed to fight. Men from Thespiae and Thebes stayed too. We cannot be sure how many still had a choice by then.',
    ],
    related: ['History of Sparta', 'History of the Peltast'],
    sources: [
      { label: 'Metropolitan Museum of Art: how Greek hoplites fought', url: 'https://www.metmuseum.org/es/essays/warfare-in-ancient-greece' },
      { label: 'Livius: the pass at Thermopylae', url: 'https://www.livius.org/articles/battle/thermopylae-480-bce' },
    ],
  },
  'Eagle Warrior': {
    title: 'History of the Eagle Warrior', place: 'Tenochtitlan, now Mexico City', period: '1400s to early 1500s',
    summary: 'Eagle warriors belonged to one of the most honoured groups in the Mexica army. At the House of the Eagles in Tenochtitlan, archaeologists found a life-size figure made of clay. A man looks out from the open beak of an eagle. His arms reach out like wings. Traces of the plaster that once covered the clay show how the artists made a hard surface look like feathers. Today the figure stands in the museum of the Templo Mayor in Mexico City.',
    more: [
      'The House of the Eagles stood just north of the great temple. Warriors of the eagle and jaguar orders met there. In some wars the Mexica sought to take opponents alive to offer them in sacrifice.',
      'The sculpture is usually called the Eagle Warrior. The eagle also stood for the rising sun. One reading of the figure is that it shows a ruler at the moment he takes office, beginning his reign as the sun begins its day.',
    ],
    related: ['History of the Aztecs', 'History of the Spearman'],
    sources: [
      { label: 'Mexico’s National Institute of Anthropology and History: the Eagle Warrior', url: 'https://www.inah.gob.mx/foto-del-dia/guerrero-aguila' },
      { label: 'Smarthistory: the House of the Eagles', url: 'https://smarthistory.org/house-of-the-eagles-and-mictlantecuhtli-and-eagle-warrior/' },
      { label: 'Templo Mayor Museum: other readings of the eagle figure', url: 'https://www.templomayor.inah.gob.mx/salas-del-museo/sala-4-huitzilopochtli' },
    ],
  },
  Gaesatae: {
    title: 'History of the Gaesatae', place: 'Telamon, Italy', period: '225 BC',
    summary: 'The Gaesatae were warriors who came from near the Rhône to fight for other Gauls in Italy. The Boii and the Insubres had sent envoys across the Alps with gifts of gold and promises of more to take from Rome. The Gaesatae crossed the mountains in 225 BC. Near Telamon two Roman armies caught the Gauls between them. The Gauls formed two lines facing in opposite directions. Each line protected the other’s back, but neither had a clear way to retreat.',
    more: [
      'The Greek historian Polybius describes the noise as the armies faced each other. The Gauls shouted together over the sound of horns and trumpets. Their order and the din frightened the Romans, even though the Romans had them surrounded.',
      'According to Polybius the Gaesatae in front had taken off their clothes. Their allies still wore trousers and cloaks. Roman javelins began to fall among them while the men throwing them were still out of reach. Some of the Gaesatae charged and fell before they could close the gap.',
    ],
    related: ['History of the Celts', 'History of Rome'],
    sources: [
      { label: 'Polybius: Histories, book 2, sections 22 and 28 to 30', url: 'https://penelope.uchicago.edu/Thayer/E/Roman/Texts/Polybius/2%2A.html' },
      { label: 'World History Encyclopedia: the battle of Telamon', url: 'https://www.worldhistory.org/article/1129/battle-of-telamon/' },
    ],
  },
  Peltast: {
    title: 'History of the Peltast', place: 'Lechaeum, near Corinth, Greece', period: '390 BC',
    summary: 'A peltast fought on foot with a light shield and javelins he could throw at a distance. This way of fighting came from Thrace and spread among the Greek armies. Near Corinth in 390 BC the Athenian commander Iphicrates saw a chance to use it against Spartan hoplites. The Spartans had been escorting men on their way home for a festival. Their horsemen went on with the travellers. The hoplites turned back alone, past a city where Iphicrates and his men were waiting.',
    more: [
      'The peltasts began throwing javelins. The Spartan commander sent his younger men to catch them. The chase broke up the ranks. As the hoplites came back the peltasts could aim at their backs and at the side their shields left open. A second chase ended the same way.',
      'Even when the cavalry returned, the riders stayed level with the hoplites. The peltasts kept up the attack. The Spartans gathered on a low hill and finally fled as the heavy infantry of Athens approached.',
      'The Athenian Peltast takes the place of the Composite Archer in Legatum. The men who fought here could strike from a distance with a weapon they threw by hand.',
    ],
    related: ['History of Athens', 'History of the Spartan Hoplite'],
    sources: [
      { label: 'World History Encyclopedia: peltasts in Greek armies', url: 'https://www.worldhistory.org/timeline/Peltast/' },
      { label: 'Wright State University: Niese on the fight at Lechaeum', url: 'https://etd.ohiolink.edu/acprod/odb_etd/ws/send_file/send?accession=wright1334275977&disposition=inline#page=75' },
    ],
  },
  Legionary: {
    title: 'History of the Legionary', place: 'Northern Britain', period: 'From AD 122',
    summary: 'A legionary was one of the professional soldiers who served in the army of the Roman Empire. In the early empire he had to hold Roman citizenship. A legion had about five thousand men, and among them were surveyors, engineers, carpenters and masons. In AD 122 Emperor Hadrian ordered a wall across northern Britain. Three legions supplied most of the builders. The men who marked out its course and laid the stone came from the same army that had to defend the frontier.',
    more: [
      'The three legions came from bases far apart. One was at York, one at Chester and one at Caerleon in what is now south Wales. The wall ran for eighty Roman miles. Even with help from soldiers outside the legions, it took at least six years to build.',
      'The shape of a shield could help tell the men apart. Legionaries carried curved rectangular shields. The soldiers who served alongside them as auxiliaries carried oval ones. The wood rarely survives, but the iron dome at the centre often does. Some helmets bear several owners’ names, a clue that the army passed them from one man to the next.',
    ],
    related: ['History of Rome', 'History of the Phalangite'],
    sources: [
      { label: 'British Museum: soldiers in the legions', url: 'https://www.britishmuseum.org/sites/default/files/2024-02/Legion_KS4_exhibition_activity_cards.pdf#page=9' },
      { label: 'English Heritage: building Hadrian’s Wall', url: 'https://www.english-heritage.org.uk/faqs-hadrians-wall/' },
      { label: 'English Heritage: soldiers’ equipment on the frontier', url: 'https://www.english-heritage.org.uk/siteassets/home/learn/teaching-resources/resources-library/hadrians_wall_teachers-kit-2022.pdf#page=13' },
    ],
  },
  'War Elephant': {
    title: 'History of the War Elephant', place: 'The Jhelum River, now in Pakistan', period: '326 BC',
    summary: 'In ancient India elephants fought alongside infantry, cavalry and chariots. From the back of an elephant a commander could see over the heads of his men. A king could also use a line of elephants to keep an enemy away. During the heavy rains of 326 BC the Indian king Porus drew up his army by the river the Greeks called the Hydaspes. Today it is the Jhelum. Facing Alexander of Macedon, Porus placed the elephants across the front of his infantry.',
    more: [
      'Buddhist texts describe what people expected of a royal elephant. Even under blows it had to go where its rider directed it, protect him and attack other elephants as well as men and horses.',
      'Porus rode an elephant himself. Alexander sent cavalry around the sides of the army. As the fighting closed in, wounded elephants began to trample the very men who had lined up behind them. Porus suffered a wound and surrendered.',
      'A coin commemorating the victory shows the two kinds of mounts face to face. A Macedonian on horseback attacks an elephant.',
    ],
    related: ['History of India', 'History of the Knight'],
    sources: [
      { label: 'Livius: the battle at the Hydaspes', url: 'https://www.livius.org/articles/battle/hydaspes' },
      { label: 'World History Encyclopedia: elephants in ancient Indian warfare', url: 'https://www.worldhistory.org/article/1241/elephants-in-ancient-indian-warfare/' },
    ],
  },
  'Reisläufer': {
    title: 'History of the Reisläufer', place: 'Switzerland and France', period: 'Late 1400s onwards',
    summary: 'A Reisläufer was a man who went away to fight for pay. For centuries Swiss soldiers left their homes to take service with rulers abroad, often for a single campaign. Some took on the job of guarding a single man. The French king Charles VIII chose Swiss guards to protect him and his palace. They became known as the Hundred Swiss. By the time the pope had a Swiss Guard of his own in Rome, the king of France already had one.',
    more: [
      'In the Swiss armies of the late 1400s a man carrying a pike fought alongside men with very different weapons. At Murten in 1476 the Swiss and their allies defeated Charles the Bold of Burgundy. The men in the centre carried pikes and halberds. Those in front also had crossbows and early guns.',
      'From the 1600s the Swiss cantons made longer agreements with foreign rulers. A Swiss soldier might spend years in the same foreign army and fight in several wars.',
      'Legatum represents the Reisläufer with a pikeman. The name describes how a man found employment. It leaves open what he carried and whether he marched to battle or guarded a palace.',
    ],
    related: ['History of Switzerland', 'History of the Pikeman'],
    sources: [
      { label: 'Historical Dictionary of Switzerland: Reisläufer', url: 'https://hls-dhs-dss.ch/de/articles/008607/2011-05-19' },
      { label: 'Swiss National Museum: Swiss mercenaries abroad', url: 'https://blog.nationalmuseum.ch/en/2026/09/swiss-mercenaries-flag-flying-fearsome-fighters/' },
      { label: 'Swiss National Museum: the battle of Murten', url: 'https://blog.nationalmuseum.ch/en/2024/06/the-battle-of-murten/' },
    ],
  },
  Panzer: {
    title: 'History of the Panzer', place: 'France', period: 'May 1940',
    summary: 'A Panzer was a German tank. A Panzer division also needed men who could keep up with the tanks and fight on foot. Some rode in armoured vehicles with wheels in front and tracks behind. There were never enough of these to carry everyone. Most of the infantry who accompanied the tanks travelled in trucks or on motorcycles. When Germany invaded France in May 1940, many French tanks had armour or guns as good as those of the Germans, and sometimes better.',
    more: [
      'One of the biggest differences lay inside the tank. Few French command tanks had a radio that let the crew speak to other crews. Once the battle began, French commanders struggled to coordinate their tanks and to call on aircraft and artillery for help.',
      'The German army concentrated tanks, artillery and aircraft against a narrow part of the defences. When a gap opened, armoured divisions could drive through and get behind the defenders. A well-armed tank on another part of the line could do little to stop them.',
    ],
    related: ['History of Germany', 'History of the Tank'],
    sources: [
      { label: 'US Army Combat Studies Institute: how tanks and infantry worked together', url: 'https://www.armyupress.army.mil/Portals/7/combat-studies-institute/csi-books/house.pdf#page=87' },
      { label: 'The Tank Museum: French tanks in 1940', url: 'https://tankmuseum.org/article/french-second-world-war-tanks' },
      { label: 'US Holocaust Memorial Museum: German armoured offensives', url: 'https://encyclopedia.ushmm.org/content/en/article/blitzkrieg-lightning-war' },
    ],
  },
  'Chariot Archer': {
    title: 'History of the Chariot Archer', place: 'Egypt', period: 'New Kingdom',
    summary: 'An Egyptian war chariot carried two men. One handled the reins while the other fought with a bow and a supply of arrows. The archer also had a spear within reach. Sharing the work meant that the man aiming the bow could use both hands while the driver kept the horses under control. The Egyptians made their chariots lighter and easier to turn. Chariot crews fought in the army that Ramesses II took against the Hittites at Kadesh around 1274 BC.',
    more: [
      'The horses appear in Egyptian art as well as in accounts of war. On a fragment from Amarna, two horses hold their ears forward as their driver pulls them in. Only the heads survive, yet the sculptor lets us see the effort of stopping the pair.',
      'Chariots also took the royal family to the temple. In scenes at Amarna, the king and queen drive their own chariots while others hurry after them. An Egyptian driver might be the pharaoh himself.',
    ],
    related: ['History of Egypt', 'History of the Archer'],
    sources: [
      { label: 'World History Encyclopedia: the Egyptian army and its chariots', url: 'https://www.worldhistory.org/Egyptian_Warfare/' },
      { label: 'Metropolitan Museum of Art: two horses and a charioteer at Amarna', url: 'https://www.metmuseum.org/art/collection/search/544892' },
    ],
  },
  Conscript: {
    title: 'History of the Conscript', place: 'Russia', period: '1700s to 1800s',
    summary: 'In 1699 Peter the Great began building a standing army fed by annual levies of peasant recruits. Villages and estates had to hand over a set quota of men whenever the crown called for soldiers. Those chosen were forced to leave their families and serve for life, later reduced to twenty-five years. Drill and discipline turned these levies into regular infantry armed with flintlock muskets. In 1874 Dmitry Milyutin replaced the old peasant quotas with universal conscription across every class.',
    more: [
      'Recruit levies let the Russian Empire keep large armies in the field through decades of war. During the Great Northern War against Sweden, regular infantry raised by conscription won the sieges and field battles that carried Russia to victory at Poltava in 1709.',
      'Communities bore the weight of every levy. Families held funeral laments when a recruit left, knowing he would rarely return home, and villages lost working hands from the fields each time a call went out. Even after service was shortened, conscription remained a forced obligation imposed by the state.',
    ],
    related: ['History of Russia', 'History of the Musketman'],
    sources: [
      { label: 'Encyclopedia of Russian History: Military, Imperial Era', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/military-imperial-era' },
      { label: 'Encyclopedia of Russian History: Peter I', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/peter-i' },
      { label: 'Encyclopedia of Russian History: Military Reforms', url: 'https://www.encyclopedia.com/history/encyclopedias-almanacs-transcripts-and-maps/military-reforms' },
    ],
  },
  Cossack: {
    title: 'History of the Cossack', place: 'The Don River', period: '1500s to 1700s',
    summary: 'Cossacks formed communities along the Don and Dnieper rivers. Each community of this kind was called a host. On the lower and middle Don the people who had long lived there were joined by settlers from Muscovy and Ukraine. The Don Cossacks served the princes of Moscow and later the tsars as light cavalry. In return for defending the southern frontier they kept privileges of their own. Just how much power the tsar had over them remained a matter of dispute.',
    more: [
      'The rulers in Moscow had good reason to value riders who knew the frontier. As their territory grew they set up more Cossack outposts. They also called on the riders to fight far from home.',
      'In 1671 the Don Host swore allegiance to the tsar. That oath did little to settle the question of who should govern the Don. In the years that followed, Don Cossacks rose in revolt several times to defend their privileges.',
      'Legatum represents the service of Cossack cavalry in Russian armies. The history of the Don Host is one part of a wider story that also belongs to Ukraine.',
    ],
    related: ['History of Russia', 'History of Cavalry'],
    sources: [
      { label: 'Encyclopedia of Ukraine: the Don region', url: 'https://www.encyclopediaofukraine.com/display.asp?linkpath=pagesD%5CO%5CDonregion' },
      { label: 'William & Mary: Cossack communities and the Russian frontier', url: 'https://russiasperiphery.pages.wm.edu/russias-north-siberia-and-the-steppe/general/cossacks/' },
    ],
  },
  'Warak\'aq': {
    title: 'History of the Warak\'aq', place: 'The Andes, South America', period: '1400s and early 1500s',
    summary: 'The Inca slinger could send a stone flying with a strip of woven fibre. The middle of the sling widened into a cradle for the stone. The thrower held both ends and swung the sling in an arc to build up speed. Letting go of one end at the right moment sent the stone on its way. People in the Andes used slings to tend herds and hunt as well as to fight. One Quechua word for the sling is waraqa.',
    more: [
      'A sling from the central coast of Peru survives in the Princeton University Art Museum. It measures just over a metre and a half from end to end. The weaver used fibre from an animal of the camel family along with hair that the museum has yet to identify.',
      'The Inca drew fighters from many peoples. Different groups brought different weapons, including bows, slings, spears and clubs. Legatum gives the Warak\'aq the place of the Archer. Both weapons let the thrower or archer strike from a distance.',
    ],
    related: ['History of the Inca', 'History of the Archer'],
    sources: [
      { label: 'Princeton University Art Museum: an Inca sling from Peru', url: 'https://artmuseum.princeton.edu/art/collections/objects/2654' },
      { label: 'University of British Columbia: slings in the Andes', url: 'https://collection-online.moa.ubc.ca/search/item?place_made=63667&row=26&tab=more' },
      { label: 'Saint Louis Art Museum: how to cast a stone', url: 'https://www.slam.org/collection/objects/14133/' },
      { label: 'World History Encyclopedia: weapons in Inca armies', url: 'https://www.worldhistory.org/Inca_Warfare/' },
    ],
  },
};
