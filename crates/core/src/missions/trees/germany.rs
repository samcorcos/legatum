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
                    deeds: &[Improve(Mine, 1), Work(Science, 10), Grow(2)],
                },
                Mission {
                    name: "Two kinds of water",
                    history: "By 1545 Augsburg kept spring water for drinking separate from river water for industry. In the next century the city even had a butchers’ hall cooled by water.",
                    site: &[River],
                    deeds: &[Build(Forge), Improve(Farm, 2), Grow(3)],
                },
                Mission {
                    name: "Völklingen ironworks",
                    history: "A suspended conveyor installed in 1911 still hangs at Völklingen ironworks. Six of the engines built between 1905 and 1914 to blow gas also survive.",
                    site: &[Provincial],
                    deeds: &[Build(Factory), GreatDeed, Grow(3)],
                },
                Mission {
                    name: "Houses by the pit",
                    history: "At Essen’s Zollverein coal mine the railway lines, coke ovens and miners’ homes survive together. Architects Fritz Schupp and Martin Kemmer drew on Bauhaus design for the buildings of Shaft XII.",
                    site: &[Distant(5)],
                    deeds: &[Link(3), Improve(Mine, 2), Grow(6)],
                },
            ],
        },
        Branch {
            name: "The trading towns",
            missions: [
                Mission {
                    name: "Grain for the Hanse",
                    history: "Hanseatic merchants traded in goods that varied from town to town. Grain from cities such as Lübeck travelled through the same trading network as wax and furs from Novgorod.",
                    site: &[Provincial, Small(5)],
                    deeds: &[Build(Market), Improve(Farm, 2)],
                },
                Mission {
                    name: "Partners in Riga",
                    history: "A Lübeck merchant could have a partner in Riga sell his goods and reinvest the proceeds locally. Instead of charging a fee the partner could expect the same service in Lübeck.",
                    site: &[Distant(5)],
                    deeds: &[Friends(1), Gift(200), Work(Gold, 9)],
                },
                Mission {
                    name: "Speicherstadt",
                    history: "Hamburg built its warehouse district on narrow islands in the Elbe between 1885 and 1927. The islands together stretch barely more than a kilometre.",
                    site: &[River, Provincial],
                    deeds: &[Link(2), Build(Bank), Treasury(550)],
                },
                Mission {
                    name: "The Berlin airlift",
                    history: "In June 1948 American and British aircraft began landing supplies for blockaded Berlin at Tempelhof and Gatow. Much of the weight they flew in was coal.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Garrison {
                            units: 4,
                            turns: 15,
                        },
                        Build(AirDefence),
                        Grow(5),
                    ],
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
                    site: &[Provincial, Small(5)],
                    deeds: &[Build(University), Grow(3)],
                },
                Mission {
                    name: "A common measure",
                    history: "Werner Siemens gave private land in Charlottenburg to the German Empire for a national institute devoted to precise measurement. In 1887 the project won parliamentary backing.",
                    site: &[Provincial],
                    deeds: &[Build(Factory), Build(University), Road],
                },
                Mission {
                    name: "The testing ground",
                    history: "In February 1948 scientists founded today’s Max Planck Society in the clubhouse of an aerodynamics testing facility. Its first president was the chemist Otto Hahn.",
                    site: &[Provincial, Small(7)],
                    deeds: &[Build(ResearchLab), Link(3), Peace(20)],
                },
            ],
        },
    ],
};
