# Stopping simulations at turn 100 gives wrong verdicts

Date: 2026-12-22
Issue: #2553.

- **Question:** can a benchmark stop at turn 100 and predict the winner, instead of playing to the end? In two six-player Hard games, the first 100 turns took 16% of the CPU time (turn 150: 47%, turn 200: 73%), so it would be about 6x cheaper.
- **Answer: no.** Keep playing benchmark games to the end.
- **Data:** 2,048 finished six-player Hard games from one hosted run (`ai-bench.yml` run 51032753080): 1,024 seeds, each played by a baseline and by a candidate that only changes how Bombers treat Air Defence. The prediction used each empire's victory points, cities, population, Science, technologies and army strength, fitted on three quarters of the seeds and tested on the rest.

| Stop at turn | Predicted winner is right (chance: 17%) | Typical error in a people's win rate (root mean square) |
| ---: | ---: | ---: |
| 100 | 42% | 2.9 points |
| 150 | 49% | 3.4 points |
| 200 | 59% | 2.7 points |

- **It misjudges peoples.** Real win rates run from 10.4% (Mongols) to 20.0% (Byzantium), with a standard deviation of about 2.0 points once sampling noise is removed. That is less than the prediction's own typical error. At turn 100 it gives Sparta 9.4% (really 16.2%) and Egypt 22.9% (really 17.7%). More games don't fix this, because the error is a bias.
- **It can't see late changes.** At turn 100 the recorded numbers of baseline and candidate were identical in all 1,024 pairs, and at turn 200 in 1,021. Yet 177 of the 1,024 games ended with a different winner.
- **Not tested:** an AI change that acts early. This run had none, so it can't show whether a turn-100 score would rank such changes correctly.
- **Idea, not measured:** a paired run plays the same opening twice. Playing the shared turns once and splitting where the two versions first differ would save time without predicting anything.
