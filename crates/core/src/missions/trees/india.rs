//! Research and sources: `docs/design/missions/india.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "One empire, many courts",
    ambition: "The farther the court, the less of it reaches the treasury. How far can one ruler be heard?",
    missions: [
        [
            Mission {
                name: "Stock the storehouse",
                why: "Fill a town’s store before the bad year comes, and keep the birds out.",
                history: "The oldest inscription in Bengal orders a storehouse stocked with rice, oil and coins for people in distress. One line names the dangers it guards against. Scholars argue over whether the last of them is parrots.",
                site: &[Provincial, Small(3)],
                deeds: &[Build(Granary), Grow(2), Treasury(180)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
            Mission {
                name: "Make peace for elephants",
                why: "Show a neighbour your riders, then make peace on your own terms.",
                history: "Seleucus, one of Alexander’s generals, crossed the Indus to fight Chandragupta. Their peace included a marriage agreement, though its terms are argued over. Seleucus gave up land for 500 elephants, and elephants helped him win a great battle at Ipsus.",
                site: &[Frontier(4)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Friends(1),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Knight,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Win without an army",
                why: "You could take their land. Win them over with gifts and medicine instead.",
                history: "After his war on Kalinga, Ashoka had his remorse carved in stone. He told peoples beyond the border to live without fear of him, and had healing herbs, for humans and for animals, planted in neighbouring kingdoms.",
                site: &[Frontier(5)],
                deeds: &[Build(Library), Gift(100), Peace(14)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Feed a great school",
                why: "Let whole villages feed your scholars, and pilgrims will cross Asia to learn.",
                history: "The Chinese pilgrim Xuanzang studied at Nalanda in the seventh century. King Harsha gave it 100 villages, which sent rice, butter and milk every day. Xuanzang counted 10,000 students, though historians doubt there was room for so many.",
                site: &[Provincial, Small(4)],
                deeds: &[Build(University), Link(1), Grow(2)],
                prize: Prize::Building { building: Mill },
            },
        ],
        [
            Mission {
                name: "Found a second capital",
                why: "Build a court where every faith can argue, far from the old one.",
                history: "The Mughal emperor Akbar built a new capital beside a holy man’s home. In its house of worship Muslims, Hindus, Jains, Zoroastrians and Jesuits argued before him. After about fourteen years the court moved away.",
                site: &[Distant(4), Small(6)],
                deeds: &[Road, Fortify(1), Grow(3)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Raid by the rules",
                why: "Strike from the hills and come home rich, with nothing you must be ashamed of.",
                history: "Shivaji, who founded the Maratha kingdom, forbade his raiders to take cows, women or children. Soldiers were searched on the way home, and extra loot came out of their pay. Even Khafi Khan, a hostile historian, wrote that he spared mosques.",
                site: &[Highland],
                deeds: &[Fortify(1), Raid(3)],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Open a school for girls",
                why: "They will throw stones at the teacher. Send her anyway, and fill the school.",
                history: "In 1848 Savitribai Phule helped open a school for girls in Pune. Opponents threw stones and dung at her as she walked to teach. Her biographer says she carried a second sari to change into.",
                site: &[Provincial, Small(8)],
                deeds: &[Grow(2), Build(University), Work(Science, 7)],
                prize: Prize::Gold { amount: 800 },
            },
            Mission {
                name: "Fire the iron rockets",
                why: "Bring a weapon your enemy has never faced, and take a city with it.",
                history: "Mysore cased its war rockets in iron, so they flew farther than paper ones. Tipu Sultan is said to have had 5,000 rocket men. After the British faced them, William Congreve began building rockets in England.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(1),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                    Take { aim: Aim::Nearest, cities: 1, terms: Terms::Taken },
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Sell your own milk",
                why: "The dealers set the price. Build your own dairy and set it yourself.",
                history: "In 1946 dairy farmers around Anand stopped selling their milk until the government let them run their own dairy. By their account it gave in after fifteen days. Their cooperative became Amul.",
                site: &[Distant(4), Small(9)],
                deeds: &[Build(Factory), Treasury(630), Grow(4)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "March to the sea",
                why: "Break an unjust law without raising a hand, and let the whole world see it.",
                history: "In 1930 Gandhi and 78 companions walked about 385 kilometres to the sea and gathered salt, breaking Britain’s monopoly on it. More than 60,000 people were arrested as others broke it too. An American reporter told the world how police beat unarmed marchers.",
                site: &[Coastal, Distant(6)],
                deeds: &[Link(3), Peace(14), Friends(1)],
                prize: Prize::Gold { amount: 900 },
            },
        ],
        [
            Mission {
                name: "Carry the vote uphill",
                why: "Every voice counts, even in the last village before the snow.",
                history: "In India’s first general election the voters of Chini, high in the Himalaya, went first, in October 1951, ahead of the snow. Most Indians could not read, so every candidate had a picture for a symbol and a separate ballot box.",
                site: &[Provincial, Small(9)],
                deeds: &[Road, Link(2), Grow(5)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Dam the mountain river",
                why: "Stop a mountain river, and the dry plains below will drink for good.",
                history: "Jawaharlal Nehru called the Bhakra Dam a temple of the new India, and said it was built by the unrelenting toil of man. Its lake drowned the old town of Bilaspur. When the water falls, the tops of its temples appear.",
                site: &[Highland, Provincial],
                deeds: &[Wonder(None), Grow(2)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Fly from a fishing town",
                why: "Start small, with a borrowed rocket and a bicycle. Space is not only for the rich.",
                history: "India’s space programme began in 1963, when an American rocket went up from a fishing village on the magnetic equator. The church became an office and rockets came by bicycle. To make room, 183 families had to move.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(ResearchLab), Work(Science, 7), Grow(3)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Make one tax for all",
                why: "Put one tax office in charge of it all, and sweep the barriers off your roads.",
                history: "India’s states once taxed goods at their own borders, where lorries queued to be checked. One national tax began at midnight on 1 July 2017. Within three days 22 states had closed their border posts.",
                site: &[Provincial],
                deeds: &[GreatDeed, Link(3), Treasury(630)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Land on the Moon",
                why: "Your last lander crashed. Find out why, build another and go back.",
                history: "In 2019 a software fault sent India’s lander off course, and it was lost close to the Moon. The next one had almost the same design. On 23 August 2023 it became the first to land near the lunar south pole.",
                site: &[Provincial, Small(10)],
                deeds: &[Treasury(1050), Work(Science, 8), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 1,
                },
            },
            Mission {
                name: "Share the sun",
                why: "Bring the sunny countries together, and let them build on what you know.",
                history: "India and France founded the International Solar Alliance in 2015, to help countries put up solar power. Its headquarters are at Gurugram, near Delhi. More than 120 countries have since joined.",
                site: &[Distant(6)],
                deeds: &[Friends(2), Gift(560), Link(4)],
                prize: Prize::Units {
                    unit: UnitKind::AutonomousArmour,
                    count: 2,
                },
            },
        ],
    ],
};
