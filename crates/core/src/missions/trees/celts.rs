//! Research and sources: `docs/design/missions/celts.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The edge of the map",
    ambition: "You can burn any city you take. What will you build that is worth staying for?",
    branches: [
        Branch {
            name: "No masters",
            missions: [
                Mission {
                    name: "Woe to the vanquished",
                    history: "Gauls captured Rome around 387 BC. Livy says that when the Romans complained of false weights for their ransom of gold, the chief Brennus threw his sword onto the scale. The scene may be legend.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Conquer(1),
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                    ],
                },
                Mission {
                    name: "The Pennal letter",
                    history: "In 1406 Owain Glyndŵr, leading a revolt against England, wrote to the king of France for help. He planned a Welsh church of its own and two universities. The revolt failed.",
                    site: &[Frontier(5)],
                    deeds: &[Friends(1), Build(University), Raid(2)],
                },
                Mission {
                    name: "Rebecca’s daughters",
                    history: "From 1839 to 1843 farmers in west Wales destroyed the tollgates that taxed their roads. Many of the men dressed as women and were called Rebecca’s daughters. Nobody knows for certain why they chose the name.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Raid(2)],
                },
                Mission {
                    name: "The work-in",
                    history: "When the Upper Clyde shipyards went bust in 1971, the workers refused to strike or leave. They kept building ships. Shop steward Jimmy Reid told them there would be no bevvying, meaning no drinking.",
                    site: &[Provincial],
                    deeds: &[Build(Factory), Work(Gold, 12)],
                },
            ],
        },
        Branch {
            name: "Under the hills",
            missions: [
                Mission {
                    name: "Tin at low tide",
                    history: "Diodorus says Britons took tin by wagon to an island called Ictis when the tide went out. Merchants shipped it to Gaul and carried it on overland. Nobody is sure which island he meant.",
                    site: &[Provincial, Highland],
                    deeds: &[Improve(Mine, 2), Treasury(200)],
                },
                Mission {
                    name: "The tinners’ parliament",
                    history: "Cornish tin miners had their own courts and parliament. After Cornwall rebelled in 1497, Henry VII made the miners pay £1,000 for a pardon. It promised no new mining law without their consent.",
                    site: &[Provincial, Highland],
                    deeds: &[Build(Bank), Treasury(700)],
                },
                Mission {
                    name: "The quarrymen’s college",
                    history: "Slate quarrymen in north Wales gave more than £1,200 to found a college at Bangor. It opened in 1884 in an old coaching inn with 58 students. Some 3,000 quarrymen joined the procession.",
                    site: &[Provincial, Highland],
                    deeds: &[Improve(Mine, 3), Build(University)],
                },
                Mission {
                    name: "Electric Mountain",
                    history: "The slate quarry at Dinorwig closed in 1969. Engineers then dug sixteen kilometres of tunnels and hid a power station inside the mountain. It can answer the surge when a nation puts its kettles on.",
                    site: &[Provincial, Highland],
                    deeds: &[Build(ResearchLab), Link(3)],
                },
            ],
        },
        Branch {
            name: "The word kept",
            missions: [
                Mission {
                    name: "Little Britain",
                    history: "Breton did not grow from the language of ancient Gaul. Settlers from Britain carried it across the sea in the early Middle Ages. Its closest relative is Cornish.",
                    site: &[Distant(4)],
                    deeds: &[Found(1), Grow(2)],
                },
                Mission {
                    name: "The friars’ typeface",
                    history: "Irish friars driven abroad settled at Louvain. In 1611 they had type made to print a catechism in Irish. Its letters may copy the handwriting of the friar who wrote the book.",
                    site: &[Distant(5)],
                    deeds: &[Friends(2), Work(Science, 10)],
                },
                Mission {
                    name: "Wales in Patagonia",
                    history: "In 1865, 153 settlers sailed to Patagonia to build a Welsh colony. They found little food or water. Tehuelche people, who already lived there, taught them to hunt and traded meat for bread.",
                    site: &[Distant(8), Small(6)],
                    deeds: &[Improve(Farm, 2), Grow(5)],
                },
                Mission {
                    name: "Not extinct after all",
                    history: "By about 1800 Cornish was no longer a community’s everyday language. A handbook published in 1904 helped start its revival. In 2010 UNESCO agreed that calling it extinct was no longer accurate.",
                    site: &[Provincial, Small(8)],
                    deeds: &[Peace(20), Grow(5)],
                },
            ],
        },
    ],
};
