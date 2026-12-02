# Wonder historical reading

The shared reading in `app/src/wonderHistory.ts` is historical context, not a second
table of gameplay effects. The reveal and Guide use the same entries. Films remain
artistic reconstructions; the text does not authenticate a generated building or
claim its architecture is precisely known.

## Coverage and identifiers

The nine-wonder roster landed in #661. Its `GreatLibrary` key still identifies the
Library of Alexandria, so its existing film and history are reused unchanged.
The other eight subjects use their own matching history and film IDs. Retired
history keys return no reading; immutable old films remain available for older
builds. In particular, Royal Arsenal means Woolwich and is never a Venice alias.
The core's archived-data serde aliases do not authorize substituting historical
subjects in the UI. Unknown identifiers have no unrelated era substitute.

## Research record — November 29, 2026 (including retired subjects)

ChatGPT (OpenAI) checked the linked pages while preparing the original summaries:

- **Pyramids:** Egypt's Ministry of Tourism and Antiquities, *The Great Pyramid*:
  royal tomb, limestone transport and casing, chambers, and uncertain building methods.
- **Alexandria:** UCL's *The Library of Alexandria — limits of knowledge*:
  Ptolemaic library/Mouseion relationship and the limits of surviving evidence.
- **Hagia Sophia:** UNESCO's *Historic Areas of Istanbul*:
  architects, 532–537 construction, and influence on later churches and mosques.
- **Grand Bazaar:** Türkiye's Ministry of Culture and Tourism:
  successive construction, covered trading spaces, inns, fires and restoration.
- **Woolwich:** Visit Greenwich's *Royal Arsenal* history:
  manufacture, inspection, storage and growth during wartime.
- **Eiffel Tower:** the monument operator's construction history:
  design contributors, prefabricated iron parts and the 1889 exhibition.
- **ITER:** ITER's FAQ and *Turning neutrons into electricity*:
  research purpose and the explicit distinction from electricity generation.
- **Marib and Grand Canal:** the respective UNESCO World Heritage descriptions:
  irrigation/agriculture and transport/administration, without unsupported first-ever claims.
- **Venetian Arsenal:** City of Venice's history:
  specialised workshops and successive expansion. It explicitly disputes a precise
  1104 founding date; the reading does not repeat that date or an assembly-line invention claim.
- **Suez:** Suez Canal Authority's history for construction/opening and nationalisation;
  Oxford University Press's indexed abstract, *Of Machines and Men: Mechanization
  and Migrant Labor on the Suez Canal, 1859–64*, for forced labour and mechanisation.
  The full Oxford chapter was not accessible; no claim of reading it is made.
- **Highland Park:** Library of Congress's moving assembly-line history and The Henry
  Ford's workforce collection for output, affordability and difficult repetitive work.
- **Bletchley:** the Bletchley Park museum's *The women of Bletchley Park*, published
  on Google Arts & Culture, for the distributed work and women's roles. The National
  Archives link in #499 returned 403, so it is not claimed as a directly read source.
- **Kennedy:** NASA's Kennedy history for establishment, assembly/test infrastructure
  and its role within Apollo, without assigning the whole programme to one site.
- **Fab 18:** TSMC's indexed December 29, 2022 production announcement and accessible
  3nm technology page. The press-release page timed out on direct open; the indexed
  announcement supported the dated milestone. It is a company primary source, not
  independent confirmation of its marketing comparisons. The reading identifies
  the comparison as TSMC's process and avoids literal transistor-size claims.

Sources are linked beside each entry in the content file. The summaries are original
paraphrases, not source quotations. They avoid fixed historical interpretations
where evidence is uncertain and separate productive achievement from moral praise.
This research is same-family author work, not an independent specialist verdict.
