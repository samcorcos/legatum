import type { UnitKind } from './types';
import type { HistoryReading } from './wonderHistory';

// The leads and their sources live in unitHistory.ts. See docs/design/modern-unit-reading-sources.md.
export const modernUnitReading: Partial<Record<UnitKind, Pick<HistoryReading, 'more' | 'sources'>>> = {
  Howitzer: {
    more: [
      'The German army had asked the gun maker Krupp for a way through the Belgian forts years before the war began. The shells Krupp designed could bury themselves deep in the ground before they burst. Even when the concrete held, the men inside felt the shock of the explosions.',
      'At Verdun in France in 1916, the same enormous guns made little impression. Their barrels wore out quickly, and as they wore, the shells landed farther from the mark. Smaller howitzers had a place in battles all along the front. Their shells could clear a rise in the ground and fall among soldiers sheltered on the other side.',
    ],
    sources: [
      { label: 'National WWI Museum and Memorial, artillery', url: 'https://www.theworldwar.org/learn/about-wwi/artillery' },
    ],
  },
  EarlyTank: {
    more: [
      'The French army ordered two kinds of FT. Some carried a machine gun and others a small cannon. A French firm made a turret that would take either weapon. In both versions the man in the turret had to turn it by hand and work the weapon himself while the driver steered.',
      'By the summer of 1918 the French could send large groups of these tanks into battle together. They helped the army advance across open country in the last hundred days of the war. American soldiers also drove FTs in France. Two years later the little tanks were fighting again, this time in the war between Poland and Soviet Russia.',
    ],
    sources: [],
  },
  Biplane: {
    more: [
      'A biplane has two wings, one above the other. The French aircraft in which Garros tried his metal wedges had just one. Pilots of both kinds of aircraft wanted a gun fixed in front of them. They could then aim by pointing the whole aircraft at an opponent.',
      'The Camel responded to very small movements of the controls. An experienced pilot could turn it quickly in a fight, but a small mistake by a beginner could be fatal. Canadian pilots flew Camels in British service during the war. Afterwards Britain sent several to Canada, where pilots who had already fought in the war flew them to keep in practice.',
    ],
    sources: [
      { label: 'RAF Museum, No. 80 Squadron', url: 'https://www.rafmuseum.org.uk/blog/the-aerolites-programme-of-no-80-squadron/' },
    ],
  },
  Infantry: {
    more: [
      'An American rifle company in 1944 had several ways to help men cross open ground. Each small group of riflemen, called a squad, had an automatic rifle. The company also had a platoon with machine guns and mortars. While some men fired to keep the defenders under cover, others could get up and move.',
      'Some of the first infantry to reach Normandy that day came by air. Paratroopers jumped in darkness about five hours before the landings on the coast. Gliders brought more infantry, heavier weapons, medics and men with signalling equipment. Soldiers who arrived by boat, parachute or glider all had to fight on foot once they landed.',
    ],
    sources: [
      { label: 'US Army, rifle companies', url: 'https://www.benning.army.mil/infantry/Magazine/issues/2021/Fall/pdf/4_Todd_txt.pdf#page=1' },
    ],
  },
  Artillery: {
    more: [
      'Among the guns at El Alamein was the British 25-pounder, named for the weight of its shell. A crew could send shells high over the heads of friendly soldiers or turn the gun on a tank coming towards them. Its shell was lighter than the one fired by the German 105-millimetre gun, but the British gun was easier for its crew to handle.',
      'The shelling left the Eighth Army with a difficult job. Its tanks needed two clear paths through the minefields. Infantry and engineers went in on foot to open them, and the tanks crowded into the narrow passages where enemy guns could hit them. The British used the same gun on other fronts. In 1944 they were firing near the Rapido River at Cassino in Italy.',
    ],
    sources: [
      { label: 'National Army Museum, Cassino', url: 'https://collection.nam.ac.uk/detail.php?acc=1985-11-36-160' },
    ],
  },
  Tank: {
    more: [
      'British commanders in the Second World War had two kinds of tank. One went into battle alongside men on foot. The other, called a cruiser, could move quickly once it got through the enemy lines. In the American Sherman the British found a tank that could do both jobs. Its gun fired high explosive shells and rounds that could pierce armour.',
      'By 1943 some German tanks carried armour too thick for the Sherman’s original gun. British workshops fitted a much larger gun into the turret. Its ammunition took up so much room that the inside of the tank had to be rearranged. The new Sherman, called the Firefly, could tackle heavier tanks, but its own armour still offered the crew much the same protection.',
    ],
    sources: [
      { label: 'The Tank Museum, Lend-Lease', url: 'https://tankmuseum.org/article/80th-anniversary-of-lend-lease' },
      { label: 'The Tank Museum, M4', url: 'https://tankmuseum.org/tank-nuts/tank-collection/m4-sherman' },
    ],
  },
  Fighter: {
    more: [
      'The first Mustang had an American Allison engine. When a British test pilot flew one in 1942, he saw a chance to improve its performance in the thin air high above the ground. That was where the heavy bombers flew. The British fitted five Mustangs with Merlin engines to test the idea.',
      'An American company, Packard, was already making Merlins under licence from Rolls-Royce. The US Army Air Forces ordered 2,200 Merlin-powered Mustangs. By the end of 1943 American pilots in Britain were flying them on operations. German fighters that had once been able to wait for the escorts to turn home now faced Mustangs deep inside Germany.',
    ],
    sources: [],
  },
  Bomber: {
    more: [
      'Most British bomber crews flew much higher than the men who attacked the dams. German fighters and guns had made daylight raids so costly that Britain sent its bombers over Germany at night. In the dark, crews struggled to pick out a single factory or bridge. British commanders began to send whole fleets of bombers against cities where factory workers lived.',
      'In October 1943 the Royal Air Force sent 504 bombers against the centre of Hanover. The raid killed about 1,200 people on the ground, and 27 aircraft failed to return. The damage a raid did to buildings could be easier to count than the time it cost German industry. At the dams the Nazi authorities put forced labourers to work on repairs.',
    ],
    sources: [
      { label: 'RAF Museum, bombing strategy', url: 'https://www.rafmuseum.org.uk/blog/the-bomber-will-always-get-through/' },
      { label: 'RAF Museum, the bombing campaign', url: 'https://www.rafmuseum.org.uk/blog/ve-day-75/' },
    ],
  },
  MechanisedInfantry: {
    more: [
      'The soldiers in the back of an armoured carrier were infantry. The driver took them close to the fighting, they got out through the rear and they fought on foot. On the way back the carrier could take wounded men with it. Its aluminium armour kept out fragments of bursting shells and much rifle fire, but heavier weapons could pierce it.',
      'The machine gun on the roof gave South Vietnamese crews a reason to stay in the fight after the infantry got out. They could drive alongside the men and fire in support. Even the ability to float had limits. At Ap Bac the carriers crossed streams and marshy ground but a canal slowed them down.',
      'In 2022 the United States began sending M113s to Ukraine. The old design still had two advantages for an army that needed to move large numbers of men. The carriers were cheap and easy to repair.',
    ],
    sources: [],
  },
  RocketArtillery: {
    more: [
      'One reason the US Army wanted a launcher that could fire so quickly was to hit enemy guns while they were still in place. A crew of three could send off a single rocket or a whole series in quick succession. Once they had fired the full load, they had to stop and reload before they could fire again.',
      'During the Gulf War a single battery from the Oklahoma National Guard fired 699 rockets. Later the British Army put a different kind of rocket on its tracked launchers. The M31 can correct its course in flight and carries one large explosive charge. That lets crews aim at an individual target where earlier rockets scattered small bombs across an area.',
    ],
    sources: [
      { label: 'US Army history, rocket launchers on page 291', url: 'https://history.army.mil/Portals/143/Images/Publications/Publication%20By%20Title%20Images/O%20titles%20PDF/CMH_60-16-1.pdf?ver=mFIbIgH5kJI%3D#page=311' },
      { label: 'Redstone Arsenal, Desert Storm', url: 'https://history.redstone.army.mil/desert-storm-role.html' },
      { label: 'British Army, guided rockets', url: 'https://www.army.mod.uk/learn-and-explore/equipment/artillery-and-air-defence/guided-multiple-launch-rocket-system-gmlrs/' },
    ],
  },
  MainBattleTank: {
    more: [
      'After the Second World War armies began to settle on one main type of tank for a wide range of fighting. One of the designs that helped bring about this change was the British Centurion. It arrived too late to fight in Europe in 1945, but British crews took it into battle in Korea in 1950. Britain went on to build thirteen versions and a range of vehicles for special jobs.',
      'The American Abrams combined layers of different materials in its armour with a powerful gun and a turbine engine. Crews who fought in the Gulf War valued the speed the engine gave them. It also used so much fuel that commanders had to plan where to refuel throughout the advance. How far the tanks could travel depended on the people bringing fuel across the desert.',
    ],
    sources: [
      { label: 'The Tank Museum, Centurion', url: 'https://tankmuseum.org/article/ve-day-2025-centurion-80' },
      { label: 'US Army, Abrams', url: 'https://www.army.mil/article/287763/general_abramss_impact_on_modern_armored_warfare_and_the_m1_legacy' },
      { label: 'US Government Accountability Office, Gulf War assessment', url: 'https://www.gao.gov/assets/nsiad-92-94.pdf#page=27' },
    ],
  },
  JetFighter: {
    more: [
      'The MiG was smaller and lighter than the Sabre. It could climb faster, but it could fly a shorter distance on a full tank. In Korea its pilots had the advantage of airfields just across the Yalu River in China. The Americans flew about 200 miles from their bases in South Korea to reach the same patch of sky.',
      'A fight used up the Sabres’ fuel even faster. American commanders sent patrols out at intervals so that one group arrived before the last had to leave. Among the aircraft they protected were B-29 bombers attacking the airfields under construction in North Korea. Those raids helped keep the MiGs dependent on bases across the river.',
    ],
    sources: [],
  },
  JetBomber: {
    more: [
      'The US Air Force put the B-52 into service in 1955 to carry nuclear weapons over long distances. In 1957 three B-52s completed a nonstop flight around the world, taking fuel from tanker aircraft along the way.',
      'Later B-52s carried conventional bombs and cruise missiles. A cruise missile has its own engine and guidance system, so the bomber crew can launch it a long way from its destination. In September 1996 two B-52s flew a round trip of about 16,000 miles to launch thirteen such missiles at power and communications sites in Baghdad.',
    ],
    sources: [
      { label: 'US Air Force: Operation Power Flite', url: 'https://www.maxwell.af.mil/News/Display/Article/3803294/june-doctrine-paragon-operation-power-flite/' },
      { label: 'National Museum of the US Air Force, B-52D', url: 'https://www.nationalmuseum.af.mil/Visit/Museum-Exhibits/Fact-Sheets/Display/Article/195815/boeing-b-52d-stratofortress/' },
      { label: 'US Air Force, B-52H', url: 'https://www.af.mil/About-Us/Fact-Sheets/Display/Article/104465/b-52-stratofortress/source/b-52h-stratofortress/' },
    ],
  },
  HunterKiller: {
    more: [
      'The US military had a problem with the weight of the equipment it issued. A soldier on foot could be carrying more than 45 kilograms. Engineers working on the Legged Squad Support System, or LS3, wanted a machine that would follow a member of the patrol over rough ground. The researchers even tried teaching it to respond to spoken commands.',
      'The Marines also had to work out who could repair a broken robot on patrol and how to fit it into the way the men moved together. The trials showed how much harder it was to take a machine along on a patrol than to get it to walk with a load. Legatum imagines a future fighting machine. The Marines wanted a machine that could do the work of a pack animal.',
    ],
    sources: [
      { label: 'DARPA, Legged Squad Support System', url: 'https://www.darpa.mil/research/programs/legged-squad-support-system' },
      { label: 'UPI, Marine Corps decision in 2015', url: 'https://www.upi.com/Defense-News/2015/12/29/US-Marine-Corps-rules-out-robotic-dog-mule/3761451417042/' },
    ],
  },
  CombatDrone: {
    more: [
      'One of the Predator’s early jobs in Bosnia was to help search for the crew of a French aircraft that had been shot down. People on the ground could watch what the drone’s camera saw while it was still in the air. When the aircraft later carried missiles, the same crew could follow events through the camera and act on what they saw.',
      'The US Air Force divided the work between a pilot who flew the aircraft and another crew member who operated the cameras and weapons. A radio signal relayed by satellite let them work from the United States while the aircraft flew over the Middle East. That saved moving many people and much equipment overseas, but it made the crew dependent on a working link across thousands of miles.',
    ],
    sources: [
      { label: 'US Air Force, MQ-1B crew', url: 'https://www.af.mil/About-Us/Fact-Sheets/Display/Article/104469/mq-1b-predator/dom/pscau/src/mq-1b-predator/' },
    ],
  },
  AutonomousArmour: {
    more: [
      'One early version of the Goliath had two electric motors and carried 60 kilograms of explosives. Its armour was only a few millimetres thick. Each time the charge went off the German army lost the motors, tracks and steering gear along with it. About 2,650 of this electric model were built before the cost led to a change of design.',
      'Decades later, American researchers asked how much of the driving a machine could do for itself. In a programme called RACER they set out to teach vehicles to find their own way across country. A vehicle has to recognise rough ground in time to slow down or change direction. The faster it travels, the sooner it has to spot an obstacle.',
      'Choosing a path across a field and choosing what to attack are separate decisions. The American trials concerned driving. The armoured fighting vehicle in Legatum is an imagined future use of that research.',
    ],
    sources: [
      { label: 'DARPA, driving off road', url: 'https://www.darpa.mil/research/programs/robotic-autonomy-in-complex-environments-with-resiliency' },
    ],
  },
  StealthFighter: {
    more: [
      'At Tyndall Air Force Base in Florida a team of specialists looked after the outer skin of the F-22. Part of what makes the aircraft hard to detect is a coating on that skin. The team checked it for damage and restored it after repairs. Even work on parts inside the aircraft can give the people who look after the surface a job to do.',
      'Over Syria and Iraq the F-22’s ability to keep track of what was happening around it became useful to other crews. Its pilots helped direct operations and escorted aircraft through dangerous areas. In 2015 a senior US Air Force commander said there were places where he would only send other aircraft if Raptors went with them.',
    ],
    sources: [
      { label: 'Air Combat Command, maintenance at Tyndall', url: 'https://www.acc.af.mil/News/Features/Display/Article/662259/lo-how-the-f-22-gets-its-stealth/' },
    ],
  },
  StealthBomber: {
    more: [
      'The B-2 carries its weapons in two compartments inside the wing. This leaves the outer shape smooth, and the wide wing helps the aircraft travel a long way on the fuel it carries. The US Air Force wanted a bomber that could carry both nuclear weapons and ordinary bombs.',
      'In 1999, during the war in Kosovo, B-2 crews flew from their home base in Missouri to strike targets in Yugoslavia and then flew all the way home without landing. On the later flight to Afghanistan the first tanker met the bombers off California, only about four hours into the journey. The crews could leave their bombers based in the United States because other crews took fuel out to meet them along the way.',
    ],
    sources: [
      { label: 'US Air Force, B-2 operations', url: 'https://www.af.mil/About-Us/Fact-Sheets/Display/Article/104482/b-2-spirit/' },
    ],
  },
};
