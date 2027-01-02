//! Real provinces of each people, in the order an empire uses them. None is also a city's name in
//! `rules::city_names`. Sources: `docs/design/province-names.md`.
use crate::types::Faction;

pub fn names(faction: Faction) -> &'static [&'static str] {
    match faction {
        Faction::Rome => &[
            "Gallia Narbonensis",
            "Britannia",
            "Hispania Tarraconensis",
            "Dacia",
            "Bithynia and Pontus",
            "Lusitania",
            "Pannonia",
            "Noricum",
        ],
        Faction::Mongols => &[
            "Golden Horde",
            "Ilkhanate",
            "Chagatai Khanate",
            "White Horde",
            "Blue Horde",
            "Nogai Horde",
            "Great Horde",
            "Crimean Khanate",
        ],
        Faction::Byzantium => &[
            "Anatolic Theme",
            "Armeniac Theme",
            "Opsikion",
            "Thracesian Theme",
            "Cibyrrhaeot Theme",
            "Bucellarian Theme",
            "Cappadocia",
            "Paphlagonia",
        ],
        Faction::Athens => &[
            "Ionian District",
            "Hellespontine District",
            "Thracian District",
            "Carian District",
            "Insular District",
            "Actaean District",
            "Pontic District",
        ],
        Faction::Sparta => &[
            "Laconia",
            "Messenia",
            "Cynuria",
            "Sciritis",
            "Thyreatis",
            "Aegytis",
            "Dentheliatis",
            "Belminatis",
        ],
        Faction::India => &[
            "Bengal", "Gujarat", "Malwa", "Awadh", "Bihar", "Berar", "Khandesh", "Orissa",
        ],
        Faction::Germany => &[
            "Bavarian Circle",
            "Swabian Circle",
            "Franconian Circle",
            "Upper Saxon Circle",
            "Lower Saxon Circle",
            "Upper Rhenish Circle",
            "Electoral Rhenish Circle",
            "Lower Rhenish–Westphalian Circle",
        ],
        Faction::Switzerland => &[
            "Valais", "Ticino", "Vaud", "Grisons", "Uri", "Aargau", "Thurgau", "Jura",
        ],
        Faction::Russia => &[
            "Siberia",
            "Kiev",
            "Livonia",
            "Bessarabia",
            "Taurida",
            "Podolia",
            "Azov",
            "Ingermanland",
        ],
        Faction::Celts => &[
            "Arverni",
            "Aedui",
            "Helvetii",
            "Brigantes",
            "Iceni",
            "Boii",
            "Sequani",
            "Senones",
        ],
        Faction::Egypt => &[
            "Oryx Nome",
            "Hare Nome",
            "White Walls Nome",
            "Crocodile Nome",
            "Viper Mountain Nome",
            "Black Bull Nome",
            "Two Falcons Nome",
            "Land of the Bow Nome",
        ],
        Faction::Inca => &[
            "Chimú", "Chincha", "Huanca", "Lupaca", "Huaylas", "Pacajes", "Collagua", "Rucana",
        ],
        Faction::Aztecs => &[
            "Cihuatlan",
            "Tlatlauhquitepec",
            "Yoaltepec",
            "Oxitipan",
            "Quiauhteopan",
            "Tlapacoyan",
            "Cuahuacan",
            "Axocopan",
        ],
        Faction::Mali => &[
            "Bambuk", "Buré", "Manden", "Tekrur", "Macina", "Kaarta", "Galam", "Wagadou",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn no_name_repeats_or_is_a_city() {
        let mut seen = BTreeSet::new();
        for f in Faction::ALL {
            assert!(!names(f).is_empty());
            for n in names(f) {
                assert!(seen.insert(*n), "{n} twice");
            }
        }
        for f in Faction::ALL {
            for city in crate::rules::cities::city_names(f) {
                assert!(!seen.contains(city), "{city} is a city");
            }
        }
    }
}
