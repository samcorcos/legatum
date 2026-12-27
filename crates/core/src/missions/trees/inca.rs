//! Research and sources: `docs/design/missions/inca.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Four parts, one road",
    ambition: "An army eats every day it stands. How much land can you hold with storehouses and no coin?",
    branches: [
        Branch {
            name: "The great road",
            missions: [
                Mission {
                    name: "A day’s walk",
                    history: "Along the Inca roads stood tambos, lodgings with storehouses, often about a day’s walk apart. Nearby villages had to send people to run them as part of their labour tax.",
                    site: &[Distant(5)],
                    deeds: &[Build(Roadworks), Work(Food, 8)],
                },
                Mission {
                    name: "Huánuco Pampa",
                    history: "On a cold highland plain the Inca built a provincial capital with 497 storehouses. Most of its houses stood empty until people came to work for the state, which feasted them on beer, meat and maize.",
                    site: &[Distant(7)],
                    deeds: &[Road, Reach(8)],
                },
                Mission {
                    name: "The muleteer",
                    history: "Before he led a rebellion, Túpac Amaru II carried goods across the highlands with 350 mules. The trade gave him friends in many communities. He petitioned against forced labour in the mines and was ignored.",
                    site: &[Distant(8)],
                    deeds: &[Road, Grow(4), Friends(1)],
                },
                Mission {
                    name: "Six countries, one road",
                    history: "In 2014 Argentina, Bolivia, Chile, Colombia, Ecuador and Peru together had the Inca road named a World Heritage Site. Six countries had never made a joint bid for a cultural site before.",
                    site: &[Distant(8)],
                    deeds: &[Link(5), Friends(2), Peace(20)],
                },
            ],
        },
        Branch {
            name: "The storehouse",
            missions: [
                Mission {
                    name: "Chuño",
                    history: "Highland people left potatoes out in the frost, trod the water from them and dried them in the sun. Chuño keeps for years. Some found on the Peruvian coast had travelled down from the mountains.",
                    site: &[Highland, Small(4)],
                    deeds: &[Build(Granary), Work(Food, 12)],
                },
                Mission {
                    name: "Cochabamba’s maize",
                    history: "Huayna Capac seized the Cochabamba valley to grow maize for his army. By colonial testimony 14,000 people were brought from many nations to work it. Some were resettled for good.",
                    site: &[Distant(6)],
                    deeds: &[Found(1), Improve(Farm, 4)],
                },
                Mission {
                    name: "The knots remember",
                    history: "After the conquest a lord of Xauxa had his knotted cords read aloud to the chronicler Cieza. They listed all that his people had handed the Spaniards since Pizarro came: gold, silver, clothes, maize, llamas.",
                    site: &[Provincial],
                    deeds: &[
                        GreatDeed,
                        Garrison {
                            units: 3,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "The potato park",
                    history: "In 2004 six Quechua communities near Pisac signed an agreement with the International Potato Center in Lima. More than 400 native varieties went from its collection back to village fields.",
                    site: &[Highland, Small(10)],
                    deeds: &[Build(ResearchLab), Improve(Farm, 5)],
                },
            ],
        },
        Branch {
            name: "The last Inca",
            missions: [
                Mission {
                    name: "The stones that fought",
                    history: "Legend says that when the Chanka attacked Cusco, stones rose up as soldiers and saved it. The young prince Pachacuti set them up in shrines around the city.",
                    site: &[Capital],
                    deeds: &[Fortify(0), Repel(2)],
                },
                Mission {
                    name: "Vilcabamba",
                    history: "After losing Cusco, Inca rulers held out at Vilcabamba until 1572. Titu Cusi dictated his own account of the conquest there. When the Spaniards came, the people burned the city and left it smouldering.",
                    site: &[Distant(6)],
                    deeds: &[Fortify(1), Build(University)],
                },
                Mission {
                    name: "Micaela’s letter",
                    history: "In 1780 Micaela Bastidas, raising men for her husband Túpac Amaru’s rebellion, wrote that food was short, soldiers were deserting and he must march on Cusco. He delayed, and in 1781 both were executed.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Muster {
                            class: Melee,
                            units: 4,
                        },
                        Raid(3),
                    ],
                },
                Mission {
                    name: "The forbidden tongue",
                    history: "Quechua was the common language of the Inca state. After the rebellion of 1781 Spanish officials banned it. People went on speaking it, and in 1975 Peru made it an official language.",
                    site: &[Provincial, Small(10)],
                    deeds: &[Reach(16), Peace(20)],
                },
            ],
        },
    ],
};
