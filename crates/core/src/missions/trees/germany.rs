//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;
use crate::types::UnitKind::{Cavalry, Cuirassier, Howitzer, Knight, Phalangite, Tank};

pub(super) const TREE: Tree = Tree {
    title: "Iron, railways and learning",
    ambition: "You can strike before anyone is ready. Can you build the towns, mines and railways that make it possible?",
    missions: [
        [
            Mission {
                name: "Trap the legions",
                why: "The legions are strung out on a bad road. Attack before they can form a line.",
                history: "In AD 9 Arminius, a Cheruscan in Roman service, lured three legions onto rough ground, where allied Germanic tribes destroyed them. In the nineteenth century German nationalists made him their first hero, though no German nation existed in his time.",
                site: &[Distant(4)],
                deeds: &[
                    Rout {
                        units: 4,
                        by: None,
                        place: Place::Home,
                    },
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Power the mines",
                why: "Turn mountain streams into power, and your mines can outwork any rival’s.",
                history: "Around 1225 the monks of Walkenried dug ponds and ditches to power their mines and smelters. Theirs became one of Germany’s richest monasteries.",
                site: &[Highland],
                deeds: &[Improve(Mine, 2), Build(Workshop), Treasury(100)],
                prize: Prize::Building { building: Forge },
            },
        ],
        [
            Mission {
                name: "Take the straits castle",
                why: "Find an ally, take the port that shut you out, and hold it until your ships sail free.",
                history: "In 1362 Lübeck lost to Denmark at Helsingborg and executed its mayor for it. The trading towns then joined with Sweden and Mecklenburg. They destroyed Copenhagen, took Helsingborg castle in 1369, and made Denmark sign a peace the next year.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Hold(6),
                    },
                    Friends(1),
                ],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Save Augsburg",
                why: "Riders are raiding deep into your land. Hold the walls, then meet them with your own.",
                history: "In 955 Hungarian horsemen besieged Augsburg, but left when King Otto’s army came near. On 10 August his armoured riders beat them on the Lechfeld nearby. He led Saxons, Franks, Bavarians, Swabians and Bohemians, and little is known of how the battle went.",
                site: &[River],
                deeds: &[
                    Fortify(0),
                    Rout {
                        units: 3,
                        by: Some(Mounted),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: Knight,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Outrun the Swedes",
                why: "They have settled into your town. Be back before they know you are coming.",
                history: "In 1675 the Swedes occupied Brandenburg while its army was in Franconia. The elector brought it back in about three weeks, and his riders, with musketeers on carts, surprised them at Rathenow. Days later he won at Fehrbellin.",
                site: &[River],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Rout {
                        units: 2,
                        by: Some(Mounted),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: Cuirassier,
                    count: 1,
                },
            },
            Mission {
                name: "Print the Bible",
                why: "Back a new machine, then send its printers out to work in your other towns.",
                history: "Gutenberg’s Bible was printed at Mainz around 1455 and decorated by hand. In 1462 an army took the town and drove out many people, printers among them. By 1500 about 250 places in Europe had printing shops, many of them run by Germans.",
                site: &[Small(6)],
                deeds: &[Build(University), Tour(3)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Beat Napoleon at Leipzig",
                why: "Nobody can beat him alone. Bring your friends together, then attack from every side.",
                history: "In October 1813 Prussia, Russia, Austria and Sweden beat Napoleon at Leipzig. More than 90,000 men were killed or wounded. Some 20,000 Germans fought on Napoleon’s side, and Saxon and Württemberg soldiers deserted him during the battle.",
                site: &[Frontier(5)],
                deeds: &[
                    Friends(2),
                    Rout {
                        units: 5,
                        by: None,
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: Cavalry,
                    count: 1,
                },
            },
            Mission {
                name: "Besiege the capital",
                why: "Their capital sits behind great walls. Bring up your guns, and end the war there.",
                history: "From September 1870 German armies surrounded Paris, and in January they shelled the city itself. The shells killed about 100 people, and hunger and cold killed many thousands more. Paris gave in after four months, and France gave up Alsace and part of Lorraine.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Capital,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                ],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Open the line to Paris",
                why: "Two fortresses stand in your army’s way. Take them, and the trains can get through.",
                history: "In 1870 the French fortress of Toul stopped trains to the German army around Paris. It fell on 23 September, and Strasbourg five days later. The shelling of Strasbourg killed 341 civilians, and Germany then annexed the city.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::River,
                        cities: 2,
                        terms: Terms::Within(8),
                    },
                    Link(3),
                ],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
            Mission {
                name: "House the miners",
                why: "Miners stay where their families can live. Give them homes, gardens and a railway.",
                history: "Franz Haniel wanted coke, a fuel made from coal, to make steel, and in 1847 he founded a coal mine at Essen. The company built miners’ homes, each with a shed and a big garden. The pit closed in 1986, but homes still stand.",
                site: &[Distant(5)],
                deeds: &[GreatDeed, Improve(Mine, 2), Grow(3)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Strike and be gone",
                why: "You cannot rule their seas, so strike where they feel safe and be gone by morning.",
                history: "In 1914 the cruiser Emden hunted alone in the Indian Ocean. It shelled oil tanks at Madras, hitting the town as well, and sank a Russian cruiser and a French destroyer at Penang. An Australian cruiser wrecked it that November.",
                site: &[Coastal],
                deeds: &[
                    Raid(5),
                    Rout {
                        units: 2,
                        by: Some(Ranged),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: Tank,
                    count: 1,
                },
            },
            Mission {
                name: "Make bread from air",
                why: "Pull fertiliser out of thin air, and no blockade can stop you.",
                history: "At Oppau in 1913 BASF began making ammonia from the nitrogen in the air. It fed the fields, and in the First World War it kept Germany in explosives. In 1921 a fertiliser silo there blew up and killed more than 500 people.",
                site: &[Distant(5)],
                deeds: &[Wonder(None), Improve(Farm, 2)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Keep Berlin fed",
                why: "They have closed every road. Prove that a city can live on what friends fly in.",
                history: "In 1948 the Soviets blocked the way into West Berlin, and the Western Allies flew in food and coal. To land more planes, 19,000 people built an airport at Tegel in three months. The French blew up two Soviet-run radio towers that stood too close.",
                site: &[Frontier(5)],
                deeds: &[Friends(2), Work(Food, 8), Grow(4)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Rebuild German science",
                why: "The old name is disgraced. Start again far from the capital, and earn back trust.",
                history: "After the war the Americans wanted to dissolve Germany’s main research society, which had stood close to the Nazis. The British saved it by naming it after the physicist Max Planck. In 1948 it was refounded in the clubhouse of an aerodynamics testing ground.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Link(2), Grow(3)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Drift with the ice",
                why: "Send a ship to the far north, and bring home what it learns about a warming world.",
                history: "In 2019 the German research ship Polarstern let itself freeze into the Arctic ice and drifted with it for most of a year. Scientists from 20 countries studied the changing climate there. It came home to Bremerhaven after 389 days.",
                site: &[Coastal],
                deeds: &[Voyage(14), Work(Science, 6)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Reunite the country",
                why: "Win over the powers that can say no, then join the two halves together again.",
                history: "In October 1989 some 70,000 people marched through Leipzig, chanting “No violence”, and a month later the Berlin Wall opened. Britain, France and the Soviet Union had doubts, but agreed to one Germany. East and West were united on 3 October 1990.",
                site: &[Distant(5)],
                deeds: &[Friends(2), Link(4), Grow(5)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
