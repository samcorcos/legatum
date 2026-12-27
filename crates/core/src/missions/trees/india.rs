//! Research and sources: `docs/design/missions/india.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "One empire, many courts",
    ambition: "The farther the court, the less of it reaches the treasury. How far can one ruler be heard?",
    branches: [
        Branch {
            name: "The revenue",
            missions: [
                Mission {
                    name: "The parrots of Mahasthan",
                    history: "The oldest inscription in Bengal is a broken Mauryan order to an official far from the capital. The storehouse must be filled with grain, oil and coin, against flood, fire and parrots.",
                    site: &[Distant(6)],
                    deeds: &[Build(Granary), Treasury(250)],
                },
                Mission {
                    name: "Todar Mal’s ten years",
                    history: "Akbar’s minister Todar Mal set the land tax in cash by averaging ten years of recorded harvests and prices. The state’s share came to about a third.",
                    site: &[Provincial],
                    deeds: &[Build(Market), Link(3), Treasury(500)],
                },
                Mission {
                    name: "The diwani",
                    history: "In 1765 the Mughal emperor gave the East India Company the right to collect Bengal’s taxes. When famine came four years later, the Company did not lower them. Estimates of the dead run from one million to ten.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Treasury(900)],
                },
                Mission {
                    name: "The milk strike",
                    history: "In 1946 dairy farmers around Anand stopped selling their milk until the government let them run their own dairy. By their account it gave in after fifteen days. Their cooperative became Amul.",
                    site: &[Provincial, Small(8)],
                    deeds: &[Build(Supermarket), Link(4), Grow(5)],
                },
            ],
        },
        Branch {
            name: "Many voices",
            missions: [
                Mission {
                    name: "Ashoka’s promise",
                    history: "After his war on Kalinga, Ashoka had his remorse carved in stone. He told peoples beyond the border to live without fear of him, and had healing herbs, for humans and for animals, planted in neighbouring kingdoms.",
                    site: &[Frontier(5)],
                    deeds: &[Build(Library), Gift(100), Peace(20)],
                },
                Mission {
                    name: "Fatehpur Sikri",
                    history: "Akbar built a new capital beside a holy man’s home. In its house of worship Muslims, Hindus, Jains, Zoroastrians and Jesuits argued before him. After about fourteen years the court moved away.",
                    site: &[Provincial, Small(6)],
                    deeds: &[Found(1), Build(University)],
                },
                Mission {
                    name: "Savitribai’s second sari",
                    history: "In 1848 Savitribai Phule helped open a school for girls in Pune. Opponents threw stones and dung at her as she walked to teach. Her biographer says she carried a second sari to change into.",
                    site: &[Provincial, Small(8)],
                    deeds: &[Build(University), Work(Science, 12)],
                },
                Mission {
                    name: "The first votes",
                    history: "Voters in the Himalayan district of Chini went first, in October 1951, ahead of the snow. Most Indians could not read, so every candidate had a picture for a symbol and a separate ballot box.",
                    site: &[Distant(7)],
                    deeds: &[Road, Reach(12), Peace(20)],
                },
            ],
        },
        Branch {
            name: "Elephants to rockets",
            missions: [
                Mission {
                    name: "Five hundred elephants",
                    history: "Seleucus, one of Alexander’s generals, crossed the Indus to fight Chandragupta. They settled it with a marriage. Seleucus gave up border lands for 500 elephants, and elephants helped him win at Ipsus.",
                    site: &[Frontier(4)],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                        Friends(1),
                    ],
                },
                Mission {
                    name: "The branded horse",
                    history: "Mughal nobles were paid to keep cavalry, and some borrowed men and horses for inspection day. Akbar had horses branded and troopers described on paper, so none could be counted twice.",
                    site: &[Provincial],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 3,
                        },
                        Garrison {
                            units: 4,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "Iron rockets",
                    history: "Mysore’s army fired rockets cased in iron, which flew farther than any in Europe. After storming Tipu Sultan’s capital in 1799, the British sent rocket cases home to study.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Fortify(2),
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                        Repel(4),
                    ],
                },
                Mission {
                    name: "The church at Thumba",
                    history: "India’s space programme began in 1963, when an American rocket went up from a fishing village on the magnetic equator. The church became an office and rockets came by bicycle. To make room, 183 families had to move.",
                    site: &[Provincial, Coastal],
                    deeds: &[Build(ResearchLab), Work(Science, 12), Friends(1)],
                },
            ],
        },
    ],
};
