//! Research and sources: `docs/design/missions/egypt.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "The gift of the river",
    ambition: "Every loaf can feed a family or raise a wall, never both. What will Egypt go hungry for?",
    missions: [
        [
            Mission {
                name: "Feed the starving south",
                why: "Open your grain stores to strangers, and your name will outlive the famine.",
                history: "Ankhtifi governed a province in the south. In his tomb he wrote that Upper Egypt was so hungry people ate their children, while his own towns had grain to give away. Historians argue over how far to believe him.",
                site: &[Provincial, Small(4)],
                deeds: &[Build(Granary), Grow(2), Gift(100)],
                prize: Prize::Units {
                    unit: UnitKind::Archer,
                    count: 2,
                },
            },
            Mission {
                name: "Pay the tomb builders",
                why: "The men who cut your tombs are hungry. Feed their village before they walk out.",
                history: "The men who cut the pharaohs’ tombs lived together in one village. When Ramesses III’s officials left them without grain, they walked past the guards shouting that they were hungry. A papyrus records it: the first strike we know of.",
                site: &[Provincial, Small(3)],
                deeds: &[Build(Library), Grow(2), Treasury(100)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Watch the desert road",
                why: "Build a fort at the frontier, and nobody comes near without your knowing.",
                history: "From forts on the upper Nile, officers wrote to Thebes about everyone who came near. One patrol reported the tracks of 32 men and three donkeys at the edge of the desert.",
                site: &[Frontier(4)],
                deeds: &[Fortify(0), Repel(2)],
                prize: Prize::Units {
                    unit: UnitKind::Cataphract,
                    count: 2,
                },
            },
            Mission {
                name: "Farm the Fayum",
                why: "Send people who know farming to new land, and it will feed the river towns.",
                history: "King Ptolemy II gave his finance minister a huge estate in the Fayum, a low green basin west of the Nile. In 257 BC farmers brought in from Heliopolis wrote to him that many mistakes had been made, because nobody there had experience of farming.",
                site: &[Distant(5)],
                deeds: &[Road, Build(Mill), Grow(2)],
                prize: Prize::Units {
                    unit: UnitKind::Knight,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Open the books to all",
                why: "Let anyone read, and give them the ink. Scholars will come to you.",
                history: "In 1005 the caliph al-Hakim opened a House of Knowledge in Cairo. People from all walks of life could read and copy the books, with ink and pens supplied free. Its biggest cost was paper.",
                site: &[Provincial, Small(6)],
                deeds: &[Build(University), Treasury(350)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Raise the river regiment",
                why: "Train riders who can ruin an invader’s supplies. Then watch your own back.",
                history: "Sultan al-Salih Ayyub bought slaves, freed them as soldiers and housed them on a Nile island. In 1250 they helped defeat a crusade. Officers then killed his heir, the new sultan, and chose a woman to rule, Shajar al-Durr, once a slave herself.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Veterans { level: 1, units: 3 },
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Carry the Nile to port",
                why: "A great port cannot live on salt water. Bring it the river and the grain boats.",
                history: "To bring Alexandria food and fresh water from the Nile, Muhammad Ali conscripted perhaps 300,000 peasants. Estimates of the casualties run from 12,000 to 100,000. Within twenty years sand had almost choked the canal.",
                site: &[Distant(5), Coastal],
                deeds: &[Link(2), Build(Bank), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
            Mission {
                name: "Drill the farmers",
                why: "Turn a farming town into an army, and never fear your neighbours again.",
                history: "Muhammad Ali filled his new army with peasants taken from their fields. Some pulled out their front teeth so they could not load a musket. He ruled that they could use the others.",
                site: &[Distant(5), Small(7)],
                deeds: &[
                    Grow(3),
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                ],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Rescue the old kings",
                why: "Robbers are emptying the royal tombs. Bring the kings somewhere safe.",
                history: "Robbers looted many royal tombs near Luxor. Some three thousand years ago priests moved the mummies to one hidden shaft to keep them safe. In 1881 a steamer took more than fifty of them to Cairo.",
                site: &[Distant(5)],
                deeds: &[Build(University), Grow(3), Garrison { units: 3, turns: 8 }],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Dig the Suez Canal",
                why: "Join two seas, and the ships of the world will pay to pass through your land.",
                history: "At first the government forced tens of thousands of peasants to dig with picks and shovels. A new ruler, Ismail, banned that in 1863, and steam shovels and dredgers took over. The canal opened in 1869.",
                site: &[Provincial],
                deeds: &[Wonder(Some(SuezCanal)), Grow(2)],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Take back the canal",
                why: "You dug it and others own it. Seize its offices and keep the ships moving.",
                history: "In 1956 teams listened to President Nasser on the radio, waiting for the name of the man who built the Suez Canal. It was their signal to seize the canal company’s offices. Most foreign pilots left, but ships kept moving.",
                site: &[Distant(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Link(2),
                    Grow(4),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Tank,
                    count: 1,
                },
            },
            Mission {
                name: "Lift the temples",
                why: "A new lake will drown them. Stop all other work until they are safe.",
                history: "A new dam was about to drown the temples of Abu Simbel. With help from some fifty countries they were cut into blocks and rebuilt 65 metres higher. The same lake took the homes of tens of thousands of Nubians.",
                site: &[Distant(6)],
                deeds: &[GreatDeed, Friends(1), Gift(280)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Keep bread cheap",
                why: "The treasury needs Gold and the street needs bread. Find a way to have both.",
                history: "In January 1977 the government halved subsidies on 25 goods, as the International Monetary Fund advised. Crowds filled the streets for two days, and it backed down. Egyptians call bread aish, which also means life.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(Mill), Grow(5), Treasury(560)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
            Mission {
                name: "Cross the canal",
                why: "A wall of sand stands on the far bank. Cut through it, and take a city beyond.",
                history: "On 6 October 1973 Egyptian soldiers crossed the Suez Canal into Sinai, held by Israel since 1967, and cut its sand wall with water cannon. Israeli troops crossed the other way before the ceasefire. A peace treaty in 1979 returned Sinai to Egypt.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Conquer(1),
                ],
                prize: Prize::Units {
                    unit: UnitKind::MechanisedInfantry,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Harvest the desert sun",
                why: "Nothing grows out there but heat. Turn it into light for every city you own.",
                history: "On 37 square kilometres of empty desert near Aswan, Egypt planned a solar park of up to 7.2 million panels. Summer heat there often passes 38 degrees, which is hard on the equipment, and sand settles on the panels.",
                site: &[Distant(5)],
                deeds: &[Build(ResearchLab), Link(2), Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 1,
                },
            },
            Mission {
                name: "Reunite the treasure",
                why: "Bring a young king’s things together again, and the world will come to see them.",
                history: "Tutankhamun’s tomb was found in 1922, but its treasures were never all shown together. The Grand Egyptian Museum opened near the pyramids in November 2025 and put almost the whole collection on display.",
                site: &[Capital],
                deeds: &[Treasury(1050), Friends(2), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::CombatDrone,
                    count: 3,
                },
            },
        ],
    ],
};
