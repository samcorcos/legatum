//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;
use crate::types::UnitKind::{AutonomousArmour, Cataphract, Tank};

pub(super) const TREE: Tree = Tree {
    title: "Iron, trade and learning",
    ambition: "Can you feed the towns that supply your workshops and still give their inventors time to experiment?",
    missions: [
        [
            Mission {
                name: "Power the mines",
                why: "Turn mountain streams into power, and your mines can outwork any rival’s.",
                history: "Around 1225 the monks of Walkenried dug ponds and ditches to power their mines and smelters. Theirs became one of Germany’s richest monasteries.",
                site: &[Highland],
                deeds: &[Improve(Mine, 1), Work(Science, 7), Build(Workshop)],
                prize: Prize::Building { building: Forge },
            },
            Mission {
                name: "Guard the merchants",
                why: "Your merchants need guarding. Pay soldiers now, and keep enough for the next war.",
                history: "Lübeck led a league of trading towns, the Hanse. In 1362 the Danish king beat its fleet, and Lübeck beheaded the mayor who had led it. Brun Warendorp, who commanded the city’s hired soldiers that year, was mayor within a few years.",
                site: &[Distant(4)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Build(Market),
                    Treasury(100),
                ],
                prize: Prize::Units {
                    unit: Cataphract,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Take the straits castle",
                why: "Capture the castle that beat you, and the straits are open to your merchants.",
                history: "In 1362 Lübeck lost to Denmark at Helsingborg and beheaded its mayor for it. Seven years later another mayor, Brun Warendorp, besieged the castle there and died during the campaign. It surrendered that September, and Denmark made peace the next year.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                ],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Open a university",
                why: "Give a quiet town the scholars, and the roads that bring them students.",
                history: "Heidelberg’s university opened in 1386 with three faculties. Its charter promised a fourth, medicine, which came two years later. In 1474 the doctors bought two medical books, a purchase still on record, and in 1593 they planted a garden of healing herbs.",
                site: &[Distant(4)],
                deeds: &[Build(University), Link(2), Grow(2)],
                prize: Prize::Building { building: Mill },
            },
        ],
        [
            Mission {
                name: "Print the Bible",
                why: "Back an inventor with borrowed money, and put books in every town.",
                history: "Gutenberg tried printing his Bible’s headings in red, gave up, and left gaps for each buyer to have coloured by hand. In 1455 his backer Johann Fust sued him for the money he had lent. Gutenberg probably lost the Bibles and much of his workshop.",
                site: &[Small(6)],
                deeds: &[Build(Library), Work(Science, 7), Treasury(210)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Bring clean water",
                why: "Clean water keeps a border town alive in a siege. Build the pumps, then guard them.",
                history: "Augsburg used its river to drive pumps, which raised clean spring water into towers for the city. Two of those towers stood on older towers of the city’s defences. By 1545 it kept the river water and the spring water apart.",
                site: &[Frontier(5)],
                deeds: &[Build(Forge), Improve(Farm, 2), Repel(2)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Light the blast furnace",
                why: "Set a furnace roaring in every city, and the age of iron belongs to you.",
                history: "In 1758 Franz von der Wenge, a cathedral canon, lit the Ruhr’s first blast furnace. Nuns downstream had sued to stop him, fearing for their fish, and lost. After his death an abbess’s men and an ironmaster fought over the works with weapons.",
                site: &[Frontier(5)],
                deeds: &[GreatDeed, Improve(Mine, 2), Grow(2)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "House the miners",
                why: "Miners stay where their families can live. Give them homes, gardens and a railway.",
                history: "Franz Haniel wanted coke, a fuel made from coal, to make steel, and in 1847 he founded a coal mine at Essen. The company built miners’ homes, each with a shed and a big garden. The pit closed in 1986, but homes still stand.",
                site: &[Distant(5)],
                deeds: &[Build(Mill), Link(2), Grow(4)],
                prize: Prize::Gold { amount: 800 },
            },
        ],
        [
            Mission {
                name: "Open a free port",
                why: "Let goods come and go without duty, and the world will store them with you.",
                history: "Hamburg joined the German customs union but kept a free port, where goods paid no duty. To build its warehouses the city cleared 20,000 people, many of them dockers, from the harbour islands, and gave them no help to find new homes.",
                site: &[River, Provincial],
                deeds: &[Link(3), Build(StockExchange), Gift(350)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Measure the light",
                why: "Measure better than anyone alive, and you may find what nobody can explain.",
                history: "Berlin wanted to know whether gas or electric street lamps were cheaper. An institute on land given by the industrialist Werner Siemens measured light so exactly that it overturned a law of physics. Max Planck’s “act of desperation” to explain it began quantum physics.",
                site: &[Distant(5)],
                deeds: &[Build(Factory), Road, Treasury(600)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Strike and be gone",
                why: "You cannot rule their seas, so strike where they feel safe and be gone by morning.",
                history: "In 1914 the cruiser Emden hunted alone in the Indian Ocean and captured nearly two dozen ships. At Madras it shelled the oil tanks, and five people were killed. An Australian cruiser wrecked it that November.",
                site: &[Coastal],
                deeds: &[
                    Raid(5),
                    Muster {
                        class: Mounted,
                        units: 2,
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
                deeds: &[
                    Build(Factory),
                    Work(Food, 7),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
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
                deeds: &[Friends(1), Work(Food, 8), Grow(4)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Rebuild German science",
                why: "The old name is disgraced. Start again in a small town, and earn back trust.",
                history: "After the war the Americans wanted to dissolve Germany’s main research society, which had stood close to the Nazis. The British saved it by naming it after the physicist Max Planck. In 1948 it was refounded in the clubhouse of an aerodynamics testing ground.",
                site: &[Provincial, Small(12)],
                deeds: &[Build(ResearchLab), Link(2), Grow(4)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Build a fusion reactor",
                why: "Hold a piece of the sun in a ring of magnets, and power need never run out.",
                history: "To fuse atoms as the sun does, gas must be heated past 100 million degrees without touching a wall. At Greifswald it took over a million hours to build a machine to hold it. In 2015 the first glow lasted a tenth of a second.",
                site: &[Provincial],
                deeds: &[Wonder(None), Friends(1)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Reunite the country",
                why: "Pull down the wall, then fill the shops and mend the roads on the other side.",
                history: "On 9 October 1989 some 70,000 people marched through Leipzig, chanting “We are the people” and “No violence”. A month later the Berlin Wall opened. On 3 October 1990 East Germany joined West Germany, and there was one country again.",
                site: &[Distant(5)],
                deeds: &[Build(Supermarket), Link(2), Treasury(840)],
                prize: Prize::Units {
                    unit: AutonomousArmour,
                    count: 2,
                },
            },
        ],
    ],
};
