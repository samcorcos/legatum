# Why a technology or resource belongs in Legatum

Sam asked on 2027-01-01 for the history behind our choices to be available the next time we reconsider them ([#4945](https://github.com/samcorcos/legatum/issues/4945)). These examples explain the [Arc of history](arc-of-history.md) and support the longer Guide readings. They change no rules.

## Reviewing the tree

Start with the change in people's lives. Work back to the knowledge, tools, energy and materials that made it possible. For each proposal, add a short note to the existing decision record for the change.

- **Evidence.** Where and when did people first use it? When did use spread enough to change costs, trade, work or warfare? Cite evidence for both. Say which region a date describes.
- **Shortage.** What actually limited supply there? Distinguish rare ore from the ability to refine, transport or replace it. Who could keep going when the supply failed, and how?
- **Choice.** Which decision would a player lose if we removed this resource or combined this technology with another? Check the [economy principles](principles-of-economy.md). A material can be essential in a workshop yet add no separate decision on the map.
- **Timing.** Compare resource visibility, first useful building, widespread demand and an affordable substitute separately. Check prerequisites and the measured median year in normal AI games against the historical event each is meant to represent. Record the measurement and rules version. An early reveal alone says little about the date of mass use.
- **Alternatives.** Name the strongest omission and the weakest existing technology. Compare their reach across the same activities. Record what the chosen rule compresses, what was rejected, who decided and what evidence would change the choice. If the original reason is unknown, say so.

Keep current unlocks and costs in the engine. Link to the dated decision for the reason. Distinguish an author's interpretation from a maintainer decision. Replace an outdated assumption in the Guide when the rule changes.

## Coal and steam

[Roman sites in England and Wales](https://www.cambridge.org/core/journals/britannia/article/abs/provenance-of-coals-from-roman-sites-in-england-and-wales/F99A11A465B51B13EDC76BD26C11C1CB) show coal associated with metalworking and underfloor heating. That establishes early use. The [evidence on iron furnaces and pumps](resource-history-sources.md) gives two later turning points, coke smelting at Coalbrookdale in 1709 and a mine pump near Dudley in 1712. [British coal consumption](https://ourworldindata.org/london-air-pollution) grew eightfold from 1820 to 1900, helped by rail and water transport. Those figures describe Britain alone.

The [Science Museum](https://blog.sciencemuseum.org.uk/james-watt-high-street-fashion/) explains why Newcomen's engine needed cheap fuel, its efficiency below one per cent, Watt's improvement and Boulton and Watt's payments tied to fuel use. A mine had both a drainage problem and fuel on hand. Lower fuel costs made other uses practical.

In the game, seeing coal early lets a player choose where to settle before the demand for steam. That is a consequence of the order in [resource reveals](../../crates/core/src/resources.rs) and [prerequisites](../../crates/core/src/eras.rs). The exact reveal is under discussion in [#4768](https://github.com/samcorcos/legatum/issues/4768). The Arc records why a single fuel stands in for charcoal and coal. The [mine decision](decisions/2026-12/28-industry-composable-material-chains.md) explains why steam increases output from existing mines instead of adding deposits to the map.

## Niter and the cost of substitution

The [Science History Institute](https://www.sciencehistory.org/stories/magazine/dirty-business/) identifies Chilean saltpetre as mainly sodium nitrate and describes Britain's blockade and the German response. The [International Encyclopedia of the First World War](https://encyclopedia.1914-1918-online.net/wp-content/uploads/2023/01/ams/958561/pdf/1914-1918-Online-nitrate-2014-10-08.pdf#page=2) explains the conversion of ammonia to nitric acid. The [Oppau works](resource-history-sources.md) began production in 1913. The war made the ability to replace imports urgent.

Legatum groups several nitrogen sources as Niter. A Haber–Bosch plant produces ammonia in the real world. Its game output represents an alternative supply for farms and munitions. [Sam chose to make fertilizer compete for Niter](decisions/2026-12/26-niter-fertilizer.md). The Arc explains why the plant appears at Mass Mobilisation. A new mineral would need a further choice beyond this competition.

## Silicon and semiconductors

The [transistor of 1947](technology-history-sources.md) used germanium. The [1954 silicon devices and later integrated circuits](resource-history-sources.md) are separate milestones. The [US Geological Survey](https://pubs.usgs.gov/periodicals/mcs2025/mcs2025-quartz.pdf) describes the high-purity quartz used in crucibles. The [Semiconductor Industry Association](https://www.semiconductors.org/wp-content/uploads/2024/08/SIA-Comments-on-ANPRM-Sec.-5949-FINAL.pdf#page=3) describes refining silica, growing a crystal from a seed and slicing wafers. The deposit represents a scarce manufacturing input even though the element itself is abundant.

The Computer History Museum explains [switching and integrated circuits](https://www.computerhistory.org/siliconengine/glossary/) and [Sharp's four-chip calculator in 1969](https://www.computerhistory.org/siliconengine/first-commercial-mos-ic-introduced/). [MIT's Apollo report](https://archive.computerhistory.org/resources/access/text/2019/01/102649288-05-01-acc.pdf#page=24) dates its evaluation of integrated circuits to late 1961. Spacecraft and calculators illustrate the reach of the technology. The 1947 date in the game calendar marks the transistor demonstration, well before those applications. Use the later evidence too when judging the timing of chip production.

[Sam's decision on Microchips](decisions/2026-12/28-microchips-direction.md) separates the industrial capability from Jet Engines so that a single research choice does not hand the player both the resource and the aircraft. Semiconductors also covers computing. A separate Computers technology was rejected because the proposed Science bonus would have had too little time to pay off. That is a judgment about game length. Revisit it if the length or available uses change.
