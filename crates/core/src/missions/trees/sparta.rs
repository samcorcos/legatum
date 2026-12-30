//! Research and sources: `docs/design/missions/sparta.md`.
use super::prelude::*;
use crate::types::{BuildingKind, UnitKind};

pub(super) const TREE: Tree = Tree {
    title: "The wall of men",
    ambition: "You have the best soldiers in Greece and never enough of them. What is worth losing one for?",
    missions: [
        [
            Mission {
                name: "Take the rich valley",
                why: "Better soil lies over the mountains. Take it, and make its people feed your army.",
                history: "Sparta conquered the Messenians and turned them into helots, bound to land they no longer owned. The Spartan poet Tyrtaeus said they carried half their crop to their masters, like donkeys worn out by heavy loads.",
                site: &[Frontier(5)],
                deeds: &[Take {
                    aim: Aim::Nearest,
                    cities: 1,
                    terms: Terms::Keep,
                }],
                prize: Prize::Building {
                    building: BuildingKind::Granary,
                },
            },
            Mission {
                name: "Raise boys as soldiers",
                why: "Take the boys young and feed them little. Nobody will want to fight the men.",
                history: "Spartan boys left home at seven to live in companies. Plutarch says that from twelve they had one coat a year, slept on rushes they broke off by hand, and stole to eat. Any who were caught were whipped, for stealing so badly.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Veterans { level: 2, units: 2 },
                ],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Free the city and leave",
                why: "Drive the tyrants out of a rival city, then give it back to its people and go home.",
                history: "In 510 BC King Cleomenes of Sparta besieged the tyrants of Athens. They left after their children were captured on the way out. Herodotus reports an Athenian story that a rival family had bribed the oracle at Delphi to send the Spartans.",
                site: &[Frontier(6)],
                deeds: &[Take {
                    aim: Aim::Heights,
                    cities: 1,
                    terms: Terms::Return,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Camp on their doorstep",
                why: "Stay on their land all year, and they will lose their fields and their workers.",
                history: "In 413 BC King Agis of Sparta built a fort at Decelea, in sight of Athens, and kept soldiers there all year. Thucydides says Athens lost all its sheep, and more than twenty thousand slaves escaped, many of them craftsmen.",
                site: &[Frontier(6)],
                deeds: &[
                    Encamp { units: 3, turns: 6 },
                    Raid(3),
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Building { building: Agoge },
            },
        ],
        [
            Mission {
                name: "Refuse the peace",
                why: "Others have signed away your hills, so fight on with the best men you have.",
                history: "In 1479 Venice made peace with the Ottomans and gave up part of Mani, south of Sparta. Korkodeilos Kladas, a captain of its Greek soldiers, rebelled. Venice put a price on his head. He beat one Ottoman force, then escaped by sea.",
                site: &[Highland],
                deeds: &[
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                    Veterans { level: 2, units: 2 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Build the hill city",
                why: "A strong castle on a hill draws people up, and they will build a great city below it.",
                history: "In 1249 a Frankish lord built a castle at Mystras, near Sparta. The Byzantines received it in 1262. From 1348 it was the capital of their lands in southern Greece, with a palace, fine churches and the philosopher Plethon.",
                site: &[Provincial, Highland],
                deeds: &[Wonder(None), Fortify(1)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Camp round the capital",
                why: "Their greatest city needs food from outside, so camp around it until it falls.",
                history: "In 1821 Theodoros Kolokotronis, with men from Mani among his troops, set camps around Tripolitsa, the Ottoman capital of southern Greece, until its food ran out. When it fell the Greeks killed thousands of Muslims, women and children among them, and enslaved others.",
                site: &[Frontier(7)],
                deeds: &[
                    Encamp { units: 4, turns: 6 },
                    Take {
                        aim: Aim::Largest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Lend out your captains",
                why: "Lend your best men to a foreign army, and they will learn how others fight.",
                history: "Theodoros Kolokotronis, an outlaw from Sparta’s part of Greece, fled to the island of Zante. There he joined Greek troops in British service as a captain and helped drive the French from a nearby island. In 1821 he led Greeks against the Ottomans.",
                site: &[Provincial],
                deeds: &[GreatDeed, Abroad { units: 2, turns: 6 }],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Beat them on the beach",
                why: "The men are away and troop ships are in the bay. Pick up whatever is sharp.",
                history: "In 1826 an Egyptian army tried to crush Mani, south of Sparta. While the men of Mani held a wall at Verga, it landed troops at Diros and burned two villages. Greek accounts say women left the harvest and attacked them with sickles.",
                site: &[Provincial, Coastal],
                deeds: &[
                    Fortify(1),
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
            Mission {
                name: "Rebuild Sparta",
                why: "Your people have a country again. Bring them down from the hill to a new city.",
                history: "After independence the new Greek state built Sparta again on its ancient site, with wide streets and squares. Most people left Mystras, ruined in the war, and came back down to the valley.",
                site: &[Provincial, Small(8)],
                deeds: &[Link(2), Grow(5)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Call the emigrants home",
                why: "Your sons work far away, so call them home to help take the forts on the hills.",
                history: "When Greece went to war with the Ottoman Empire in 1912, thousands of Greeks came home from America to fight. In 1913 the Greek army broke through at the fort of Bizani and took Ioannina, which became part of Greece.",
                site: &[Frontier(7)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Live on their letters",
                why: "Let your young people work in a friendly country, and they will send their wages home.",
                history: "By 1910 about three quarters of the young men around Sparta had left, most of them for the United States. Greeks there wrote home and sent money. Nearly every village in Greece gained from it, and many families paid off their debts.",
                site: &[Provincial],
                deeds: &[Friends(1), Treasury(600)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Answer the call for help",
                why: "An ally is under attack far away, so send the most experienced soldiers you have.",
                history: "In 1950 Greece sent an infantry unit called the Sparta Battalion to defend South Korea. Its men came from all over Greece. One night in January 1951 they held Hill 381 against a Chinese attack, fighting hand to hand.",
                site: &[Provincial],
                deeds: &[
                    Veterans { level: 2, units: 2 },
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::AllyLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::MechanisedInfantry,
                    count: 1,
                },
            },
            Mission {
                name: "Run the old road",
                why: "A runner once came to Sparta to ask for help, so open that road again.",
                history: "In 490 BC an Athenian ran to Sparta to ask for help against Persia. In 1982 John Foden and other British airmen followed his route, about 250 kilometres, to the statue of Leonidas in Sparta. A yearly race began in 1983.",
                site: &[Provincial],
                deeds: &[Road, Tour(2)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Help the freed city",
                why: "People you once held down now rule themselves. Help their walls stand, and make friends.",
                history: "Thebes broke Sparta’s army, then built the walled city of Messene in 369 BC for the Messenians, many of whom had been helots. This ended Spartan rule over them. Since 1986 archaeologists have uncovered its theatre, stadium and walls.",
                site: &[Conquered],
                deeds: &[Fortify(2), Friends(1), Grow(3)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Stand with the few",
                why: "You will never have many soldiers, so show what a few of the best can do.",
                history: "In 480 BC Leonidas held the pass of Thermopylae against Persia with three hundred Spartans and thousands of allies. Most allies left before the end. The men of Thespiae chose to stay and died with him. His statue now stands in modern Sparta.",
                site: &[Frontier(4)],
                deeds: &[
                    Veterans { level: 2, units: 3 },
                    Rout {
                        units: 5,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
