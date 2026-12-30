//! Research and sources: `docs/design/missions/athens.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "An education to Greece",
    ambition: "Every lesson you share makes a rival stronger. How much can Athens give away and still lead?",
    missions: [
        [
            Mission {
                name: "Spend the silver on arms",
                why: "Spend the silver on soldiers, not on handouts, and no invader will catch you unready.",
                history: "Around 483 BC the Athenians meant to share out their silver, ten drachmas each. Themistocles persuaded them to build warships instead. Enslaved people dug the ore. In 480 BC the ships fought Persia at Salamis, with four archers on each deck.",
                site: &[Provincial, Highland],
                deeds: &[
                    Improve(Mine, 1),
                    Rout {
                        units: 2,
                        by: Some(Ranged),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Spearman,
                    count: 2,
                },
            },
            Mission {
                name: "Send the ship to Delos",
                why: "Send a messenger out and keep the peace, so that no one dies before he comes home.",
                history: "Each year Athens sent a ship to the holy island of Delos, and nobody could be executed until it returned. In 399 BC this delayed the death of the philosopher Socrates. Plato tells the story in his Phaedo.",
                site: &[Coastal],
                deeds: &[Voyage(8), Peace(8)],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Spare the rebel port",
                why: "Take the port that defied you, then hand it back and let its people live.",
                history: "In 427 BC Athens voted to kill every man in rebel Mytilene, then changed its mind. A second ship arrived just in time. Athens still executed more than a thousand prisoners and shared out most of the island’s land among its own citizens.",
                site: &[Frontier(6)],
                deeds: &[Take {
                    aim: Aim::Port,
                    cities: 1,
                    terms: Terms::Return,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Crossbowman,
                    count: 1,
                },
            },
            Mission {
                name: "Shelter the philosophers",
                why: "Your teachers are in danger, so send them to a friend and bring them home safely.",
                history: "A chronicler says the emperor Justinian ended the teaching of philosophy in Athens in 529. The historian Agathias says seven philosophers left for Persia and disliked it. A peace treaty in 532 let them go home and keep their beliefs.",
                site: &[Provincial],
                deeds: &[Friends(1), Voyage(10)],
                prize: Prize::Building {
                    building: University,
                },
            },
        ],
        [
            Mission {
                name: "Win the Acropolis",
                why: "Take the castle on the hill and hold it, and the country around will answer to you.",
                history: "In the 1380s Nerio Acciaioli, a lord from a Florentine family, took the town of Athens from its Catalan rulers. Their castle on the Acropolis held out for more than a year longer. It fell to him in May 1388.",
                site: &[Frontier(6)],
                deeds: &[Take {
                    aim: Aim::Heights,
                    cities: 1,
                    terms: Terms::Hold(3),
                }],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Teach the West Greek",
                why: "Send your teachers abroad, and other countries will learn and print your language.",
                history: "Demetrios Chalkokondyles was born in Athens in 1423, but his relatives were banished. He taught Greek in Padua, Florence and Milan. In 1488 he edited the first printed Homer in Greek, published in Florence.",
                site: &[Provincial],
                deeds: &[Build(University), Friends(2), Work(Science, 5)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Retake the Acropolis",
                why: "Your own city is in other hands, so take it back and be ready to defend it.",
                history: "Greek rebels besieged the Ottoman garrison and Muslim families on the Acropolis until they surrendered in June 1822, out of water. Many of Athens’ Muslims were killed despite the terms. The Greeks held the hill until the Ottomans retook it in 1827.",
                site: &[Provincial],
                deeds: &[Take {
                    aim: Aim::Lost,
                    cities: 1,
                    terms: Terms::Hold(3),
                }],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Teach your rivals",
                why: "Teach anyone who comes, rivals too, and trust that you will still lead.",
                history: "When the University of Athens opened in 1837 it had 52 students. Most came from the Ottoman Empire, outside the new Greek kingdom. They paid nothing to attend.",
                site: &[Capital],
                deeds: &[GreatDeed, Peace(10)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Win the race to the port",
                why: "Reach the great port before anyone else does, and make sure it stays yours.",
                history: "In 1912 Greece and its allies fought the Ottoman Empire. The Greek government told its army to hurry to Thessaloniki, home to a large Jewish community. The city surrendered to the Greeks as Bulgarian troops, their allies and rivals, came near.",
                site: &[Frontier(7)],
                deeds: &[Take {
                    aim: Aim::Port,
                    cities: 1,
                    terms: Terms::Keep,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
            Mission {
                name: "Revive the Games",
                why: "Rebuild the old stadium in marble, and invite the world to compete in it.",
                history: "In 1896 Athens held the first modern Olympic Games, after Georgios Averoff paid to restore the ancient stadium. Spyros Louis, a shepherd from nearby Marousi, won the marathon. Offered riches, he asked only for a cart to carry his water.",
                site: &[Provincial],
                deeds: &[Wonder(None), Friends(1)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Blow up the viaduct",
                why: "An enemy lives on its supply line. Slip in at night and cut it.",
                history: "In November 1942 two rival Greek resistance groups and a small Allied team attacked the Italian guards at the Gorgopotamos viaduct and blew it up. The railway carried supplies for the German army in Africa. By 1943 the two groups were fighting each other.",
                site: &[Frontier(6)],
                deeds: &[
                    Raid(3),
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Sail out and come home",
                why: "When the enemy is too strong, send your best away safely and bring them back later.",
                history: "During the German invasion of 1941 the Greek fleet left for Alexandria in Egypt, the old cruiser Averof with it. She patrolled the Indian Ocean from Bombay. In October 1944 she anchored near Athens again, bringing the Greek government home from exile.",
                site: &[Coastal],
                deeds: &[Voyage(12)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Give the dead a face",
                why: "Dig carefully as you build, and let your city meet the people beneath it.",
                history: "In 1994 and 1995, digging for a metro station at Kerameikos uncovered a mass grave, probably from the great plague of Athens. The station there was cancelled. From one skull, scientists rebuilt the face of a girl of about eleven and named her Myrtis.",
                site: &[Provincial],
                deeds: &[Link(2), Work(Science, 6)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
            Mission {
                name: "Build a rebel radio",
                why: "Build a radio the soldiers cannot silence, and hold the gates while it speaks.",
                history: "In November 1973 students at the Athens Polytechnic built a radio transmitter and called for help against the military junta. A tank broke down their gate. A later study named 24 dead, struck down in streets and homes across the city.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Garrison { units: 3, turns: 6 }],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Bring the marbles home",
                why: "Send someone to ask a friend for your lost treasures, and bring them home.",
                history: "In 2023 Pope Francis gave Athens three pieces of the Parthenon that the Vatican had held for about two hundred years. They joined the Acropolis Museum. Greece has also asked for the many sculptures in the British Museum, which Britain has not returned.",
                site: &[Capital],
                deeds: &[Abroad { units: 1, turns: 4 }, Voyage(10)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Launch the fleet again",
                why: "Your power began in these harbours, so take the ports across the water once more.",
                history: "By 2012 archaeologists had uncovered ancient ship sheds in the harbours of Piraeus. They think some held ships that beat Persia at Salamis in 480 BC. Athens later used its navy to force other Greek cities to pay and obey.",
                site: &[Coastal],
                deeds: &[
                    Take {
                        aim: Aim::Port,
                        cities: 2,
                        terms: Terms::Within(10),
                    },
                    Rout {
                        units: 3,
                        by: Some(Ranged),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::CombatDrone,
                    count: 3,
                },
            },
        ],
    ],
};
