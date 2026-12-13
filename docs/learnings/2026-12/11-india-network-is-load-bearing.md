# India's local network carries the faction

Date: 2026-12-11. Rules 137, master `f2159701`.

**Finding.** Setting India's local network (+7% Food and Production per other Indian city within 5 hexes, `data::INDIA_NETWORK_PERCENT_PER_CITY`) to 0% while keeping +1 Food per city, cities 3 hexes apart, the Revenue Office and corruption dropped India from 14.1% to 2.9% per seat (last of 13; the Inca were next at 8.1%).

**Method.** Two paired `ai-bench.yml` runs, eight-player Hard `--all-factions`, 16 x 104 games each, seeds 91001..92664 and 93001..94664 (runs 48851408249, 48851412952): 3,328 games per arm, 0 panics. Both halves agreed (13.7% to 2.8%, 14.6% to 2.9%; McNemar p < 0.001). Baseline best to worst was Russia 18.0% to Inca 6.7% (2.7x); without the network it would have been 6.6x.

**Why.** Dense founding only pays because each neighbour adds 7%: a city with 4 to 5 neighbours gets +28 to 35% Food and Production. Without it, a tight cluster is small cities that still pay corruption. Treat the network and the 3-hex spacing as one strength; trim the percentage (not tested) rather than remove it if India ever needs a nerf.

**Gotcha.** `ai-bench.yml` checks out `baseline_ref` with git; a short SHA fails the checkout. Pass the full 40-character SHA.
