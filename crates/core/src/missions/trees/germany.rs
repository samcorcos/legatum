//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The price of a foundry",
    ambition: "Can you feed the towns that supply your workshops and still give their inventors time to experiment?",
    branches: [
        Branch {
            name: "Water and iron",
            missions: [
                Mission {
                    name: "The monks’ waterworks",
                    history: "Cistercian monks began building the water system that helped miners extract ore in the Upper Harz. Work on the network stretched over some eight centuries.",
                    site: &[Highland],
                    deeds: &[Improve(Mine, 1), Work(Science, 10), Build(Workshop)],
                },
                Mission {
                    name: "Two kinds of water",
                    history: "By 1545 Augsburg kept spring water for drinking separate from river water for industry. In the next century the city even had a butchers’ hall cooled by water.",
                    site: &[River],
                    deeds: &[Build(Forge), Improve(Farm, 2), Grow(3)],
                },
                Mission {
                    name: "Völklingen ironworks",
                    history: "A suspended conveyor installed in 1911 survives at Völklingen ironworks. Gas from the blast furnaces powered six great engines that pumped compressed air back towards the furnaces.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Improve(Mine, 3), Grow(4)],
                },
                Mission {
                    name: "Houses by the pit",
                    history: "At Essen’s Zollverein coal mine the railway lines, coke ovens and miners’ homes survive together. Fritz Schupp and Martin Kremmer designed Shaft XII, which began producing coal in 1932.",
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
                    history: "In 1362 Brun Warendorp commanded mercenaries for Lübeck. Within four years he sat on the city council. He later led the Hanseatic forces against the Danish king.",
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
                    history: "In 1369 Brun Warendorp commanded a squadron equipped by Riga and the Wendish towns. He died in August during the siege of Helsingborg. The town surrendered to the Hanseatic cities in September.",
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
                    name: "Speicherstadt",
                    history: "Hamburg built its warehouse district on narrow islands in the Elbe between 1885 and 1927. The islands together stretch barely more than a kilometre.",
                    site: &[River, Provincial],
                    deeds: &[Link(3), Build(StockExchange), Gift(500)],
                },
                Mission {
                    name: "The Berlin airlift",
                    history: "During the Soviet blockade of West Berlin, the western Allies flew supplies into the city. In 1948 some 19,000 workers built a third airport at Tegel in just three months.",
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
                    history: "After early trials with red ink, Gutenberg’s team printed only the text of his Bible. Buyers made their own arrangements for craftsmen to colour and bind the pages.",
                    site: &[Small(6)],
                    deeds: &[Build(Library), Work(Science, 10)],
                },
                Mission {
                    name: "The fourth faculty",
                    history: "Heidelberg opened its university in 1386 with theology, law and philosophy. Anyone wishing to study medicine had to wait another two years.",
                    site: &[Provincial, Small(7)],
                    deeds: &[Build(University), Link(2), Peace(15)],
                },
                Mission {
                    name: "A common measure",
                    history: "Werner Siemens gave private land in Charlottenburg to the German Empire for a national institute devoted to precise measurement. In 1887 the project won parliamentary backing.",
                    site: &[Distant(5)],
                    deeds: &[Build(Factory), Road, Treasury(850)],
                },
                Mission {
                    name: "The testing ground",
                    history: "In February 1948 scientists founded today’s Max Planck Society in the clubhouse of an aerodynamics testing facility. Its first president was the chemist Otto Hahn.",
                    site: &[Provincial, Small(12)],
                    deeds: &[Build(ResearchLab), Link(3), Grow(5)],
                },
            ],
        },
    ],
};
