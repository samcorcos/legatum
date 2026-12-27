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
                    name: "Perhaps parrots",
                    history: "The oldest inscription in Bengal orders a storehouse stocked with rice, oil and coins for people in distress. One line names the dangers it guards against. Scholars argue over whether the last of them is parrots.",
                    site: &[Distant(6)],
                    deeds: &[Build(Granary), Treasury(250)],
                },
                Mission {
                    name: "Todar Mal’s ten years",
                    history: "Akbar’s officials set each district’s land tax in cash from the average of ten years. They had exact figures for only five. For the rest they took the word of people known to be honest.",
                    site: &[Distant(5)],
                    deeds: &[Build(Market), Improve(Farm, 4), Grow(3)],
                },
                Mission {
                    name: "The chain of justice",
                    history: "Jahangir wrote that his first order as emperor was for a chain of pure gold with sixty bells, hung from Agra fort. Anyone wronged by his officials could shake it and be heard.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Treasury(900)],
                },
                Mission {
                    name: "The milk strike",
                    history: "In 1946 dairy farmers around Anand stopped selling their milk until the government let them run their own dairy. By their account it gave in after fifteen days. Their cooperative became Amul.",
                    site: &[Distant(6), Small(10)],
                    deeds: &[Build(Factory), Treasury(1000), Grow(5)],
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
                    site: &[Distant(5), Small(6)],
                    deeds: &[Build(University), Friends(1), Grow(3)],
                },
                Mission {
                    name: "Savitribai’s second sari",
                    history: "In 1848 Savitribai Phule helped open a school for girls in Pune. Opponents threw stones and dung at her as she walked to teach. Her biographer says she carried a second sari to change into.",
                    site: &[Distant(5), Small(8)],
                    deeds: &[Road, Build(University), Work(Science, 10)],
                },
                Mission {
                    name: "The first votes",
                    history: "Voters in Chini, high in the Himalaya, went first, in October 1951, ahead of the snow. Most Indians could not read, so every candidate had a picture for a symbol and a separate ballot box.",
                    site: &[Distant(7)],
                    deeds: &[Link(5), Grow(5)],
                },
            ],
        },
        Branch {
            name: "Elephants to rockets",
            missions: [
                Mission {
                    name: "Five hundred elephants",
                    history: "Seleucus, one of Alexander’s generals, crossed the Indus to fight Chandragupta. Their peace included a marriage agreement, though its terms are argued over. Seleucus gave up land for 500 elephants, and elephants helped him win at Ipsus.",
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
                    name: "Shivaji’s inventory",
                    history: "Shivaji’s rules forbade his raiders to take cows, women or children. Soldiers were searched on the way home, and extra loot came out of their pay. Even Khafi Khan, a hostile historian, wrote that he spared mosques.",
                    site: &[Highland],
                    deeds: &[Fortify(1), Raid(3)],
                },
                Mission {
                    name: "Iron rockets",
                    history: "Mysore cased its war rockets in iron, so they flew farther than paper ones. Tipu Sultan is said to have had 5,000 rocket men. After the British faced them, William Congreve began building rockets in England.",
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
                    deeds: &[Build(ResearchLab), Work(Science, 10), Friends(1)],
                },
            ],
        },
    ],
    goals: &[],
};
