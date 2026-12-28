# Haiku answers typed questions better when it starts with the rule (2026-12-28)

Found on the first runs of the question set in `infra/ask` against the real model.

- **"Yes" comes before the reasoning.** Asked "is horse good against spears", Haiku at low effort often opened with "Yes"
  and then gave the rule that says no. Telling it to open with the word that agrees with the rule made this worse: wrong
  in three runs of three. Telling it to start with the rule fixed it, three of three.
- **It uses the game's facts without citing them.** It quoted "+14" from the Gold fact but listed only Guide sections as
  sources, so the number check refused a good answer. The facts are few and all about this game, so their numbers now
  count in any answer; a Guide number still needs its section cited.
- A pattern of `/./` in the question set hid the wrong horse answer. Read the answers by hand, then write a pattern that
  the wrong one fails.
