//! Research and sources: `docs/design/missions/aztecs.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Out of the lake",
    ambition: "Everything was won from the water or from a neighbour. What will you keep when both turn on you?",
    branches: [
        Branch {
            name: "The lake",
            missions: [
                Mission {
                    name: "Chinampas",
                    history: "Farmers marked out beds in the shallow lake, built them up with mud and rotting plants, and planted willows round the edges. Canals between the beds watered the crops.",
                    site: &[Provincial, Small(3)],
                    deeds: &[Improve(Farm, 3), Grow(2)],
                },
                Mission {
                    name: "The ally’s dike",
                    history: "Lake Texcoco kept flooding Tenochtitlan. Moctezuma I asked for help from Nezahualcoyotl, the king of allied Texcoco, and a dike some sixteen kilometres long was built across the lake.",
                    site: &[Capital],
                    deeds: &[Friends(1), Fortify(1), Improve(Farm, 3)],
                },
                Mission {
                    name: "Years under water",
                    history: "In 1629 the lake came back and stood in Mexico City for five years. Perhaps 30,000 died, most of them Indigenous or enslaved. The viceroy considered moving the capital to drier ground, then stayed.",
                    site: &[Provincial, Highland],
                    deeds: &[Road, Reach(13)],
                },
                Mission {
                    name: "The last chinampas",
                    history: "Mexico City drained its lake and pumped water from Xochimilco’s springs. In 2019 a UN study counted some 20,900 chinampas, with about 3,600 still farmed. Wild axolotls live in the canals.",
                    site: &[Provincial],
                    deeds: &[Improve(Farm, 5), Build(Supermarket)],
                },
            ],
        },
        Branch {
            name: "Painted books",
            missions: [
                Mission {
                    name: "The burned histories",
                    history: "The ruler Itzcoatl had the old painted histories burned. It was not wise, Nahua elders later explained, that all the people should know them. The state could then tell its own version.",
                    site: &[Capital],
                    deeds: &[Build(Library), Work(Science, 8)],
                },
                Mission {
                    name: "Latin at Tlatelolco",
                    history: "At a college opened in 1536, Nahua boys learned Latin. One friar objected that they would show up ignorant priests. In 1552 two Nahua scholars there made a book of healing plants.",
                    site: &[Provincial, Small(6)],
                    deeds: &[Build(University), Grow(3)],
                },
                Mission {
                    name: "The town’s case",
                    history: "Under Spanish rule Indigenous people went to court to defend their land. Their evidence included painted maps with Nahuatl writing. From the 1590s a tax of half a real paid for legal help.",
                    site: &[Provincial, Small(8)],
                    deeds: &[Improve(Farm, 4), Peace(20)],
                },
                Mission {
                    name: "What the diggers struck",
                    history: "In 1978 electricity workers digging in Mexico City hit a carved stone of the goddess Coyolxauhqui. Thirteen buildings were pulled down to uncover the great temple the Spaniards had destroyed.",
                    site: &[Capital],
                    deeds: &[Build(ResearchLab), Treasury(1000)],
                },
            ],
        },
        Branch {
            name: "The flower wars",
            missions: [
                Mission {
                    name: "Taken alive",
                    history: "A Mexica soldier rose in rank by the captives he took. They were led home alive, and many were killed as offerings to the gods. Each rank had its own war suit.",
                    site: &[Provincial],
                    deeds: &[
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                        Veterans { level: 1, units: 2 },
                    ],
                },
                Mission {
                    name: "Oztoma",
                    history: "The Mexica took Oztoma and settled warriors and their families in a fortress there. Chronicles from the capital say the Chontal townspeople were wiped out. The province’s own record says they survived.",
                    site: &[Conquered],
                    deeds: &[Fortify(1), Grow(3)],
                },
                Mission {
                    name: "Salt water",
                    history: "In 1521 the Spaniards and many thousands of Indigenous allies cut the aqueduct to Tenochtitlan, a city already struck by smallpox. People drank from the salt lake and ate lizards and leather. The city held for about three months.",
                    site: &[Capital],
                    deeds: &[
                        Fortify(3),
                        Garrison {
                            units: 5,
                            turns: 15,
                        },
                        Repel(5),
                    ],
                },
                Mission {
                    name: "Zapata’s tin box",
                    history: "Anenecuilco kept its old land papers in a tin box. Zapata studied them, and a priest translated the Nahuatl words. He hid the box in the church before going to war for the fields.",
                    site: &[Frontier(5), Small(10)],
                    deeds: &[
                        Muster {
                            class: Melee,
                            units: 4,
                        },
                        Improve(Farm, 4),
                        Repel(4),
                    ],
                },
            ],
        },
    ],
};
