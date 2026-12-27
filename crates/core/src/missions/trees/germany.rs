//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;
use crate::types::UnitKind::{Cataphract, Tank};

pub(super) const TREE: Tree = Tree {
    title: "Iron, trade and learning",
    ambition: "Can you feed the towns that supply your workshops and still give their inventors time to experiment?",
    missions: [
        [
            Mission {
                name: "Power the mines",
                why: "Turn mountain streams into power, and your mines can outwork any rival’s.",
                history: "Around 1225 the monks of Walkenried dug ponds and ditches to power their mines and smelters. Theirs became one of Germany’s richest monasteries. Plague emptied the hills, and three centuries later only an abbot and twelve monks were left, but miners went on digging ditches.",
                site: &[Highland],
                deeds: &[Improve(Mine, 1), Work(Science, 10), Build(Workshop)],
                prize: Prize::Building { building: Forge },
            },
            Mission {
                name: "Hire an army for Lübeck",
                why: "Your merchants need guarding. Pay soldiers now, and keep enough for the next war.",
                history: "In 1362 the Danish king beat the Hanseatic fleet, and Lübeck beheaded the mayor who had led it. Brun Warendorp commanded the city’s hired soldiers that year. Within a few years he was mayor, with a new Danish war to run.",
                site: &[Distant(4)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Build(Market),
                    Treasury(150),
                ],
                prize: Prize::Units {
                    unit: Cataphract,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Take Helsingborg castle",
                why: "Capture the castle that beat you, and the straits are open to your merchants.",
                history: "Seven years after losing at Helsingborg had cost one mayor of Lübeck his head, another came back to besiege it. Brun Warendorp died in the campaign in August 1369. In September the castle surrendered to the merchants’ towns, and Denmark made peace the next year.",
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
                deeds: &[Build(Library), Work(Science, 10), Treasury(300)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Bring clean water",
                why: "Let the river drive the pumps and the springs fill the cups, and your city thrives.",
                history: "Augsburg’s river water drove the pumps that raised its spring water into towers, and by 1545 the city kept the two apart. In 1580 Montaigne saw the rich Fuggers’ use for theirs: fish ponds with hidden taps that drenched the ladies’ petticoats.",
                site: &[River],
                deeds: &[Build(Forge), Improve(Farm, 2), Grow(3)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Light the blast furnace",
                why: "Set a furnace roaring in every city, and the age of iron belongs to you.",
                history: "In 1758 Franz von der Wenge, a cathedral canon, lit the Ruhr’s first blast furnace. Nuns downstream had sued to stop him, fearing for their fish, and lost. After his death an abbess’s men and an ironmaster fought over the works with weapons.",
                site: &[Provincial],
                deeds: &[GreatDeed, Improve(Mine, 2), Grow(3)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "House the miners",
                why: "Miners stay where their families can live. Give them homes, gardens and a railway.",
                history: "Franz Haniel wanted coke to make steel, and in 1847 he founded a coal mine at Essen. The company built miners’ homes, each with a shed and a big garden to feed the family. The pit closed in 1986, but homes still stand.",
                site: &[Distant(5)],
                deeds: &[Build(Mill), Link(2), Grow(5)],
                prize: Prize::Gold { amount: 800 },
            },
        ],
        [
            Mission {
                name: "Open a free port",
                why: "Let goods come and go without duty, and the world will store them with you.",
                history: "Hamburg joined the German customs union but kept a free port, where goods paid no duty. To build its warehouses the city cleared 20,000 people, many of them dockers, from these islands. It gave them no help to find new homes.",
                site: &[River, Provincial],
                deeds: &[Link(3), Build(StockExchange), Gift(500)],
                prize: Prize::Gold { amount: 900 },
            },
            Mission {
                name: "Measure the light",
                why: "Measure better than anyone alive, and see what the numbers refuse to explain.",
                history: "Berlin wanted to know whether gas or electric street lamps were cheaper. An institute on land given by the industrialist Werner Siemens measured light so exactly that it overturned a law of physics. Max Planck’s “act of desperation” to explain it began quantum physics.",
                site: &[Distant(5)],
                deeds: &[Build(Factory), Road, Treasury(850)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Raid like the Emden",
                why: "You cannot rule their seas, so strike where they feel safe and be gone by morning.",
                history: "In 1914 the cruiser Emden hunted alone in the Indian Ocean and captured nearly two dozen ships. At Madras it lit up the oil tanks with its searchlights and shelled them. Five people were killed. An Australian cruiser wrecked it that November.",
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
                    Work(Food, 10),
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
                history: "When the Soviets blocked the way into West Berlin in 1948, 19,000 people built an airport at Tegel in three months. Two Soviet-run radio towers stood too close to it. The French general Ganeval warned the Soviets, got no answer and blew the towers up.",
                site: &[Frontier(5)],
                deeds: &[Friends(1), Work(Food, 12), Grow(5)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Rebuild German science",
                why: "The old name is disgraced. Start again in a small town, and earn back trust.",
                history: "After the war the Americans wanted to dissolve Germany’s main research society, which had stood close to the Nazis. The British saved it by naming it after the physicist Max Planck. In 1948 it was refounded in the clubhouse of an aerodynamics testing ground.",
                site: &[Provincial, Small(12)],
                deeds: &[Build(ResearchLab), Link(2), Grow(5)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Bottle a star",
                why: "Hold a piece of the sun in a ring of magnets, and power need never run out.",
                history: "To fuse atoms as the sun does, gas must be heated past 100 million degrees without touching a wall. At Greifswald it took over a million hours to build magnets that could hold one. In 2015 the first glow lasted a tenth of a second.",
                site: &[Provincial],
                deeds: &[Wonder(None), Friends(1)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Reunite the country",
                why: "Pull down the wall, then fill the shops and mend the roads on the other side.",
                history: "On 9 October 1989 some 70,000 people marched through Leipzig, chanting “We are the people” and “No violence”. A month later the Berlin Wall opened. On 3 October 1990 East Germany joined the West, and there was one country again.",
                site: &[Distant(5)],
                deeds: &[Build(Supermarket), Link(2), Treasury(1200)],
                prize: Prize::Gold { amount: 1200 },
            },
        ],
    ],
};
