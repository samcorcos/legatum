//! Research and sources: `docs/design/missions/rome.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "A city of soldiers",
    ambition: "How many of your best soldiers can you spare to build the next Rome?",
    missions: [
        [
            Mission {
                name: "Feed the city",
                why: "Fill the granaries, or some ambitious man will win the hungry crowd before you do.",
                history: "Augustus paid for tickets that brought grain to a hundred thousand Romans or more. Yet he wrote that free grain made people too lazy to farm, and that he longed to end it. But some ambitious man would only bring it back.",
                site: &[Capital],
                deeds: &[Work(Food, 10), Grow(2), Treasury(150)],
                prize: Prize::Units {
                    unit: UnitKind::Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Settle your veterans",
                why: "Soldiers who won you land will want some of it. Give them a town of their own.",
                history: "To settle his soldiers the young Augustus turned Italians off their land, and pleased nobody. The owners had been robbed, and the soldiers thought they deserved more. Later he paid towns for the land, and boasted that no one before him ever had.",
                site: &[Provincial],
                deeds: &[
                    Found(1),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Camp like a legion",
                why: "Dig in far from home, so that no raider dares to come near your road.",
                history: "Josephus led Jewish troops against Rome, surrendered, and took the family name of the emperor who freed him. Then he told readers what he had faced: an army that would not fight until it had levelled the ground and walled a square camp.",
                site: &[Distant(5)],
                deeds: &[
                    Fortify(0),
                    Road,
                    Garrison {
                        units: 2,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Sail in winter",
                why: "Carry the merchants’ risk yourself, and grain ships will come when no others sail.",
                history: "When grain ran short, a crowd in the Forum pelted the emperor Claudius with crusts, and he barely escaped by a back door. After that, says Suetonius, he offered to pay for whatever merchants lost to storms, if they would bring grain in winter.",
                site: &[Coastal],
                deeds: &[Build(Market), Gift(180), Friends(1)],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Fill the empty towns",
                why: "Give a fading town a road, soldiers and families before the last people leave it.",
                history: "Nero sent old soldiers to fill the half-empty towns of Tarentum and Antium. Most slipped away to the provinces where they had served. They were strangers to one another, says Tacitus, not used to marrying or raising children, and left homes with no families.",
                site: &[Small(7), Provincial],
                deeds: &[
                    Road,
                    Grow(3),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Drill a slack army",
                why: "Turn the fortune tellers out of camp, then take the army to somebody else’s land.",
                history: "At Numantia in Spain, Scipio found his army so slack that he threw out the traders and fortune tellers, banned beds and slept on straw himself. Two centuries later Josephus described a Roman camp as a sudden city, with a market place and workshops.",
                site: &[Distant(5)],
                deeds: &[Build(Forge), Repel(2), Raid(2)],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Dig out a harbour",
                why: "The architects say it costs too much. Build it anyway, and grain can always land.",
                history: "Claudius asked what a harbour near Ostia would cost. “You don’t want to do this,” his architects told him. He did it anyway, sank the ship that had brought an obelisk from Egypt, and set a lighthouse on top.",
                site: &[Coastal, Distant(4)],
                deeds: &[Link(3), Gift(400), Grow(3)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Pay off the army",
                why: "Pay old soldiers what you promised, and young ones will sign up to replace them.",
                history: "In AD 6 Augustus set up a fund to pay off soldiers after twenty years. Eight years later, men on the Rhine took their general’s hand as if to kiss it. They pushed his fingers into their mouths to feel their toothless gums.",
                site: &[Distant(5)],
                deeds: &[
                    Treasury(700),
                    Grow(4),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Settle among enemies",
                why: "Plant veterans under a rival’s nose, and wall the town as Colchester never was.",
                history: "At Camulodunum, now Colchester, Roman veterans threw Britons out of their homes and called them slaves. They had a grand temple but no walls. When Boudica’s revolt reached them, the last soldiers held out in the temple for two days.",
                site: &[Frontier(4)],
                deeds: &[
                    GreatDeed,
                    Fortify(1),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::EarlyTank,
                    count: 1,
                },
            },
            Mission {
                name: "Carry water to the city",
                why: "A great city is thirsty. Bring the hills to it, and keep the thieves off the pipes.",
                history: "Claudius brought water into Rome on stone arches. Some forty years later Frontinus took charge of the supply and found it was being stolen. Landowners tapped the channels for their fields, and his own workmen sold public water to shops and attic rooms.",
                site: &[Small(9), Provincial],
                deeds: &[Link(2), Road, Grow(6)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Cross to the island",
                why: "The people who defy you wait across the water. Swim the horses over and take it.",
                history: "Roman horsemen swam beside their mounts to Mona, now Anglesey in Wales. On the shore women in black waved torches and druids cursed, and the soldiers froze with fear. They won, and were cutting down sacred groves when news came of Boudica’s revolt.",
                site: &[Distant(6)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Road,
                ],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Guard the edge of empire",
                why: "Decide where your empire stops, and hold that line whatever the ground is like.",
                history: "Hadrian’s plan gave his wall a small fort with a gate through it every mile. At Sewingshields the mile ended on top of a 30-metre crag. The builders put up the little fort there all the same, and seem to have left out the gate.",
                site: &[Distant(5)],
                deeds: &[
                    Fortify(3),
                    Link(2),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Raise the great dome",
                why: "Popes now rule the city of the Caesars. Build something an emperor would envy.",
                history: "Michelangelo spent his old age on the new St Peter’s, and died in 1564 with only the drum of its dome complete. Giacomo della Porta and Domenico Fontana finished the dome in 1590. No dome in the world stands taller.",
                site: &[Provincial],
                deeds: &[Wonder(None), Grow(2)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Finish the sun motorway",
                why: "Join the far ends of the country, and a two-day haul becomes a single day’s work.",
                history: "Modern Italy laid the first stone of its Sun Motorway in 1956. Eight years later it ran from Milan to Naples by way of Rome, over 113 viaducts. Lorries that had needed two days for the journey now took eight hours.",
                site: &[Distant(5)],
                deeds: &[Link(2), Build(Supermarket), Grow(5)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Dig under the old city",
                why: "You cannot dig a hole in Rome without finding Rome. Build the new, and keep the old.",
                history: "Builders of a metro line in Rome struck an army barracks from Hadrian’s time, nine metres down. It had 39 rooms, some with mosaic floors. A new plan for the station put the barracks behind glass, where passengers could see them.",
                site: &[Capital],
                deeds: &[Work(Science, 12), Grow(5), Treasury(1000)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 1,
                },
            },
            Mission {
                name: "Unite old enemies",
                why: "Rome once made nations kneel. Now ask them here to sign as equals.",
                history: "In 1957 six countries signed the Treaty of Rome on the Capitoline Hill, the start of what is now the European Union. The printing was late. Between the first and last pages, the volumes they signed were blank.",
                site: &[Provincial],
                deeds: &[
                    Friends(2),
                    Gift(800),
                    Abroad {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Gold { amount: 1200 },
            },
        ],
    ],
};
