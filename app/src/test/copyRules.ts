// The copy lint's rules, in one data file so the list grows in one place (user, 2026-10-17: "'per complete
// pair' is not normal language... is there a rule or something we can add to make sure we use normal
// language"). The style guide these rules enforce is "Game text: plain language" in
// .claude/skills/legatum-ui/SKILL.md. The detector is `copyIssuesIn` in ./textArtifacts.ts; the tests are
// ui/textArtifacts.test.tsx (every string the game prints from data, rendered) and ui/copySource.test.ts
// (string literals in the app and in crates/core that reach the player).
//
// To add a rule: append a row. `pattern` runs on one rendered text block. `source: true` also runs it over
// string literals in the source files, so only mark phrases that never appear in code identifiers.

export interface CopyRule {
  pattern: RegExp;
  /** Why it is banned, in one line. */
  reason: string;
  /** What to write instead. */
  instead: string;
  /** Also scan string literals in app and core source (only for multi-word phrases code never contains). */
  source?: boolean;
}

/** Mechanics-speak and code terms: describe what the player gets, not the integer maths behind it. */
export const BANNED: CopyRule[] = [
  { pattern: /\bcounterattack was split\b/i, reason: 'says how the damage is worked out, not who took it (plain-language review of PR 2378, 2026-12-22)', instead: '"The attackers shared its counterattack: −4 each"', source: true },
  { pattern: /Lose \+/, reason: 'a loss with a plus sign reads both ways (plain-language review of PR 2359, 2026-12-21)', instead: '"Technologies others know stop getting cheaper: 2 technologies cost 40 more Science"', source: true },
  { pattern: /\bowned (?:tile )?improvements\b/i, reason: 'owned is filler: whose they are is "your" (plain-language review of PR 2359, 2026-12-21)', instead: '"all your tile improvements"', source: true },
  { pattern: /\bprotected turns\b/i, reason: 'jargon: say what leaving costs and for how long (plain-language review of PR 2349, 2026-12-21)', instead: '"Leaving costs 80 Gold in the Alliance\'s first 10 turns."', source: true },
  { pattern: /\bCall to arms from\b/, reason: 'a label, not a sentence: say who asks what (plain-language review of PR 2349, 2026-12-21)', instead: '"Sparta calls you to war"', source: true },
  { pattern: /\bnative (?:game )?screens\b|\bweb view\b/i, reason: 'how the app is built is not the player\'s business (plain-language review of PR 2328, 2026-12-21)', instead: '"New game screens", "classic screens"' },
  { pattern: /\bunchoose\b/i, reason: 'not a word (plain-language review of PR 2151, 2026-12-17)', instead: '"Remove", "2 chosen. Remove one first"', source: true },
  { pattern: /\b(?:Switzerland|Germany|Egypt|Greece|Rome|India|Japan|China|Russia|England|France|Spain|Persia|Celts|Mongols|Sparta|Byzantium|Inca|Aztecs|Carthage|Mali) city\b/, reason: 'a country name is not an adjective (city review, 2026-12-17, issue 2138)', instead: '"a Swiss city"', source: true },
  { pattern: /\bNo eligible\b/, reason: 'eligible is form language (plain-language review, 2026-12-17, issue 2138)', instead: '"No land tile of yours within 3 tiles can hold it."', source: true },
  { pattern: /\bmelee infantry\b/i, reason: 'Sparta\'s heal covers every melee unit, Hoplites and later ones alike; "infantry" is a narrower word (plain-language review of #2113, 2026-12-16)', instead: '"melee units"', source: true },
  { pattern: /\bcity walls\b/i, reason: 'Walls is a building; what a rival city shoots with is its city fire (plain-language review of #2116, 2026-12-16)', instead: '"Roman city fire"', source: true },
  { pattern: /\bcards? ready\b/i, reason: 'say the VP you can score, not a count of cards (Russia playtest, 2026-12-16, issue 2107)', instead: '"+2 VP available"' },
  { pattern: /\bpoints? ready\b/i, reason: 'say the VP you can score in one form everywhere (plain-language review, issue 2107)', instead: '"+1 VP available"' },
  { pattern: /\bHow to play\b/, reason: 'the rulebook is named How to Play; one thing, one name (plain-language review, 2026-12-16)', instead: '"How to Play"', source: true },
  { pattern: /\bTo buy, [a-z]/, reason: 'a short refusal spliced into a sentence by lower-casing it reads as nonsense ("To buy, cannot be bought"; plain-language review, 2026-12-16)', instead: 'the short refusal on its own, or "You need 12 more Gold to buy it."', source: true },
  { pattern: /Waiting: room for/, reason: 'not a sentence and names no action (plain-language review, 2026-12-16)', instead: '"Waiting: needs room nearby"', source: true },
  { pattern: /\bupgrade chains?\b/i, reason: 'jargon (plain-language review, 2026-12-16)', instead: '"upgrades"', source: true },
  { pattern: /\bbarbarians destroy\b/i, reason: 'a city barbarians break into is burned; one result, one name (UI review, 2026-12-05)', instead: '"barbarians burn it"', source: true },
  { pattern: /\bnever assault\b/i, reason: 'false since rules 99: raiders attack cities without Walls (plain-language review, 2026-12-05)', instead: '"A city without Walls can be burned, or looted if it is a capital"', source: true },
  { pattern: /\bcivic buildings?\b/i, reason: 'the sheets and Guide say non-military buildings; one thing, one name (plain-language review, 2026-12-08)', instead: '"non-military buildings"', source: true },
  { pattern: /\bXP\b/, reason: 'gamer abbreviation; the game says experience (2026-12-04)', instead: '"experience" ("12/30 Experience" in a stat)', source: true },
  { pattern: /\bmovement points?\b|\bmove cost\b/i, reason: 'the game counts moves (2026-12-04)', instead: '"moves", "costs 2 moves"', source: true },
  { pattern: /\bspawn tiles?\b/i, reason: 'engine word: players never see units "spawn" (plain-language review, 2026-12-04)', instead: '"No room for the new unit"', source: true },
  { pattern: /\b(?:no|without|takes? no) retaliation\b/i, reason: 'gamer jargon a new player does not know (plain-language review, 2026-12-04)', instead: '"the target can\'t hit back"', source: true },
  { pattern: /\bcan't hit back and do\b/i, reason: 'wrong subject: the targets do not deal the damage (UI review, 2026-12-04)', instead: 'two sentences, the attacker as subject', source: true },
  { pattern: /\bresolve turn\b|\bresolves after\b/i, reason: 'engine-speak (plain-language review, 2026-12-04)', instead: '"end the turn" / "happens after"', source: true },
  { pattern: /\bmeeting engagement\b/i, reason: 'military jargon (plain-language review, 2026-12-04)', instead: '"Both units were moving and met head-on"', source: true },
  { pattern: /\bat this boundary\b|\boutstanding proposal\b|\bthis pair\b/i, reason: 'engine-speak for offers (plain-language review, 2026-12-04)', instead: '"You already have an open offer with them"', source: true },
  { pattern: /\badjacent\b/i, reason: 'formal word; players say "next to" (plain-language review, 2026-12-04)', instead: '"next to"' },
  { pattern: /\bresolves turn\b|\bturn resolves\b|\bturn\u2019s resolution\b|\bresolve this turn\b/i, reason: 'engine-speak for the end of a turn (plain-language review, 2026-12-04)', instead: '"takes effect turn 12" / "when you end the turn"', source: true },
  { pattern: /\bShift\+click (?:to research|researches)\b[^.]*\bfirst\b/i, reason: 'false: Shift+click adds to the end of the research queue, like a click (plain-language review, 2026-12-04)', instead: '"Research now" moves a queued technology first', source: true },
  { pattern: /\blit tiles?\b/i, reason: 'idiom: the map marks the tiles a pick can use by highlighting them (plain-language review, 2026-12-01)', instead: '"highlighted tile"', source: true },
  { pattern: /\bjoin the new game\b/i, reason: 'a hosted save carries on from its saved turn; it is not a new game (plain-language review, 2026-11-27)', instead: '"host this save online, then others join it"', source: true },
  { pattern: /\bpayer is short\b|\bis short of Gold\b/i, reason: 'vague: short of what, and when (plain-language review of deals, 2026-11-25)', instead: '"If the payer cannot pay then, the offer ends."', source: true },
  { pattern: /\bwar duties\b/i, reason: 'jargon (plain-language review of deals, 2026-11-25)', instead: 'say what the treaty does, or leave it out', source: true },
  { pattern: /\bEarliest activation\b/i, reason: 'mechanics-speak (UI review of deals, 2026-11-25)', instead: '"If they accept, it can start on turn 14."', source: true },
  { pattern: /\bfoot soldiers?\b/i, reason: 'the class is the Melee line (plain-language review, 2026-11-25)', instead: '"melee units"', source: true },
  { pattern: /\bspare Food\b/i, reason: 'glossary: the Food beyond what a city eats is surplus Food (plain-language review, 2026-11-23)', instead: '"surplus Food"', source: true },
  { pattern: /\brace sidebar\b/i, reason: 'the panel is called the Victory race (master, 2026-11-22)', instead: '"Victory race"', source: true },
  { pattern: /\bresolve[sd]? when the turn ends\b/i, reason: 'code-speak (plain-language review, 2026-11-22)', instead: '"it happens when the turn ends"', source: true },
  { pattern: /\b(?:Gold|Science|Food|Production) (?:and (?:Gold|Science|Food|Production) )?go(?:es)? on\b/i, reason: 'vague (plain-language review, 2026-11-22)', instead: '"Gold and Science still come in."', source: true },
  { pattern: /\bmelee veteran of level\b/i, reason: 'wordy (plain-language review, 2026-11-22)', instead: '"a level 3 melee veteran"', source: true },
  { pattern: /\bqualif(?:y|ies|ied|ying)\b/i, reason: 'rulebook jargon (plain-language review, 2026-11-22: "a site qualifies")', instead: '"A site counts if it is within 2 tiles of a rival\'s land."', source: true },
  { pattern: /\bAIs\b/, reason: 'say AI empires in player text (UI review, 2026-11-22)', instead: '"AI empires"', source: true },
  { pattern: /\bNearest you know\b/i, reason: 'reads oddly (plain-language review, 2026-11-22)', instead: '"Nearest known: Sarai (Mongols), 5 tiles from your city Ajmer."', source: true },
  { pattern: /\bPeace (?:ends|would end|ended) (?:all|every) (?:wars?|conflicts?)\b/i, reason: 'Peace ends only the war between its two named teams', instead: 'name that war and any wars that continue', source: true },
  { pattern: /\bPeace (?:covers|includes|binds) (?:their |your )?allies\b/i, reason: 'Alliances stay, but allies are not included in a Peace', instead: 'Peace is between the two named teams', source: true },
  { pattern: /\bIndustry project/i, reason: 'every empire has projects since 2026-11-22; the items are the Gold project and the Science project', instead: 'Gold project / Science project', source: true },
  { pattern: /\bWar Shrine\b/i, reason: 'Sparta’s building is called the Agoge', instead: 'Agoge', source: true },
  { pattern: /\bin this family\b/i, reason: 'building refusal does not name what stands', instead: 'name the standing building or upgrade', source: true },
  { pattern: /\bNutrient Synthesis\b/i, reason: 'removed technology', instead: 'describe the growth cost without it', source: true },
  { pattern: /\baxial\b/i, reason: 'internal map coordinate term', instead: 'describe the player-visible tile rule', source: true },
  { pattern: /takes effect a turn later/i, reason: 'a surprise war at Peace starts before attacks in the same turn', instead: 'can declare War and attack in the same turn', source: true },
  { pattern: /doubles the experience/i, reason: 'a kill doubles only the enemy-strength term of fight XP', instead: 'a kill earns extra experience', source: true },
  { pattern: /Keshigs? (?:becomes? a |(?:can )?upgrades? to (?:a )?)(?:Cataphract|Knight)/i, reason: 'the Keshig replaces the Knight', instead: 'upgrades to a Cuirassier', source: true },
  { pattern: /only this era.s technologies can be researched/i, reason: 'technologies follow direct prerequisites and the rolling two-era foundation, not a strict era gate', instead: 'Finish all N to enter the next era', source: true },
  { pattern: /\bmake units desert\b|\bwithout battle\b|\brestless\b/i, reason: 'Sparta’s desertion rule was removed on 2026-11-07', instead: 'name the +50% non-military cost as Sparta’s only drawback', source: true },
  { pattern: /\bvalid JSON\b/i, reason: 'a parser detail in a load failure (UI review, 2026-11-10)', instead: 'This file is not a Legatum save. Nothing was changed; choose another file or start a new game.' },
  { pattern: /^Error: /, reason: 'a stringified exception shown as player text (UI review, 2026-11-10)', instead: 'run the failure through loadErrorMessage' },
  { pattern: /\bunknown owner\b|\boff the map\b/i, reason: 'engine validation detail in a load failure (UI review, 2026-11-10)', instead: 'This save file is damaged and can\'t be loaded. Your save file is kept; ...' },
  { pattern: /\bat the defen[cs]e ratio\b|\bscaled by the ratio\b/i, reason: 'the pooled city overflow rule was replaced by a per-hit carry in rules 27 (UI review, 2026-11-11)', instead: '"The hit that empties the city\'s health carries over to the garrison with the part of its damage the city did not absorb. Later hits strike the garrison in full."', source: true },
  { pattern: /\bPlayerId\b/, reason: 'engine identifier', instead: 'seat number' },
  { pattern: /first capture of it/i, reason: 'the original-capital rule said it as a count of captures (UI review, 2026-11-05)', instead: '"Keep it at Peace to score 1 VP."', source: true },
  { pattern: /\bbinds? (allies|you)\b/i, reason: 'unclear diplomacy effect', instead: 'changes how wars work' },
  { pattern: /(?:^|\s)Live ·/, reason: 'internal VP label', instead: 'Held only while you lead' },
  { pattern: /\bsuperseded\b/i, reason: 'engine report term', instead: 'dropped' },
  { pattern: /\boutrun units\b|\bcan.t attack a mounted unit\b/i, reason: 'Outrider is an escape when the mounted unit moves', instead: "Outrider: before the Electronic Age, a mounted unit can ride away from a melee attacker that didn't start the turn beside it.", source: true },
  { pattern: /\(at least 1\)/i, reason: 'a fee minimum belongs in plain words', instead: 'with a minimum of 1 Gold', source: true },
  { pattern: /\(at least \d+ in total\)/i, reason: 'a fee minimum in brackets (train-1103 review: "for each city it owns (at least 1 in total)")', instead: '"for every city it owns, and never less than 1 Gold"', source: true },
  { pattern: /\bcurrent count plus one new\b/i, reason: 'code shorthand for the Hold card rule (train-1103 review)', instead: '"reach the count, with at least one you added since you entered the era or last scored"', source: true },
  { pattern: /\bsince entry or last point\b/i, reason: 'a counter label read as a code comment (train-1103 review: "+0 since entry or last point")', instead: '"added since you entered or last scored"', source: true },
  { pattern: /\bkeep the condition or item\b/i, reason: 'a ledger header that never says what is lost (train-1103 review)', instead: '"you lose these if you lose the city, tile or condition"', source: true },
  { pattern: /\bmay gain the wonder.s effect\b/i, reason: 'hedged: the city does get the effect (train-1103 review)', instead: '"Its city gets +1 Production."', source: true },
  { pattern: /\bseven AI empires\b|\bseven rivals\b/i, reason: 'Standard now starts with six empires (UI review, 2026-11-03)', instead: 'derive the count from MAP_SIZES.Standard.default', source: true },
  { pattern: /\(theirs \w|\btheirs (?:rules|link)\b|\bTheirs is \S+, yours is\b|\byours (?:rules|link)\b/i, reason: 'a version mismatch written as a comparison table (UI review, 2026-11-21)', instead: '"This game is on version X and you have Y. Update the older one to play together."', source: true },
  { pattern: /Reconnect to the server/i, reason: 'players do not know there is a server (UI review, 2026-11-21)', instead: '"You can leave once you are connected again."', source: true },
  { pattern: /\bnone is legal\b/i, reason: 'mechanics-speak (UI review, 2026-11-03)', instead: 'say why no choice can be made', source: true },
  { pattern: /is no betrayal and has no/i, reason: 'wordy decline rule', instead: '"Declining keeps your Alliance"', source: true },
  { pattern: /\bWait \(F\)|\bFortify(?: or|,) Wait\b|\bFortified or Waiting\b|\bWait\b.{0,60}\b(?:works for military and civilian|keeps? a unit|keeps civilians|is the primary on a unit|takes? a unit out of the order cycle)\b/, reason: 'units use Fortify (military) or Sleep (civilians) for this order (2026-12-06: Wait read like Skip this turn)', instead: 'Fortify or Sleep' },
  { pattern: /\b(Unlocks? (an? )?(Embassy|Academy)|Build an? (Embassy|Academy))\b/i, reason: 'removed buildings must not appear as live unlocks or build choices', instead: 'describe the remaining technology effect and Library of Alexandria route', source: true },
  { pattern: /\bgame menu\b/i, reason: 'the menu is called Menu (UI review, 2026-11-22)', instead: '"Menu → Save to file"', source: true },
  { pattern: /takes its place once/i, reason: 'a replaced game is replaced, not "given a place" (plain-language review, 2026-11-22)', instead: '"Starting a new game replaces it."', source: true },
  { pattern: /\bcomplete pairs?\b/i, reason: 'integer maths read aloud', instead: '"+1 Gold for every 2 population"', source: true },
  { pattern: /\bGold held\b|\bheld adds\b/i, reason: '"held" for Gold is bookkeeping', instead: '"in your treasury"', source: true },
  { pattern: /\brounded (down|up)\b|\brounds (down|up)\b|\bround(ing)? down\b/i, reason: 'rounding is implementation detail', instead: 'state the number the player gets, or "about"', source: true },
  { pattern: /\b(floor|ceil|min|max|abs|trunc)\(/i, reason: 'a code expression', instead: 'the rule in words' },
  { pattern: /\baccru(e|es|ed|ing)\b/i, reason: 'accounting jargon', instead: '"earns", "builds up"', source: true },
  { pattern: /\bper-turn tick\b|\bticks? (over|down|up)\b/i, reason: 'engine-loop jargon', instead: '"each turn"', source: true },
  { pattern: /\bper turn per\b/i, reason: 'stacked rates', instead: 'one rate per sentence: "each city earns +1 Gold a turn for every 2 population"', source: true },
  { pattern: /\b(live|permanent) VP source\b|\bVP source\b/i, reason: 'the code\'s word for it', instead: '"a way to score", or say whether the VP can be lost' },
  { pattern: /\bLive:/, reason: 'a type tag, not a sentence', instead: '"You lose the VP while ..."', source: true },
  { pattern: /(?:^|[.!?]\s)Live\. [A-Z]/, reason: '"Live." is the code\'s tag for a VP that can be lost, read as a sentence (8.9.14 UI review, 2026-10-28: "Live. You lose the VP while...")', instead: 'start with what the player loses: "You lose the VP while ..."', source: true },
  { pattern: /\b1 (orders|alerts|issues)\b/i, reason: 'a count of one with a plural noun (8.9.14 UI review, 2026-10-28: "Turn details · 1 orders")', instead: 'the counted() helper in app/src/plural.ts: "1 order"', source: true },
  { pattern: /\b(?:you have|you hold|you own|spare)[:\s]+[−-]\d/i, reason: 'a negative amount of something the player has (8.9.16 UI review, 2026-10-29: "Iron supply: needs 1 spare, you have -2")', instead: '"you have none" for zero or less spare supply' },
  { pattern: /\bwithin \d+\s*(?:$|[.,;:)!?])/, reason: 'a distance with no unit (8.9.16 UI review, 2026-10-29: "or strikes within 5")', instead: '"strikes up to 5 tiles away", "within 5 tiles"' },
  { pattern: /\b(Science|Gold|Food|Military|Economy|Balanced) will choose\b/, reason: 'the automation focus named as the one who chooses (UI review, 2026-10-31: "Science will choose when it empties")', instead: '"When it empties, the city picks a Science build."', source: true },
  { pattern: /\bbest available choice\b/i, reason: 'a stock phrase that hides why automation picked an item (UI review, 2026-10-31: "Horseman: Science focus, best available choice")', instead: 'the actual focus or civilian build value', source: true },
  { pattern: /\bSiege: No Siege\b/, reason: 'a reason line that repeats its own label (UI review, 2026-10-31)', instead: 'show the era gate where the price would be: "Mongols can buy Siege from the Medieval era."' },
  { pattern: /\bHold it or rebase it\b/, reason: 'names two buttons that may be missing or disabled (UI review, 2026-11-05: Rebase was unavailable on the same card)', instead: 'say why it has no target; the buttons say what to do', source: true },
  { pattern: /\bmultiplier\b/i, reason: 'maths jargon', instead: '"×2", "doubled", "half"', source: true },
  { pattern: /\bbase (strength|cost|price|melee|ranged|Production|Gold|Science|Food)\b/i, reason: '"base" is a tuning figure the player never sees', instead: 'the real number, or "before bonuses"', source: true },
  { pattern: /\badjusted (Production|price|cost)\b/i, reason: 'bookkeeping', instead: '"its Production cost"', source: true },
  { pattern: /\bexcepted\b/i, reason: 'legalese', instead: '"except Scouts", "not counting Scouts"', source: true },
  { pattern: /\bpop\b/i, reason: 'abbreviation', instead: '"population"' },
  { pattern: /\bat Standard\b|\bon Quick\b|\bStandard costs\b|\bat Standard speed\b/, reason: 'speed modes were removed (Standard is the only speed)', instead: 'the plain number', source: true },
  { pattern: /\bbuilding famil(y|ies)\b|\b[A-Z][a-z]+-family\b/, reason: 'a code grouping (user, 2026-10-17: "what is a new building family?")', instead: '"the Market and its upgrades"', source: true },
  { pattern: /\bmutually exclusive\b/i, reason: 'logic jargon', instead: '"A unit can move or fire in a turn, not both"', source: true },
  { pattern: /\bprovided (that|they|it)\b/i, reason: 'legalese', instead: '"if"', source: true },
  { pattern: /\b(retain|retains|retained)\b/i, reason: 'formal', instead: '"keep", "keeps"', source: true },
  { pattern: /\bi\.e\.|\be\.g\./i, reason: 'abbreviation', instead: '"that is", "for example", or a second sentence' },
  { pattern: /Σ/, reason: 'a maths symbol', instead: '"added up"' },
  { pattern: /\bmax(imum)? \d|\(max\b|\bmin(imum)? \d|\(min\b/i, reason: 'abbreviation or maths', instead: '"up to 5", "at least 3"' },
  { pattern: /\bresp\.|\bw\/o?\b/i, reason: 'abbreviation', instead: 'the words' },
  { pattern: /\bhalving\b|\bera.s siege\b/i, reason: 'the Walls and Siege rule in mechanics-speak (UI review, 2026-10-18)', instead: '"Level I Walls halve this hit", "Siege does full damage only up to level I"', source: true },
  { pattern: /\bWalls: [^.]{0,60}\bfires?\b/, reason: 'the city\'s shots are "City fire"; Walls only ever means the building (8.9.6 UI review, 2026-10-19)', instead: '"City fire: Athens fires first, about -40 health"', source: true },
  { pattern: /\bmedian score\b/i, reason: 'a statistics word on a player card (8.9.6 UI review, 2026-10-19: "Hard AI: median score N")', instead: '"a typical score of N", "most tries took N turns"', source: true },
  { pattern: /\bsuppl(?:y|ies|ied) (?:of )?\d* ?(Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips)\b|\b(Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips) (?:supply|to spare|in use|at work)\b|\bspare (Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips)\b|\b(?:you|they) can spare\b/i, reason: 'materials pile up and each use costs 10 once: there is no supply to share out (stockpiles #4200, 2026-12-30)', instead: '"You have 24 Iron free", "+2 a turn", "costs 10 Iron"', source: true },
  { pattern: /\b(\d+|newest|idle|supply|every) users?\b|\busers? (idle|work)/i, reason: '"users" is the code\'s word for the buildings and units that need a strategic resource (strategic supply UI review, 2026-10-20)', instead: '"buildings or units"', source: true },
  { pattern: /\bunsupplied\b|\buses? 1 (Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips)\b(?! (?:each|a) turn)/i, reason: 'nothing finished uses a material, so nothing goes unsupplied (stockpiles #4200, 2026-12-30)', instead: '"costs 10 Iron"', source: true },
  { pattern: /\bworks leave\b|\bits works\b/i, reason: '"works" as a noun for buildings or improvements is unclear (stockpiles #4200, 2026-12-30)', instead: 'name the building, or "Your buildings only use Iron above 10"', source: true },
  { pattern: /\balready counts\b/i, reason: 'says nothing about what a Mine adds (strategic supply UI review, 2026-10-20: "Iron supply already counts" hid the +1 supply)', instead: '"+2 Production and +1 Iron a turn when built"', source: true },
  { pattern: /\bHP\b|\bHEALTH\b|\b[Hh]it points\b/, reason: 'say "health" (user, 2026-11-25: a first-time player did not know what HP meant)', instead: '"Health 63 / 100", "−37 health", "city health"', source: true },
  { pattern: /\bNo walls\b/, reason: '"Walls" is the building, so it keeps its capital', instead: 'No Walls', source: true },
  { pattern: /\bStagnant\b/, reason: 'the city overview says "Not growing"; one word for one state', instead: 'Not growing', source: true },
  { pattern: /\bnever attacks? (?:you|the Celts)\b/i, reason: 'the Celts\' barbarian rule has one wording, board-game short (UI review, 2026-11-22)', instead: '"Barbarians don\'t attack the Celts." or "...they don\'t attack you."', source: true },
  { pattern: /\bslots? left\b|\bfree slots\b/i, reason: '"slots" is never defined for military units (UI tour 2026-11-22)', instead: '"Upkeep: free (2 more free units)"', source: true },
  { pattern: /\b\d+ melee(?:,|\b(?! (?:attack|unit|line|veteran)))|\bmelee strength\b/i, reason: 'a unit\'s strength is "strength", whatever its class (UI tour 2026-11-22: "32 melee", "Strength 20", "89 strength")', instead: '32 strength' },
  { pattern: /\branged at range \d|\b\d+ ranged, range \d|\br\d\b(?=<|\s|$)/, reason: '"r2" is a code abbreviation', instead: '65 ranged · range 2' },
  { pattern: /\bAwaiting orders\b/i, reason: 'a unit that has no order says "Needs orders"', instead: 'Needs orders', source: true },
  { pattern: /\bResearch [A-Z][A-Za-z ]+ first\b|\bRequires [A-Z][a-z]+\.?$/, reason: 'a missing technology reads "Needs X" (UI tour 2026-11-22: three phrasings)', instead: 'Needs Mathematics' },
  { pattern: /\bClick for the full breakdown\b/, reason: 'a yield hover does not nag; the ⓘ remains for controls', instead: 'no footer', source: true },
  { pattern: /\bera rule\b/i, reason: 'internal wording for a resource requirement', instead: 'say which units or buildings needed the resource', source: true },
  { pattern: /\bCounted above\b/i, reason: 'does not say which forecast number includes this damage', instead: 'name the unit health loss above', source: true },
  { pattern: /\bMine on one for \+\d+ (Niter|Oil|Silicon)\b/, reason: 'Niter, Oil and Silicon take their own works, not a Mine (era resources UI review, 2026-10-22)', instead: '"build an Oil Well on one for +1 Oil"', source: true },
  { pattern: /(Niter|Oil|Silicon)[^.]{0,60}\bwith a Mine\b/, reason: 'Niter, Oil and Silicon take their own works, not a Mine (era resources UI review, 2026-10-22)', instead: '"3 Oil with an Oil Well"', source: true },
  { pattern: /\ban (Coal|Stone|Copper|Niter|Silicon)\b/, reason: 'wrong article', instead: '"a Coal deposit"', source: true },
  { pattern: /\ban (?:Uni(?:versity|versal|on|form|que|ts?\b|fied|ty)|Eu)/, reason: 'wrong article: these vowel letters sound like "you" (2026-10-31 UI review: "an University")', instead: '"a University", "a European"', source: true },
  { pattern: /\ba (?!Uni|Eu|One\b)[AEIOU][a-z]/, reason: 'wrong article before a generated unit or building name (8.9.7 UI review, 2026-10-21: "a Infantry")', instead: 'an a/an helper: "an Infantry"' },
  { pattern: /\bper (?:Granary|Workshop|Library|Market|University) family\b/, reason: 'the code\'s grouping on a technology card (8.9.23 UI review: "+1 Food per Granary family")', instead: '"+1 Food for each Granary and Mill"' },
  { pattern: /\bring-2\b/, reason: 'a distance in rings (8.9.23 UI review: "claims ring-2 tile")', instead: '"its best tile 2 tiles out"' },
  { pattern: /\+1 VP \(permanent\)/, reason: '"permanent" in brackets for a point that is kept (8.9.23 UI review)', instead: '"+1 VP, kept for good"', source: true },
  { pattern: /\bFactory\/Ruhr\b/, reason: 'both factions\' building names in one label (8.9.23 UI review)', instead: 'the viewer\'s own name: "Factories +2 Production", "Ruhr Foundries +2 Production"', source: true },
  { pattern: /\bone movement round behind\b/, reason: 'engine rounds read aloud (8.9.23 UI review)', instead: '"Moves through this tile right behind your Spearman."', source: true },
  { pattern: /\bcosts? [-]\d/, reason: 'a hyphen standing in for a minus sign (8.9.23 UI review: "Upgrade Gold -50%")', instead: 'a true minus: "costs −50%"' },
  { pattern: /(?:^|\s)-\d/, reason: 'a hyphen standing in for a minus sign before a number (2026-11-06 UI review: the Guide printed "-2 Food")', instead: 'a true minus: "−2 Food"' },
  { pattern: /\bGold is too short for\b/, reason: 'a stock phrase for an automation refusal (8.9.23 UI review)', instead: '"Not enough Gold to pay another unit\'s upkeep, so it builds the next best thing."', source: true },
  { pattern: /\bguard radius\b/i, reason: 'a code term for how far a Fighter guards (8.9.23 UI review: "range 7, guard radius 5")', instead: '"Strikes up to 7 tiles away; guards 5 tiles around its city"', source: true },
  { pattern: /\bgross Gold\b/i, reason: 'an accounting word (8.9.23 UI review: "half their gross Gold")', instead: '"half the Gold they make"', source: true },
  { pattern: /\bresting defense\b/i, reason: 'American spelling of a rule name; the game uses British spelling (8.9.23 UI review)', instead: '"resting defence"', source: true },
  { pattern: /\bScience banked\b|\bbanked Science\b/, reason: 'the glossary word for Science kept toward research is "stored" (2026-12-16 ruin card review)', instead: '"48 Science stored toward your next research"', source: true },
  { pattern: /\bstays banked in [A-Z]/, reason: 'bookkeeping word order for what a city keeps (8.9.23 UI review: "Granary progress 12 stays banked in Astra")', instead: '"Astra keeps the 12 Production already put into the Granary."', source: true },
  { pattern: /\bwindows from your connection\b/i, reason: 'awkward, and the others may be other people on the same network (relay messages review)', instead: '"people on your internet connection"', source: true },
  { pattern: /\bsent too quickly\b|\btoo much (?:was )?sent\b/i, reason: 'passive network talk with no subject (relay messages review)', instead: '"You are sending too much, too fast."', source: true },
  { pattern: /\bcity fire hits\b/i, reason: 'a city fires; the verb is fixed (plain-language review of PR 2145, 2026-12-17)', instead: '"A city fires at the unit with the least health in range."', source: true },
  { pattern: /\braw potential\b/i, reason: 'a code term for damage past the target\'s health (review of PR 2580, 2026-12-22)', instead: '"This attack can deal up to 31 damage"', source: true },
];

/**
 * The game's canonical terms. Each mechanic has one name: `canonical` is the word the game teaches, and every
 * `synonyms` pattern is another name for the same thing that must not appear in player text.
 */
export const GLOSSARY: { canonical: string; meaning: string; synonyms: RegExp[] }[] = [
  { canonical: 'tile', meaning: 'one map cell; distances are in tiles', synonyms: [/\bhex(es)?\b/i] },
  { canonical: 'population', meaning: 'a city\'s size: each growth claims a tile', synonyms: [/\bpop\b/i, /\bcitizens\b/i] },
  { canonical: 'Production', meaning: 'the yield that builds things', synonyms: [/\bhammers?\b/i] },
  { canonical: 'Gold, Food, Science', meaning: 'yields, always capitalised', synonyms: [/(?<![-\w])(gold|food|science)(?![-\w])/] },
  { canonical: 'city health', meaning: 'the city\'s own health bar (200 at full)', synonyms: [/\bbreak the walls\b/i] },
  { canonical: 'city strength', meaning: 'the city\'s combat strength (Walls add to it)', synonyms: [/\bcity defen[cs]e strength\b/i, /\bcity power\b/i] },
  { canonical: 'Walls', meaning: 'the building only; "walled city" is fine', synonyms: [/\bthe walls\b/] },
  { canonical: 'military unit', meaning: 'any unit that fights (Scouts count unless the rule says otherwise)', synonyms: [/\barmed units?\b/i, /\bregiments?\b/i, /\btroops\b/i] },
  { canonical: 'level', meaning: 'a unit\'s promotion level', synonyms: [/\bpromotion (tier|rank)\b/i] },
  { canonical: 'technology', meaning: 'in rules text; "tech diffusion" is the one fixed phrase', synonyms: [/\btechs\b/i] },
  { canonical: 'VP', meaning: 'victory points; the Guide spells it out once as "victory points (VP)"', synonyms: [/\bvictory points?\b(?! \(VP\))/i] },
  { canonical: 'at Peace, at War, Alliance', meaning: 'treaty states, capitalised', synonyms: [/\bat peace\b/, /\bat war\b/] },
  { canonical: 'British spelling', meaning: 'defence, labour, centre, armour, honour, colour, favour', synonyms: [/\b(defense|labor|armor|honor|color|favor)\b/i, /(?<!Kennedy Space )\bcenters?\b/i] }, // a proper name keeps its own spelling
  { canonical: 'You have, a turn, costs', meaning: 'an empire\'s Iron, Steel or other material: what it has stored, what comes in, and the 10 a build pays once (stockpiles #4200)', synonyms: [/\bunsupplied\b/i, /\bspare (Iron|Niter|Coal|Oil|Silicon|Steel|Munitions|Machines|Microchips)\b/i, /\b(Iron|Niter|Coal|Oil|Silicon) supply\b/i] },
  { canonical: 'interest', meaning: 'Switzerland\'s Gold from its treasury', synonyms: [/\btreasury (bonus|yield)\b/i] },
  { canonical: 'Share the Learning', meaning: 'Athens\' goal and its broadcast of free technologies; the code\'s old name for it was the Signal (8.9.14 UI review, 2026-10-28: "shared the Signal" survived the rename)', synonyms: [/\b(?:share|shares|shared|sharing) the Signal\b/i, /\bthe Signal is (?:not )?shared\b/i, /\bSignal broadcast\b/i] },
];

/** A sentence longer than this many words is two sentences. */
export const MAX_SENTENCE_WORDS = 30;

/**
 * A refusal says what failed, then what to do, in about 12 words (#2131: a 24-word wild camp refusal ran five lines
 * in a narrow window). The source check counts a `{}` placeholder as one word, so a long empire name still fits.
 */
export const MAX_REFUSAL_WORDS = 16;

/** Core strings over `MAX_REFUSAL_WORDS` that are not refusals a player reads in a notice, with the reason. */
export const LONG_CORE_STRINGS: { text: string; why: string }[] = [
  { text: 'coalition pressure', why: 'a breakdown line under the race, not a refusal' },
  { text: 'at least 80% of victory and', why: 'a breakdown line under the race, not a refusal' },
  { text: 'unknown or out-of-range experiment', why: 'a developer flag error, never shown in a game' },
  { text: 'mapgen: no valid', why: 'a map generator failure for developers' },
  { text: 'outer ring at half', why: 'the Settle lens breakdown, not a refusal' },
  { text: 'Bring another {r} deposit', why: 'how to earn a material, in its tip and after a refusal, not the refusal' },
  { text: 'at War with another empire, while', why: 'a mission deed instruction on the mission card, not a refusal' },
];

/** A sentence with this many semicolons stacks too many ideas. */
export const MAX_SEMICOLONS = 2;

/**
 * Text that breaks a rule on purpose, with the reason. `rule` is the flagged phrase as matched (or "long",
 * "semicolons", "doubled"), `text` a substring of the block it may appear in. Keep this short: a real exception
 * is rare, and lore is the usual one.
 */
export const EXCEPTIONS: { text: string; rule: string; why: string }[] = [
  { text: 'standing regiments', rule: 'regiments', why: 'lore: the tagmata were regiments' },
  { text: 'trip-hammer', rule: 'hammer', why: 'lore: a real machine' },
  { text: 'Launch Operations Center', rule: 'Center', why: 'NASA’s official name' },
  { text: 'gifts of gold', rule: 'gold', why: 'the metal in a historical account' },
  { text: 'an infantry regiment', rule: 'regiment', why: 'British Civil Wars organisation' },
  { text: 'male citizens', rule: 'citizens', why: 'legal status in Sparta' },
  { text: 'assembly of citizens', rule: 'citizens', why: 'political rights in Athens' },
  { text: 'the soldiers paid for their own food', rule: 'food', why: 'Byzantine mission account of soldiers buying meals' },
  { text: 'Livy says that when the Romans complained', rule: 'long', why: 'Celtic mission account including the words attributed to Brennus' },
  { text: 'Spartan citizens', rule: 'citizens', why: 'lore: the Spartiates were citizens; this is history, not a city\'s population' },
  { text: ') vs ', rule: 'long', why: 'a battle\'s "Strength A (parts) vs B (parts)" breakdown is a number readout, not a sentence; a veteran with two perks runs past 30 tokens' },
];
