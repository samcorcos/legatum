//! Research and sources: `docs/design/missions/athens.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "An education to Greece",
    ambition: "Every lesson you share makes a rival stronger. How much can Athens give away and still lead?",
    branches: [
        Branch {
            name: "City and port",
            missions: [
                Mission {
                    name: "The silver at Laurion",
                    history: "Around 483 BC the Athenians meant to share out their silver, ten drachmas each. Themistocles persuaded them to build warships with it instead. Enslaved people dug the ore.",
                    site: &[Provincial, Highland],
                    deeds: &[
                        Improve(Mine, 2),
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                    ],
                },
                Mission {
                    name: "The Long Walls",
                    history: "Walls about six kilometres long joined Athens to its port. When plague struck, country people sheltering in the city died in stifling huts. After Athens surrendered, the walls came down to the music of flutes.",
                    site: &[Provincial, Coastal],
                    deeds: &[Fortify(1), Road, Grow(3)],
                },
                Mission {
                    name: "Room for the refugees",
                    history: "After the war of 1919 to 1922, refugees from Asia Minor crowded into Athens. Families lived on the balconies of the Municipal Theatre. Those who settled at Nea Ionia built up a carpet trade.",
                    site: &[Provincial, Coastal],
                    deeds: &[Build(Factory), Grow(5)],
                },
                Mission {
                    name: "The pit at Kerameikos",
                    history: "In 1994 and 1995, digging for a metro station uncovered a mass grave from the years of the great plague. Archaeologists found about 90 skeletons before bulldozers destroyed the pit. The station was then cancelled.",
                    site: &[Provincial],
                    deeds: &[Link(3), Work(Science, 12)],
                },
            ],
        },
        Branch {
            name: "Open schools",
            missions: [
                Mission {
                    name: "Aristotle’s school",
                    history: "Aristotle came to Athens as a foreigner. In 335 BC he rented buildings at the Lyceum, a public gymnasium, and started a school. He taught there for most of his remaining years and gathered a library.",
                    site: &[Provincial, Small(4)],
                    deeds: &[Build(Library), Work(Science, 8)],
                },
                Mission {
                    name: "Philosophers in Persia",
                    history: "The emperor Justinian closed the school at Athens in 529. The historian Agathias says seven philosophers left for Persia and disliked it. A peace treaty in 532 let them go home and keep their beliefs.",
                    site: &[Distant(4)],
                    deeds: &[Build(University), Friends(2)],
                },
                Mission {
                    name: "The open university",
                    history: "When the University of Athens opened in 1837 it had 52 students. Most came from the Ottoman Empire, outside the new Greek kingdom. They paid nothing to attend.",
                    site: &[Capital],
                    deeds: &[GreatDeed, Peace(15)],
                },
                Mission {
                    name: "The radio at the gates",
                    history: "In November 1973 students at the Athens Polytechnic built a radio transmitter from laboratory equipment and called for help against the military junta. A tank broke down their gate. Historians have named 24 of the dead.",
                    site: &[Provincial],
                    deeds: &[Build(ResearchLab), Peace(20)],
                },
            ],
        },
        Branch {
            name: "Beyond Attica",
            missions: [
                Mission {
                    name: "Nine Ways",
                    history: "Athens sent ten thousand settlers to Nine Ways in Thrace, and Thracians wiped them out. A second colony there became Amphipolis. When Sparta took it, the commander who came too late was exiled: Thucydides, the historian.",
                    site: &[Frontier(5), Distant(4)],
                    deeds: &[Fortify(0), Repel(2), Grow(1)],
                },
                Mission {
                    name: "The king’s jewel",
                    history: "In 1380 Athens belonged to the king of Aragon. He sent twelve men to defend the Acropolis, which he called the most precious jewel in the world. Eight years later a Florentine lord took it.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                        Garrison {
                            units: 3,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "The games of 1896",
                    history: "Greece was bankrupt when Athens prepared to hold the first modern Olympics. George Averoff, a Greek merchant in Egypt, paid to restore the ancient stadium. His statue went up outside before the opening.",
                    site: &[Distant(5)],
                    deeds: &[Treasury(900), Friends(3)],
                },
                Mission {
                    name: "The Antikythera scan",
                    history: "Sponge divers found a wreck off Antikythera in 1900. In it was a bronze machine of gears that followed the sun and moon. In 2005 an X-ray scanner was shipped from Britain to Athens to read its hidden parts.",
                    site: &[Distant(6), Coastal],
                    deeds: &[Build(ResearchLab), Friends(3)],
                },
            ],
        },
    ],
};
