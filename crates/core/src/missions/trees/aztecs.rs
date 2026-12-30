//! Research and sources: `docs/design/missions/aztecs.md`.
use super::prelude::*;
use crate::types::{UnitClass, UnitKind};

pub(super) const TREE: Tree = Tree {
    title: "Out of the lake",
    ambition: "Everything was won from the water or from a neighbour. What will you keep when both turn on you?",
    missions: [
        [
            Mission {
                name: "Farm the lake",
                why: "Your people need more land. Found a new town, and build farms out into the lake.",
                history: "Farmers marked out beds in the shallow lake, built them up with mud and rotting plants, and planted willows round the edges. Canals between the beds watered the crops.",
                site: &[Provincial, Small(3)],
                deeds: &[Found(1), Improve(Farm, 3)],
                prize: Prize::Building { building: Workshop },
            },
            Mission {
                name: "Bring back the ears",
                why: "Your overlord doubts that you can fight. Beat his enemy hand to hand, and bring proof.",
                history: "Legend says the city of Culhuacan sent its Mexica subjects to fight Xochimilco, to test them. Ten men took eighty captives and cut off their ears as proof. The rulers of Culhuacan now saw that the Mexica were warriors.",
                site: &[Frontier(5)],
                deeds: &[Rout {
                    units: 2,
                    by: Some(Melee),
                    place: Place::TheirLand,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Spearman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Take them alive",
                why: "Your soldiers rise by the captives they take. Win hand to hand, then make peace.",
                history: "From about 1455 to 1519 the Mexica fought the flower wars against Tlaxcala and its neighbours. Many captives were led home and killed as offerings. Historians argue whether these wars were mostly ritual, or a conquest that kept failing.",
                site: &[Frontier(5)],
                deeds: &[
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                    Veterans { level: 1, units: 2 },
                    Peace(8),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Leave the king in place",
                why: "Camp on his land until the king gives in, then give him back his city to run for you.",
                history: "In the 1430s the Mexica conquered Cuauhnahuac, now Cuernavaca, and made it pay in cotton cloth. A modern study finds that its royal family went on ruling. One early account says the Mexica king removed its lords.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Encamp { units: 2, turns: 3 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Raise the great temple",
                why: "Your temple must outgrow every rival’s. Build it, and win the war that will open it.",
                history: "In 1487 the ruler Ahuitzotl finished a larger great temple in Tenochtitlan. War captives were killed at its opening. Accounts written after the Spanish conquest disagree widely on how many, and the largest figure is over 80,000.",
                site: &[Capital],
                deeds: &[
                    Wonder(None),
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Hold the causeways",
                why: "They have cut the water and they outnumber you. Make them pay for every bridge.",
                history: "In 1521 the Spaniards and many thousands of allies, among them the Nahua of Tlaxcala, besieged Tenochtitlan. Smallpox had already struck, the aqueduct was cut, and people drank salty water and ate lizards and leather. The city fell after about three months.",
                site: &[Capital],
                deeds: &[
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::Home,
                    },
                    Garrison { units: 3, turns: 6 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Break the siege ring",
                why: "They mean to starve you out. Dig in, hold on, and beat them outside your own walls.",
                history: "In 1812 José María Morelos fortified Cuautla, in a region later named after him, against the Spanish king’s army. People inside starved and fell ill. After 72 days he and some of his troops broke through the lines and escaped.",
                site: &[Provincial, Small(7)],
                deeds: &[
                    Fortify(2),
                    Rout {
                        units: 4,
                        by: None,
                        place: Place::Home,
                    },
                    Garrison { units: 3, turns: 6 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Hold the hill forts",
                why: "The best army in the world is climbing the hill. Meet it with what you have.",
                history: "On 5 May 1862 French troops attacked the hill forts at Puebla. Farmers from the mountains to the north, armed mostly with machetes, were first to face them. The French failed to take the hill, but took the city a year later.",
                site: &[Highland, Frontier(6)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::Home,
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
                name: "Buy back the oil",
                why: "Take the wells from the foreign companies, then find the Gold to pay for them.",
                history: "In 1938 President Lázaro Cárdenas seized the foreign oil companies, which had defied Mexico’s Supreme Court in a dispute with their workers. Mexico had to pay for them. People gave what they had, from jewellery to hens and turkeys.",
                site: &[Provincial, Small(8)],
                deeds: &[Build(Factory), Treasury(630)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Take the city, go home",
                why: "You went to war for your village’s fields. Take their capital, then go back and farm.",
                history: "Emiliano Zapata’s village had studied its old land papers before he went to war for its fields. In December 1914 his army and Pancho Villa’s occupied Mexico City. Zapata cared more for Morelos than for governing Mexico, and soon went home.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Capital,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Improve(Farm, 4),
                ],
                prize: Prize::Units {
                    unit: UnitKind::TrenchInfantry,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Fly for your ally",
                why: "A friend is fighting far from your border. Send planes to help the soldiers on the ground.",
                history: "In 1945 Mexico sent a fighter squadron, nicknamed the Aztec Eagles, to the Philippines. Its pilots attacked Japanese positions to help American and Filipino soldiers advancing on foot across Luzon. Seven of the pilots died.",
                site: &[Provincial],
                deeds: &[
                    Friends(1),
                    Rout {
                        units: 1,
                        by: Some(UnitClass::Air),
                        place: Place::AllyLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 1,
                },
            },
            Mission {
                name: "Cover a library in stone",
                why: "Fetch rock of every colour, and tell your whole history on one building.",
                history: "Juan O’Gorman covered Mexico City’s university library in pictures of the country’s history, from the peoples before the conquest onwards. He looked for natural stones in many regions. He found none in blue, so that part is crushed glass.",
                site: &[Provincial],
                deeds: &[Tour(3), Work(Science, 5)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Save the lake farms",
                why: "Your people’s oldest farms still feed the city. Keep them from being abandoned.",
                history: "The old lake farms of Mexico City are still worked, mostly for vegetables, maize and flowers. In 2019 a United Nations study counted about 20,900 of these beds, called chinampas. Only about 3,600 were still farmed.",
                site: &[Provincial],
                deeds: &[Improve(Farm, 5), Grow(3)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Rescue the neighbours",
                why: "You learned to pull people from the rubble. Go wherever the ground shakes next.",
                history: "After the 1985 earthquake in Mexico City, volunteers searched fallen buildings for survivors. People called them the Topos, or Moles. The next year an earthquake struck San Salvador, and Mexican Topos crawled into its collapsed buildings to bring out the victims.",
                site: &[Provincial],
                deeds: &[Voyage(12), Gift(420)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Photograph a black hole",
                why: "One telescope is too small. Join yours with your friends’ and see what nobody has.",
                history: "A telescope on the Sierra Negra, a volcano in Puebla, joined others around the world in 2017 to act as one. Together they produced the first images of black holes. Their sharpness could pick out a doughnut on the Moon.",
                site: &[Distant(5)],
                deeds: &[Friends(2), Build(ResearchLab), Work(Science, 6)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Bring back the lake",
                why: "It took centuries to drain. Feed the city from farms that leave room for the water.",
                history: "The Spaniards began draining the lakes around Mexico City in 1607. In 2018 voters rejected a new airport, already partly built on the dry bed of Lake Texcoco. A park with wetlands and lagoons opened there in 2024.",
                site: &[Capital],
                deeds: &[Work(Food, 8), Peace(12), Grow(5)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
