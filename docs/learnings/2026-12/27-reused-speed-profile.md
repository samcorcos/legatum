# Hosted simulations: reuse a speed profile instead of training one per build

A speed profile (PGO) was left out of `ai-bench.yml` in #3215 because training one for each candidate builds the simulator twice. Training once per simulator commit on `master` and reusing it costs the candidate build nothing: 4m02s with or without it.

Six `ubuntu-24.04-arm` runners, 16 six-player Hard games each, twice, in alternating order. Every setup gave identical games. Change in summed game time (each game's elapsed time, four at once) against ThinLTO alone:

| Setup | Game time | Build |
| --- | ---: | ---: |
| ThinLTO + profile of the same commit | -9.6% to -12.0% | 4m02s |
| Profile 5 hours old (about 8 simulator commits) | -5.6% to -8.7% | same |
| Profile 19 hours old (about 14) | -4.1% to -8.5% | same |
| Profile 3 days old (about 70) | -2.5% to -6.6% | same |
| Fat LTO, 1 codegen unit | -6.4% to -8.8% | 10m33s |
| Fat LTO + profile of the same commit | -11.4% to -14.7% | 7m11s, and 14 minutes to train |
| mimalloc without purging, or with large pages | -2.4% to +0.9% (noise) | same |

- **A profile fades in hours, not weeks.** Only 5 to 7% of our function names changed over 5 to 19 hours. Most of the loss is hot functions whose bodies changed, because the compiler drops a function's profile when its shape differs. So each build looks up the profile of the `master` commit it branched from.
- **Train with the same LTO, codegen units and target CPU as the build.** Cargo puts the build profile into every symbol name, so a profile trained with other settings matches nothing, without an error.
- **Turn it off to compare two engines' speed** (`use_profile=false`, with `skip_baseline_cache=true`): it favours the side it was trained on.
- **Name a cached build by the profile it really got.** Keyed on the setting alone, a build made before its profile existed would stay cached and slow.
- Shards already keep their four threads 93 to 98% busy, so better scheduling has little left to give.
