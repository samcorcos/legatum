//! Research and sources: `docs/design/missions/egypt.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "The gift of the river",
    ambition: "Every loaf can feed a family or an army, never both. What will Egypt fight for, and what will it give back?",
    missions: [
        [
            Mission {
                name: "Bring home the myrrh",
                why: "Send someone to the far coast, and plant what they bring back in your own fields.",
                history: "Hatshepsut, a woman who ruled as pharaoh, sent ships to Punt, a land historians still cannot place for certain. They came home with thirty-one living myrrh trees. The trees were set in the ground in Egypt for the god Amun.",
                site: &[Provincial],
                deeds: &[Voyage(9), Improve(Farm, 2)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
            Mission {
                name: "Rush the narrow pass",
                why: "They expect you on the easy road. Come through the pass and shoot them down outside.",
                history: "Thutmose III’s officers warned him against a narrow pass on the way to Megiddo. He led the army through it himself and won outside the city. His men stopped to plunder, so they had to wall the city in and besiege it.",
                site: &[Frontier(5)],
                deeds: &[
                    Rout {
                        units: 3,
                        by: Some(Ranged),
                        place: Place::TheirLand,
                    },
                    Encamp { units: 3, turns: 5 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Archer,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Pay the tomb builders",
                why: "The men who cut your tomb are hungry. Keep pay ready, or they will walk out again.",
                history: "The men who cut the pharaohs’ tombs lived together in one village. When Ramesses III’s officials left them without grain, they walked past the guards shouting that they were hungry. A papyrus records it: the first strike we know of.",
                site: &[Capital],
                deeds: &[GreatDeed, Treasury(100)],
                prize: Prize::Building { building: Mill },
            },
            Mission {
                name: "Make peace with Hatti",
                why: "You cannot break them. Win a city, give it back, and make a friend of an old enemy.",
                history: "Ramesses II fought the Hittites of Hatti for years and stormed their city of Deper, but never broke their power. In his twenty-first year he signed a treaty. Each side promised to respect the other’s land and help it against attack.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Friends(1),
                ],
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
                why: "An army nobody has beaten is coming. Train riders who can meet it in the open.",
                history: "Sultan al-Salih Ayyub bought slaves, trained them as cavalry, freed them and housed them on a Nile island. In 1260 Egypt’s Mamluk horsemen beat a Mongol army at Ain Jalut in Galilee. By then such former slaves ruled Egypt themselves.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Rout {
                        units: 4,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Walk a giraffe to Paris",
                why: "You want a great power’s favour. Send a present its people will talk about for years.",
                history: "Muhammad Ali, who ruled Egypt for the Ottoman sultan, wanted French help to modernise it. In 1826 he sent King Charles X a giraffe caught in Sudan. She walked nearly 900 kilometres from Marseille to Paris, and crowds came to see her.",
                site: &[Provincial],
                deeds: &[Gift(200), Abroad { units: 1, turns: 4 }],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Let them into the town",
                why: "They think the open gate is a welcome. Let them in, and close the streets behind them.",
                history: "In 1807 British troops entered Rosetta, in the Nile Delta, without a fight. Once they were spread through the narrow streets, the garrison fired from the windows and roofs. The British lost 185 dead, whose heads were shown on stakes in Cairo.",
                site: &[Provincial, Small(7)],
                deeds: &[
                    Rout {
                        units: 3,
                        by: None,
                        place: Place::Home,
                    },
                    Grow(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Dig the Suez Canal",
                why: "Join two seas, and the ships of the world will pay to pass through your land.",
                history: "At first the government forced tens of thousands of peasants to dig with picks and shovels. A new ruler, Ismail, banned that in 1863, and steam shovels and dredgers took over. The canal opened in 1869.",
                site: &[Provincial],
                deeds: &[Wonder(Some(SuezCanal)), Grow(2)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Drill the farmers",
                why: "Turn a farming town into an army, and hold a port between you and your enemy.",
                history: "Muhammad Ali took peasants from their fields for his army. Some pulled out their front teeth so they could not load a musket. His son Ibrahim stormed the port of Acre in 1832, but European powers made him leave Syria in 1840.",
                site: &[Provincial, Small(8)],
                deeds: &[
                    Grow(3),
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Hold(6),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Lift the temples",
                why: "A new lake will drown them. Bring in a road, move them, and thank those who helped.",
                history: "A new dam was about to drown the temples of Abu Simbel. Workers laid roads, cut the temples into blocks and rebuilt them higher up, and Egypt gave smaller temples to countries that helped. The lake took the homes of tens of thousands of Nubians.",
                site: &[Distant(5), River],
                deeds: &[Gift(300), Road],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Take back the canal",
                why: "You dug it and others own it. Take back the city they hold, and join it to your own.",
                history: "Egypt nationalised the Suez Canal in July 1956. Israel attacked, then Britain and France bombarded and landed at Port Said, where many civilians died. Pressure from the United States and United Nations, more than Egypt’s army, made Britain and France leave that December.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Link(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Tank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Keep bread cheap",
                why: "The treasury needs Gold and the street needs bread. Find a way to have both.",
                history: "In January 1977 the government halved subsidies on 25 goods, as the International Monetary Fund advised. Crowds filled the streets for two days, and it backed down. Egyptians call bread aish, which also means life.",
                site: &[Provincial],
                deeds: &[Grow(5), Treasury(560)],
                prize: Prize::Building {
                    building: AirDefence,
                },
            },
            Mission {
                name: "Cross the canal",
                why: "A wall of sand stands on the far bank. Cut through it, and stop their tanks on foot.",
                history: "On 6 October 1973 Egyptian soldiers crossed the Suez Canal into Sinai, held by Israel since 1967. They cut its sand wall with water hoses, and infantry with missiles stopped Israeli tanks. Israeli troops crossed the other way before the ceasefire.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::MainBattleTank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Reunite the treasure",
                why: "A young king’s things lie in many places. Collect them, and pay for one great museum.",
                history: "Tutankhamun’s tomb was found in 1922, but its treasures were never all shown together. Pieces were moved from older museums to the Grand Egyptian Museum near the pyramids. In November 2025 it put almost the whole collection on display.",
                site: &[Capital],
                deeds: &[Tour(3), Treasury(1050)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
            Mission {
                name: "Trade land for peace",
                why: "You could keep their capital. Give it back, and end the wars that took it.",
                history: "In 1979 Egypt and Israel made peace. Here it was the other side that gave land back: Israel left almost all of Sinai by 1982. A copy of Ramesses’ treaty with the Hittites hangs at the United Nations.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Capital,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Friends(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::CombatDrone,
                    count: 3,
                },
            },
        ],
    ],
};
