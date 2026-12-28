## 2026-12-28: Compare one German grey at a time on the same grass (#3616)

- **What went wrong.** We put four German greys beside one unmet empire in each row and
  asked a blinded reviewer to pick the unmet empire. The reviewer guessed that the darkest
  grey meant unmet. That made the darkest German candidate look especially hard to recognise.
- **What we tried again.** In the [second 3D trial](https://github.com/samcorcos/legatum/issues/3616#issuecomment-8164062956)
  we swapped ownership on the same tiles in the running web game. Each row showed a labelled
  open reference and five shuffled interiors, one each for open land, an unmet empire,
  Germany, Switzerland and the Mongols. A fresh AI reviewer knew that unmet grey was lighter
  than German steel. It did not know which German shade it saw. We counted a row as correct
  when it identified open, unmet and German land together. Each site had 16 rows per shade
  across two window sizes, two zooms and four vision conditions. These repeated comparisons
  cannot tell us how well players recognise ownership without a key.

  | German border | First visible grass site | Second visible grass site |
  | --- | ---: | ---: |
  | Current `#727272` | 15 | 16 |
  | `#656565` | 15 | 16 |
  | `#6c727f` | 15 | 16 |
  | `#647077` | 16 | 14 |

- **What we kept.** No shade improved both sites, so Germany keeps its current grey.
  With the darkest option, the reviewer also missed Switzerland in three of 40 simulated
  protan rows across all terrain and fog conditions. It missed none with the current grey.
