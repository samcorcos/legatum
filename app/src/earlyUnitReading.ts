import type { UnitKind } from './types';
import type { HistoryReading } from './wonderHistory';

const roles = { label: 'National Army Museum: cavalry roles', url: 'https://www.nam.ac.uk/explore/cavalry-roles' };
const hundred = { label: 'Royal Armouries: weapons of the Hundred Years’ War', url: 'https://royalarmouries.org/objects-and-stories/stories/the-hundred-years-war-1337-1453' };
const iran = { label: 'Encyclopaedia Iranica: the Parthian army', url: 'https://www.iranicaonline.org/articles/army-i/' };
const civil = { label: 'National Army Museum: the British Civil Wars', url: 'https://www.nam.ac.uk/explore/british-civil-wars' };
const arms = { label: 'Royal Armouries: arms and armour of the British Civil Wars', url: 'https://royalarmouries.org/schools/learning-resources/british-civil-wars' };
const valley = { label: 'National Park Service: Civil War weapons in the Shenandoah Valley', url: 'https://home.nps.gov/articles/000/civil-war-weapons-in-the-shenandoah-valley.htm' };
const horses = { label: 'National Army Museum: horses in the First World War', url: 'https://www.nam.ac.uk/explore/horse-power-first-world-war' };

// These paragraphs continue the leads in unitHistory.ts. Only additional sources are listed here.
export const earlyUnitReading: Partial<Record<UnitKind, Pick<HistoryReading, 'more' | 'sources'>>> = {
  Scout: {
    more: [
      'The Hittite king wanted to know where Ramesses was. According to the Egyptian account, that was the question the two captured scouts had set out to answer. The Egyptians had caught men who were looking for them, and in doing so had found out where to look for the Hittites.',
      'A scout could learn a great deal without coming close enough to see an enemy soldier. In the British Army, men called light dragoons learnt to look for signs that troops had passed and to follow their tracks. They rode small, fast horses. A scout had to stay out of sight long enough to work out which way the enemy was going and get word back to his own officers.',
    ],
    sources: [roles],
  },
  Settler: {
    more: [
      'Herodotus tells us who helped the settlers find a home. Libyans led them inland to a spring where there was enough rain to grow crops. For two reigns the Greek settlement stayed much the same size. Then more Greeks came, and the Libyans who lived nearby lost much of their land.',
      'By the sixth century BC, Greeks had founded towns along the coasts of the Mediterranean as far west as Spain. A new city could govern itself and still have close ties to the city its founders had left. In Sicily and southern Italy, Greek settlers kept up religious ties with their old homes and traded with them. Ships from Corinth brought pottery, often filled with olive oil, and took grain in return.',
    ],
    sources: [{ label: 'The Met: ancient Greek settlement and trade', url: 'https://www.metmuseum.org/ja/essays/ancient-greek-colonization-and-trade-and-their-influence-on-greek-art' }],
  },
  Spearman: {
    more: [
      'A spear gave a man on foot a way to strike someone who was still several steps away. How well he could protect himself while he did so depended in part on the men beside him. In ancient Greece, a soldier called a hoplite carried a thrusting spear and a large round shield.',
      'The shield covered his left side and part of the right side of the man to his left. A man who stepped out of line could leave his neighbour exposed. The Greeks trained their citizen soldiers to move together in a tight formation called a phalanx. Once the men had closed up, the whole line was hard to turn.',
    ],
    sources: [{ label: 'The Met: warfare in ancient Greece', url: 'https://www.metmuseum.org/-/media/files/learn/for-educators/publications-for-educators/greek.pdf#page=26' }, { label: 'Livius: the phalanx', url: 'https://www.livius.org/articles/concept/phalanx/' }],
  },
  Archer: {
    more: [
      'The bows in the hands of Mesehti’s archers are quite small. Centuries later, the Greek writer Herodotus described Nubian bows so long that a man would have had to stand on the ground to use one. We know the Egyptians had employed Nubians as foot soldiers for centuries, but we do not know when Nubian archers first took up the longbow.',
      'In medieval England and Wales, archers began practising as children and kept at it through their working lives. Trained men could shoot together in quick succession as an enemy advanced. Good armour could stop an arrow, but even a knight in fine armour could lose his horse.',
      'After English victories at Crécy and Poitiers, King Edward III took steps to make sure he would have enough archers in years to come. He required men from the age of 15 to 60 to own a bow and practise with it.',
    ],
    sources: [hundred],
  },
  Horseman: {
    more: [
      'Herodotus thought the land itself helped the Scythians keep out of reach. The plains were level, with grass for the horses and rivers where they could drink. A rider who could shoot on the move could attack his pursuers even as he rode away.',
      'Herodotus gave the impression that all Scythians lived on the move. Studies of human remains from several places in what is now Ukraine tell a different story. Many of the people buried there had spent much of their lives close to home and ate a good deal of millet.',
      'Farther south, Parthian horsemen became famous for turning in the saddle to shoot behind them at a gallop. Their army brought camels laden with arrows. A rider who had emptied his quiver could go back for more and return to the fight.',
    ],
    sources: [iran],
  },
  Phalangite: {
    more: [
      'The men behind the first five ranks still had a part to play. Polybius says they held their long pikes at an angle above the heads of the men in front. The shafts helped to turn aside arrows and other missiles coming down on the formation. The men at the back also pressed the front ranks forward.',
      'While the enemy faced the pikes, Macedonian horsemen looked for a way through to his rear. Philip and Alexander could change which side the horsemen attacked from. At Chaeronea the main body of cavalry fought on the left. At Issus, against the Persians three years later, Alexander led it on the right.',
      'Even a ditch could open a gap between groups of pikemen. An enemy who got into a gap could attack from the side, where few of those long spear points faced him.',
    ],
    sources: [],
  },
  CompositeArcher: {
    more: [
      'A craftsman could carve a simple bow from a single piece of wood. A composite bow took several materials and a great deal more time to put together. One Turkish example in the Metropolitan Museum of Art in New York combines wood, horn and sinew. On Roman bows, craftsmen fitted pieces of bone to the tips.',
      'Rome could send trained archers a long way from home. A relief found at Housesteads, another fort on Hadrian’s Wall, shows an archer with a curved bow, a pointed helmet and a quiver on his back. A man on foot could reach over his shoulder for an arrow. A mounted archer wore his quiver at his right hip.',
    ],
    sources: [{ label: 'The Met: a Turkish composite bow', url: 'https://www.metmuseum.org/art/collection/search/32139?pg=1' }],
  },
  Cataphract: {
    more: [
      'A Parthian commander needed several kinds of animal to keep his cavalry fighting. The armoured men rode large horses trained for war. The archers rode lighter horses and could turn to shoot as they rode away. Camels carried enough spare arrows for the archers to come back and fill their quivers again.',
      'This way of fighting worked best against an army out in the open. Behind a town wall, defenders could wait while the Parthians faced a problem of their own. Many of the men who rode to war with a great landowner had crops to tend at home. The longer a siege lasted, the harder it was to keep the army together.',
    ],
    sources: [iran],
  },
  Pikeman: {
    more: [
      'The Swiss took several kinds of weapon into battle together. At Murten the men at the front included crossbowmen and men with early guns as well as pikemen. Behind them came thousands more men carrying pikes and halberds. A halberd had an axe blade as well as a point.',
      'Nearly two centuries later, an infantry regiment in the British Civil Wars usually had about two men with muskets for every man with a pike. A musketeer could kill a man at close range but took time to load again. If horsemen came at the regiment, the pikemen could close up and face them with a row of steel points. Each pike was about five metres long.',
    ],
    sources: [civil, arms, hundred],
  },
  Crossbowman: {
    more: [
      'Once a crossbowman had drawn the string back, a catch held it in place. He could aim and wait until he wanted to shoot, then pull a trigger to release the string. The short, heavy arrow he shot was called a bolt. A recruit could learn to use a crossbow more quickly than a longbow.',
      'As bow makers began to use steel, some crossbows became too stiff for a man to draw by hand. He could wind the string back with a small winch called a windlass. That took time. On a castle wall a crossbowman could take cover while he worked, then shoot down at the attackers. Crossbows were common weapons in the castles of the Hundred Years’ War.',
    ],
    sources: [hundred],
  },
  Knight: {
    more: [
      'A Norman knight held his lance firmly under his arm as his horse charged. A high saddle and a pair of stirrups helped him stay in his seat when the lance struck. In 1066 the Normans used this kind of attack against the English foot soldiers at Hastings.',
      'A knight had to buy armour and keep a heavy horse fed and fit for war. In England after the conquest, the king gave men land in return for a promise of military service. Income from the land helped meet the cost of sending mounted men to fight.',
      'The horse gave a charge much of its force and also gave an enemy a large target. At Poitiers in 1356, French knights tried to ride through a gap in a hedge. English archers waited on the far side and shot the horses in the hindquarters as they passed.',
    ],
    sources: [{ label: 'English Heritage: medieval warfare', url: 'https://www.english-heritage.org.uk/learn/story-of-england/medieval/war/' }, hundred],
  },
  Musketman: {
    more: [
      'A musketeer in the British Civil Wars of the 1640s usually carried a matchlock. He loaded powder and a lead ball down the barrel. Near the other end of the gun was a little pan of fine powder. When he pulled the trigger, a slow-burning cord called a match dipped into the pan. The flash set off the powder inside the barrel.',
      'Even a man who knew the drill well had trouble keeping his gun in working order. After a dozen shots the burnt powder could clog the barrel. The musket was deadly at close quarters, but a man could hardly count on hitting a distant target. Having a whole rank fire together gave the musketeers a better chance of hitting men in the opposing ranks.',
    ],
    sources: [arms, civil],
  },
  Arquebusier: {
    more: [
      'The guns the Portuguese brought to Japan were called arquebuses. Each had a barrel with a smooth bore, the hollow through which the ball travelled. To load one, a man had to put the powder and ball in at the far end of the barrel. A gunner who fired too soon might still be loading when a man with a spear reached him.',
      'Japan was then divided among rival lords. Several put their own metalworkers to work copying the imported guns. Men who knew how to shoot them began to teach others, and schools of gunnery sprang up. Some teachers drew pictures to show their pupils how to handle a gun. They kept the lessons secret and passed them on in handwritten books.',
    ],
    sources: [],
  },
  Cuirassier: {
    more: [
      'A cuirass was a pair of metal plates, one over the chest and one over the back. As guns became more common, armourers made the plates thicker to resist a musket ball. A suit made for a cuirassier in the early 1600s and now in the Royal Armouries weighs over 25 kilograms. The dents left by musket balls are still visible on the breastplate.',
      'Few horsemen wore as much armour as the Lobsters. Riders could give up the plates on their arms and legs and still keep a cuirass to protect the trunk. Heavy cavalry rode large horses and carried long swords. Their job was to break through a body of enemy troops. In Britain the Life Guards and the Royal Horse Guards trained for this work.',
    ],
    sources: [roles, arms],
  },
  Rifleman: {
    more: [
      'To load a Baker rifle, a man wrapped the lead ball in a greased patch of linen or leather. The patch made the ball fit snugly inside the barrel. Riflemen practised with live ammunition. Their officers let them load the gun in whatever way suited them, provided they could show that they could shoot straight.',
      'Later in the 1800s, a Frenchman named Claude Minié helped solve the problem of getting a tight fit without making the rifle so hard to load. His bullet had a hollow base. When the powder went off, the base spread out and gripped the spiral grooves inside the barrel. By the American Civil War, soldiers on both sides used bullets of this kind in their rifled muskets.',
    ],
    sources: [valley],
  },
  FieldCannon: {
    more: [
      'A field gun travelled with the army. Horses pulled it on a wheeled carriage, and the gunners needed a supply of ammunition wherever they stopped to fight. In the American Civil War, both sides used a bronze gun called the Napoleon. It usually took seven or eight men to serve one gun. Four or six guns together made up a battery.',
      'The crew could load the same barrel with several kinds of ammunition. A solid iron ball was called round shot. A shell carried a charge of powder that burst it open. For troops coming close to the guns there was canister, a container of small balls that scattered as they left the muzzle.',
      'Even in the First World War, armies relied on animals to bring guns and ammunition to the front. In Britain some of the big horses that had once pulled buses went to war to haul artillery. Smaller horses and ponies carried shells.',
    ],
    sources: [valley, { label: 'Gettysburg National Military Park: artillery ammunition', url: 'https://www.nps.gov/gett/learn/education/classrooms/upload/Pickett-s_Charge_Guide-508.pdf#page=36' }, horses],
  },
  Cavalry: {
    more: [
      'The British had two cavalry brigades at Balaklava. Earlier that day the Heavy Brigade had charged a body of Russian cavalry and driven it back. The two brigades had different duties, though both went into battle that day.',
      'Heavy cavalry rode big horses and trained to break up enemy formations. Light cavalry rode smaller, faster horses. A commander could send them out ahead to look for the enemy, have them patrol the ground around his army or send them after men fleeing a battle.',
      'By the First World War, artillery and machine guns made it hard for riders to get close enough to strike. The British Army still needed hundreds of thousands of horses on the Western Front. By 1917 most of them were pulling loads or carrying supplies.',
    ],
    sources: [roles, horses],
  },
  TrenchInfantry: {
    more: [
      'At dawn, when an attack was most likely, the men in a front trench stood ready with their weapons. They called this part of the day “stand-to”. Some of their hardest work came after dark. Men climbed out into the ground between the lines, called no man’s land, to mend the barbed wire or dig new trenches.',
      'Other men went out at night to find out what the enemy was doing. A patrol might watch and listen without being seen. A raiding party went right into the enemy trenches, sometimes to bring back a prisoner who could tell the officers what lay across the way.',
      'The lines of trenches stretched from the English Channel to the Swiss frontier. To reach the other side in an attack, men had to cross ground torn up by shells and tangled with wire while the defenders fired at them. For much of the war even attacks that cost many lives gained little ground. The Allies finally broke through in 1918.',
    ],
    sources: [{ label: 'Canadian War Museum: daily life in the trenches', url: 'https://www.warmuseum.ca/firstworldwar/history/life-at-the-front/trench-conditions/trench-routine/?anchor=275' }, { label: 'National Army Museum: the Western Front in the First World War', url: 'https://www.nam.ac.uk/explore/first-world-war' }],
  },
};
