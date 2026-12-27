//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Iron, trade and learning",
    ambition: "Can you feed the towns that supply your workshops and still give their inventors time to experiment?",
    branches: [
        Branch {
            name: "Water and iron",
            missions: [
                Mission {
                    name: "The monks’ waterworks",
                    history: "Around 1225 the monks of Walkenried dug ponds and ditches to power their mines and smelters. Theirs became one of Germany’s richest monasteries. Plague emptied the hills, and three centuries later only an abbot and twelve monks were left, but miners went on digging ditches.",
                    site: &[Highland],
                    deeds: &[Improve(Mine, 1), Work(Science, 10), Build(Workshop)],
                },
                Mission {
                    name: "Two kinds of water",
                    history: "Augsburg’s river water drove the pumps that raised its spring water into towers, and by 1545 the city kept the two apart. In 1580 Montaigne saw the rich Fuggers’ use for theirs: fish ponds with hidden taps that drenched the ladies’ petticoats.",
                    site: &[River],
                    deeds: &[Build(Forge), Improve(Farm, 2), Grow(3)],
                },
                Mission {
                    name: "Völklingen ironworks",
                    history: "Julius Buch’s works at Völklingen closed after six years, beaten by cheap British iron. Carl Röchling made it Germany’s biggest maker of iron girders. In the Second World War 12,393 people did forced labour there, and his heir Hermann was jailed for crimes against humanity.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Improve(Mine, 3), Grow(4)],
                },
                Mission {
                    name: "Houses by the pit",
                    history: "Franz Haniel wanted coke to make steel, and in 1847 he founded a coal mine at Essen. The company built miners’ homes, each with a shed and a big garden to feed the family. The pit closed in 1986, but homes still stand.",
                    site: &[Distant(5)],
                    deeds: &[Link(3), Improve(Mine, 2), Grow(6)],
                },
            ],
        },
        Branch {
            name: "The trading towns",
            missions: [
                Mission {
                    name: "Lübeck’s hired men",
                    history: "In 1362 the Danish king beat the Hanseatic fleet, and Lübeck beheaded the mayor who had led it. Brun Warendorp commanded the city’s hired soldiers that year. Within a few years he was mayor, with a new Danish war to run.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Muster {
                            class: Melee,
                            units: 2,
                        },
                        Build(Market),
                        Treasury(150),
                    ],
                },
                Mission {
                    name: "Helsingborg holds out",
                    history: "Seven years after losing at Helsingborg had cost one mayor of Lübeck his head, another came back to besiege it. Brun Warendorp died in the campaign in August 1369. In September the castle surrendered to the merchants’ towns, and Denmark made peace the next year.",
                    site: &[Distant(5)],
                    deeds: &[
                        Conquer(1),
                        Muster {
                            class: Ranged,
                            units: 2,
                        },
                        Road,
                    ],
                },
                Mission {
                    name: "The warehouse islands",
                    history: "Hamburg joined the German customs union but kept a free port, where goods paid no duty. To build its warehouses the city cleared 20,000 people, many of them dockers, from these islands. It gave them no help to find new homes.",
                    site: &[River, Provincial],
                    deeds: &[Link(3), Build(StockExchange), Gift(500)],
                },
                Mission {
                    name: "The Berlin airlift",
                    history: "When the Soviets blocked the way into West Berlin in 1948, 19,000 people built an airport at Tegel in three months. Two Soviet-run radio towers stood too close to it. The French general Ganeval warned the Soviets, got no answer and blew the towers up.",
                    site: &[Frontier(5)],
                    deeds: &[Friends(1), Work(Food, 12), Grow(5)],
                },
            ],
        },
        Branch {
            name: "A republic of science",
            missions: [
                Mission {
                    name: "Colour by hand",
                    history: "Gutenberg tried printing his Bible’s headings in red, gave up, and left gaps for each buyer to have coloured by hand. In 1455 his backer Johann Fust sued him for the money he had lent. Gutenberg probably lost the Bibles and much of his workshop.",
                    site: &[Small(6)],
                    deeds: &[Build(Library), Work(Science, 10)],
                },
                Mission {
                    name: "The fourth faculty",
                    history: "Marsilius of Inghen left Paris to run a new university at Heidelberg. It opened in 1386 without medicine, which came two years later. In 1390 the elector drove out the town’s Jews and gave the university their houses, their manuscripts and their synagogue.",
                    site: &[Provincial, Small(7)],
                    deeds: &[Build(University), Link(2), Peace(15)],
                },
                Mission {
                    name: "A common measure",
                    history: "Berlin wanted to know whether gas or electric street lamps were cheaper. An institute on land given by the industrialist Werner Siemens measured light so exactly that it overturned a law of physics. Max Planck’s “act of despair” to explain it began quantum physics.",
                    site: &[Distant(5)],
                    deeds: &[Build(Factory), Road, Treasury(850)],
                },
                Mission {
                    name: "The testing ground",
                    history: "After the war the Americans wanted to dissolve Germany’s main research society, which had stood close to the Nazis. The British saved it by naming it after the physicist Max Planck. In 1948 it was refounded in the clubhouse of an aerodynamics testing ground.",
                    site: &[Provincial, Small(12)],
                    deeds: &[Build(ResearchLab), Link(3), Grow(5)],
                },
            ],
        },
    ],
};
