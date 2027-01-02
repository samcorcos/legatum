## 2027-01-01: Measure graphics timeouts on the machines that saw them (#4925)

On 2027-01-01, all four Mac map jobs for #5241 lost the graphics device. To separate the city models and plans from the ground shader, we ran the same two tests on [one Mac](https://github.com/samcorcos/legatum/actions/runs/53203130011) and [a second Mac](https://github.com/samcorcos/legatum/actions/runs/53203138835). We recorded the longest graphics batch in each round and compared the median with the base commit `4c64601df8` on each Mac.

| Version | First Mac | Second Mac | Rounds losing the device across both Macs |
| --- | ---: | ---: | ---: |
| Base | 5.3 s | 4.4 s | 1 of 10 |
| Models and plans only | 0.90× base | 1.07× base | 0 of 10 |
| Original change | 1.01× base | 1.08× base | 0 of 10 |
| Reuse the yard sample for the forum | 1.09× base | 1.03× base | 1 of 10 |

Reusing the yard sample stayed below the 25% increase set as the limit in #4925 and lost the device as often as the base. The original failures did not recur on the original change. The longest batch in a round ranged from 3.3 to 6.8 seconds and other tests had also failed in CI. These measurements cannot explain the failures or establish that sharing the sample fixes them.
