//! Research and sources: `docs/design/missions/athens.md`.
use super::prelude::*;
use crate::types::UnitKind::{
    Arquebusier, Artillery, CombatDrone, Crossbowman, MechanisedInfantry,
};

pub(super) const TREE: Tree = Tree {
    title: "An education to Greece",
    ambition: "Every lesson you share makes a rival stronger. How much can Athens give away and still lead?",
    missions: [
        [
            Mission {
                name: "Spend the silver on arms",
                why: "Spend the silver on soldiers, not on handouts, and no invader will catch you unready.",
                history: "Around 483 BC the Athenians meant to share out their silver, ten drachmas each. Themistocles persuaded them to build warships with it instead. Enslaved people dug the ore.",
                site: &[Provincial, Highland],
                deeds: &[
                    Improve(Mine, 2),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Found the Lyceum",
                why: "Give a small town a great teacher, and students will come from everywhere.",
                history: "Aristotle came to Athens as a foreigner. In 335 BC he rented buildings at the Lyceum, a public gymnasium, and started a school. He taught there for most of his remaining years and gathered a library.",
                site: &[Distant(4), Small(4)],
                deeds: &[Build(Library), Grow(3), Work(Science, 8)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Raise the Long Walls",
                why: "Wall the road to your port, and no army on land can starve you out.",
                history: "Walls about six kilometres long joined Athens to its port. When Athens surrendered to Sparta, they were pulled down to the music of flutes. Later they were rebuilt with Persian help.",
                site: &[Distant(4)],
                deeds: &[Fortify(1), Road, Grow(3)],
                prize: Prize::Building { building: Mill },
            },
            Mission {
                name: "Take the rebel city",
                why: "A rebel city must fall. What you do with its people is still being argued.",
                history: "In 427 BC Athens voted to kill every man in rebel Mytilene, then changed its mind. A second ship chased the first, its crew eating at the oars, and arrived just in time. Athens still executed more than a thousand prisoners.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: Crossbowman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Shelter the philosophers",
                why: "Your teachers are in danger at home. Find them a friend and a place to teach.",
                history: "A chronicler says the emperor Justinian ended the teaching of philosophy in Athens in 529. The historian Agathias says seven philosophers left for Persia and disliked it. A peace treaty in 532 let them go home and keep their beliefs.",
                site: &[Distant(4)],
                deeds: &[Build(University), Friends(1), Gift(250)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Guard the Acropolis",
                why: "Others want the finest hill in the world. Walls and archers will keep it yours.",
                history: "In 1380 Athens belonged to the king of Aragon. He granted twelve men to defend the Acropolis, which he called the most precious jewel in the world. Eight years later a Florentine lord took it.",
                site: &[Distant(5)],
                deeds: &[
                    Fortify(1),
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                    Garrison {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Teach your rivals",
                why: "Teach anyone who comes, rivals too, and trust that you will still lead.",
                history: "When the University of Athens opened in 1837 it had 52 students. Most came from the Ottoman Empire, outside the new Greek kingdom. They paid nothing to attend.",
                site: &[Capital],
                deeds: &[GreatDeed, Peace(15)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Rail the way to the port",
                why: "Lay the first railway in the country, and bring the sea to your city’s door.",
                history: "In February 1869 a steam engine pulled six carriages from Athens to the port of Piraeus in about 19 minutes. Queen Olga was on board for the first trip. It was the first railway in Greece.",
                site: &[Distant(5)],
                deeds: &[Link(2), Treasury(600), Grow(3)],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Revive the Games",
                why: "Rebuild the old stadium in marble, and invite the world to compete in it.",
                history: "In 1896 Athens held the first modern Olympic Games, after Georgios Averoff paid to restore the ancient stadium. Spyros Louis, a shepherd from nearby Marousi, won the marathon. Offered riches, he asked only for a cart to carry his water.",
                site: &[Provincial],
                deeds: &[Wonder(None), Friends(1)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Settle the refugees",
                why: "Thousands arrive with nothing. Give them homes and work, and they build a city.",
                history: "After the war of 1919 to 1922, refugees from Asia Minor crowded into Athens. In the Municipal Theatre a family lived on every balcony. Those who settled at Nea Ionia built up a carpet trade.",
                site: &[Small(8), Distant(4)],
                deeds: &[Build(Factory), Road, Grow(6)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Blow up the viaduct",
                why: "An enemy lives on its supply line. Slip in at night and cut it.",
                history: "In November 1942 two rival Greek resistance groups and a British team blew up the Gorgopotamos viaduct, cutting the railway between Thessaloniki and Athens. Italian engineers repaired it in 19 days. By 1943 the resistance groups were fighting each other.",
                site: &[Frontier(5)],
                deeds: &[
                    Raid(5),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Hide the statues",
                why: "The enemy is coming. Put your treasures where no looter will find them.",
                history: "Before the Germans reached Athens in 1941, staff at the National Archaeological Museum dug pits in its floors and lowered the marble statues into them. The gold went to the Bank of Greece. After the war they had to excavate their own museum.",
                site: &[Distant(5)],
                deeds: &[Fortify(3), Link(2), Treasury(900)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Build a rebel radio",
                why: "Build a radio the soldiers cannot silence, and hold the gates while it speaks.",
                history: "In November 1973 students at the Athens Polytechnic built a radio transmitter and called for help against the military junta. A tank broke down their gate. A later study named 24 dead, struck down in streets and homes across the city.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Repel(3), Grow(4)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Give the dead a face",
                why: "Dig carefully as you build, and let your city meet the people beneath it.",
                history: "In 1994 and 1995, digging for a metro station at Kerameikos uncovered a mass grave, probably from the great plague of Athens. The station there was cancelled. From one skull, scientists rebuilt the face of a girl of about eleven and named her Myrtis.",
                site: &[Distant(5)],
                deeds: &[Link(2), Work(Science, 12), Grow(4)],
                prize: Prize::Units {
                    unit: MechanisedInfantry,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Read the bronze machine",
                why: "A machine two thousand years old came up from a wreck. Find out what it did.",
                history: "Sponge divers found a wreck off Antikythera in 1900. In it was a bronze machine of gears that followed the sun and moon. In 2005 an X-ray scanner was shipped from Britain to Athens to read its hidden parts.",
                site: &[Distant(6), Coastal],
                deeds: &[Road, Friends(2), Work(Science, 10)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Ask for the marbles back",
                why: "You gave the world so much. Build a museum for what is left, with room for what is away.",
                history: "The museum below the Acropolis opened in 2009. Its top floor is turned to line up with the Parthenon, in full view through the glass. White plaster casts stand in for the sculptures in the British Museum, which Greece has asked to have back.",
                site: &[Distant(5)],
                deeds: &[
                    Link(2),
                    Treasury(1500),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: CombatDrone,
                    count: 3,
                },
            },
        ],
    ],
};
