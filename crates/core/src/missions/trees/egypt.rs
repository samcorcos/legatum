//! Research and sources: `docs/design/missions/egypt.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The gift of the river",
    ambition: "Every loaf can feed a family or raise a wall, never both. What will Egypt go hungry for?",
    branches: [
        Branch {
            name: "Bread",
            missions: [
                Mission {
                    name: "Ankhtifi’s grain",
                    history: "Ankhtifi governed a province in the south. In his tomb he wrote that Upper Egypt was so hungry people ate their children, while his own towns had grain to give away. Historians argue over how far to believe him.",
                    site: &[Provincial, Small(4)],
                    deeds: &[Build(Granary), Improve(Farm, 2), Gift(100)],
                },
                Mission {
                    name: "Hoarders in the Delta",
                    history: "In the 1060s the Nile failed and the caliph’s soldiers fought each other. Lords in the Delta hoarded the harvest and let the canals decay, until the vizier Badr al-Jamali retook the land by force.",
                    site: &[Distant(5)],
                    deeds: &[Improve(Farm, 4), Repel(3)],
                },
                Mission {
                    name: "The Mahmudiyya Canal",
                    history: "To join Alexandria to the Nile, Muhammad Ali conscripted perhaps 300,000 peasants. Estimates of the casualties run from 12,000 to 100,000. Within twenty years sand had almost choked the canal.",
                    site: &[Provincial, Coastal],
                    deeds: &[Road, Grow(5)],
                },
                Mission {
                    name: "The price of bread",
                    history: "In January 1977 the government cut subsidies on bread, sugar and tea. Crowds filled the streets, and within days the cuts were withdrawn. Egyptians call bread aish, which also means life.",
                    site: &[Capital],
                    deeds: &[Build(Supermarket), Grow(5), Treasury(1000)],
                },
            ],
        },
        Branch {
            name: "What lasts",
            missions: [
                Mission {
                    name: "The first strike",
                    history: "The men who cut the pharaohs’ tombs lived together in one village. When Ramesses III’s officials left them without grain, they walked past the guards shouting that they were hungry. It is the first strike on record.",
                    site: &[Provincial, Small(3)],
                    deeds: &[Build(Library), Grow(2)],
                },
                Mission {
                    name: "Free ink",
                    history: "In 1005 the caliph al-Hakim opened a House of Knowledge in Cairo. People from all walks of life could come in, read and copy the books, with ink, pens and paper supplied free.",
                    site: &[Capital],
                    deeds: &[Build(University), Work(Science, 10)],
                },
                Mission {
                    name: "The hidden kings",
                    history: "Some three thousand years ago priests gathered robbed royal mummies into one hidden shaft near Luxor. A local family found it and kept quiet for years. In 1881 a steamer took more than fifty mummies to Cairo.",
                    site: &[Capital],
                    deeds: &[
                        GreatDeed,
                        Garrison {
                            units: 3,
                            turns: 15,
                        },
                    ],
                },
                Mission {
                    name: "Abu Simbel",
                    history: "A new dam was about to drown the temples of Abu Simbel. With help from some fifty countries they were cut into blocks and rebuilt 65 metres higher. The same lake took the homes of tens of thousands of Nubians.",
                    site: &[Distant(6)],
                    deeds: &[Road, Build(ResearchLab), Friends(1)],
                },
            ],
        },
        Branch {
            name: "The gates",
            missions: [
                Mission {
                    name: "The Semna dispatches",
                    history: "From forts on the upper Nile, officers wrote to Thebes about everyone who came near. One patrol reported the tracks of 32 men and three donkeys at the edge of the desert.",
                    site: &[Frontier(4)],
                    deeds: &[Fortify(0), Repel(2)],
                },
                Mission {
                    name: "The river regiment",
                    history: "Sultan al-Salih Ayyub bought young slaves, freed them as soldiers and housed them on an island in the Nile. In 1250 they helped defeat a crusade. That same year they killed his son and took power.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Fortify(1),
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                        Veterans { level: 1, units: 3 },
                    ],
                },
                Mission {
                    name: "The Pasha’s conscripts",
                    history: "Muhammad Ali filled his new army with peasants taken from their fields. Some pulled out their front teeth so they could not load a musket. He ruled that they could use the others.",
                    site: &[Distant(6)],
                    deeds: &[
                        Road,
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                        Grow(3),
                    ],
                },
                Mission {
                    name: "The crossing",
                    history: "In October 1973 Egyptian troops crossed the Suez Canal and cut gaps in Israel’s sand wall with water cannon. In 1979 Egypt made peace with Israel, and the Arab League suspended it.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                        Conquer(1),
                        Peace(15),
                    ],
                },
            ],
        },
    ],
};
