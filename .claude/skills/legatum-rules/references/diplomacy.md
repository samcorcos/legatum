# Diplomacy

Part of the Legatum rules reference (index: `index.md`). Answers: How do Peace, Alliance and War, calls to arms, offers, leaving treaties, first contact, surprise wars and coalitions work?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

## 5. Diplomacy

**Peace, Alliance or War** (since 2026-10-03, user decision; Pacts, minimum terms, exit notice
periods, trust and call commitments were removed; Call to Arms was removed 2026-10-18 for shared wars, below). `RelationState`: `Peace | War | Alliance`
(`diplomacy.rs`); all start at Peace. `TreatyKind`: `Peace | Alliance | OpenBorders | Trade` (Open Borders and standalone Trade only with deals on, see "Deals" below).

| | Cost (Gold) | Notes |
|---|---|---|
| Alliance upkeep | 1 per owned city per turn for each empire on both teams (minimum 1); none on a turn either ally is at War with a team close to winning (rules 50) | `TreatyKind::upkeep_for_cities` in `economy::treaty_upkeep`; a "Treaty upkeep: Alliance with X" line in the Gold breakdown, and a waiver line beside it |
| Breaking inside the protected window | 120 | first 10 turns (`ALLIANCE_PROTECTED_TURNS`, `leave_cost`) |
| Peace (ending a war) | free | 10 turns of guaranteed Peace (`PEACE_TRUCE_TURNS`); if Peace begins on turn T, no War may take effect through T+9, and War is possible from T+10. |

The truce belongs only to its two signers, so a war with an ally continues. It blocks direct declarations (including orders queued on the last protected turn), surprise wars, defensive Alliance joins, accepted calls to arms, and an Alliance signing that would join that protected pair in war (`diplomacy::check_order`, `join_blocked`, `call_join_blocked`, `check_alliance`). A surprise declaration's defensive joins are checked against the current resolution, not the next boundary. Signing or leaving an Alliance with the former enemy does not erase the truce's recorded deadline. The UI displays the end turn in the empire row and Declare War refusal; the AI prices the ten-turn loss of its best available war plan when considering Peace (`crates/ai/src/plan.rs::plan_candidates`).

If teams accept Peace and an Alliance on the same turn, Peace takes effect first. The game then checks each accepted Alliance in offer order, including wars joined through earlier Alliances. If signing would break a peace guarantee, the Alliance offer lapses. The Peace terms, including any payments, stand.

Alliances cost per turn only (designer decision 2026-10-31). Each empire on both teams pays the per-city upkeep after activation; the 120 Gold early-exit cost remains. Offers and acceptance require no treasury balance, and `DiplomaticAction.upkeep` quotes the ongoing cost (`diplomacy.rs::check_order,view,resolve_boundary`; `economy.rs::treaty_upkeep`).

**Alliance upkeep waiver (Sam, 2026-11-22, via the Fable review; rules 50).** An Alliance pays no upkeep, for both allies, on any turn in which either allied team is at War with a third team that is **close to winning**: alive and on a victory hold (`GameState::vp_holds`) or within `scoring::NEAR_VICTORY_VP` (2) VP of its target (`scoring::near_victory`; the same line as the app's public near-victory warning, `celebrate/alarms.ts` `victoryNear`). `diplomacy::upkeep_waived_by(state, a, b)` names the lowest such team id. It is judged when Gold is paid (the income snapshot at the start of `process_cities`), with VP counted live and holds as of the last turn end. The Gold breakdown keeps the "Treaty upkeep: Alliance with X" line and adds "Treaty upkeep: Alliance with X (free while at War with Y, close to winning)" for the same amount back (`economy::treaty_upkeep`), so nothing is hidden. `DiplomaticAction.upkeep` still quotes the ordinary price. `DiplomacyView.upkeep_waivers` lists each partner whose Alliance would cost nothing this turn with the team that waives it, and on the web and iPhone, prices and Alliance offers add "(none for now: one of you is at War with the Romans)" (on the web, when the War plate, the coalition strip or the near-victory alarm lists Alliance offers and one War waives them all, one line says it for all, with the later price, and the offers show no upkeep; a single waived offer gets the same line, "No upkeep for now: one of you is at War with the Romans. Later, the Alliance costs 3 Gold a turn.": `rivalWin.ts::waiverNote`), a current Alliance's description says "No upkeep for now: one of you is at War with the Romans." in place of the price (`diplomacyTerms.ts::relationText`, `rivals.rs::relation_lines`), and the web's signing card says "No upkeep for now" (`empires.ts::upkeepWaiver`, `coalition.rs::upkeep_waiver`). Hard's `diplomacy.rs::treaty_cost` prices what the Alliance really costs now: `treaty_upkeep` is 0 while the waiver applies, read from public data by `PlayerView::alliance_upkeep_waived_by(a, b)` (standings, holds and public wars; mirrors the core rule).

**Alliances from turn 1 (2026-11-22; the app stopped setting it 2026-11-26, `setup.md`):** an older save or tape whose setup has `ai_alliances` on starts its AI-only teams as three Alliances of two (`DiplomacyState::start_alliance`; see `setup.md`). They have met, run the usual protected window from turn 1 and pay upkeep like any Alliance; they are not teams, so VP is not shared and either partner can leave or break the Alliance.

**An Alliance** means: the two teams cannot attack each other (not at War), share vision, may pass through each other's territory (`GameState::passage_allowed`), and defend each other or answer calls to arms (next section). Allied city passage is transit only; see §1 Movement. A coalition does not change the Alliance price.

### Defenders join at once; an ally's own war is a call to arms (user, 2026-10-23)

"Allies auto join defensive wars but they get prompted for whether they want to join offensive wars. It should be possible to ally someone, they declare war on someone, and you say you don't want to join, and you still stay allied." This replaces "allies fight their wars together" (2026-10-18, `share_wars`) for every new game. Guide sentence: **"Allies defend each other, and join wars by choice."**

- **Calls are the only treaty rule.** `DiplomacyState::calls: Vec<WarCall>` is present in every game; there are no free Alliances or automatic offensive wars (`diplomacy.rs::DiplomacyState`, `new`, `resolve_boundary`). `start-met` still makes teams start in contact for treaty fixtures (`game.rs::blank_game`).
- **Ally** means a direct Alliance (`DiplomacyState::partners`). Teams joined through chains are still one side (`side_of`) for `declare_conflict` and `alliance_conflict`, but a Peace binds only its two named teams; nothing joins or is called through a chain.
- **Defence is automatic, in the same turn as the declaration.** When team D declares War on A, every direct ally X of A that is alive, is not D, is not on D's side through any Alliance and is not already at War with D is at War with D at once: a surprise declaration brings the defenders in at the start of resolution, before ranged fire; a war on an ally (`breach`) takes effect next turn for all. The joined pair copies the war's `war_id` and has `declarers = [D]`, and emits `Event::WarJoined{team: X, ally: A}` (`diplomacy::start_war_effects`, `DiplomacyState::declare_wars`). No cascade: X's own allies do not join. A team that is allied to both D and A is never dragged in: it gets the call below, and Join is blocked for it. `DiplomaticAction.new_wars` on a declaration lists the defenders (team = X, enemy = D); a guaranteed Peace between X and D refuses the declaration (`join_blocked`: "X would join this War, but their Peace with D holds through turn N").
- **Offensive wars are a call to arms.** Every direct ally Y of D that is alive, is not the target and is not already at War with it gets a `WarCall { id, team: Y, ally: D, target: A, created_turn, respond_by, alliance_version, war_version }` (`raise_call`, `Event::CallToArms`, visible to the two teams; the id comes from the proposal counter). **Timing:** the call is created at the boundary that begins D's war and first appears in the planning turn after the declaration (`created_turn`); it stays open `CALL_WINDOW_TURNS` = 2 planning turns (`respond_by = created_turn + 1`). The answer is an order, `Order::RespondToProposal { proposal: <call id>, accept }` (Join = accept, Decline), one answer per call ID per turn, independent of other calls and ordinary diplomacy with the ally or target. It resolves at the turn boundary like a declaration that does not start at once: **Join puts Y at War with A from the next turn** (`declarers = [Y]`, the ally's `war_id`, `Event::CallAnswered{joined: true}` and `WarJoined{team: Y, ally: D}`), and A's allies then defend against Y at once (`start_war_effects` without calls: joining raises no calls of its own). **Decline** keeps the Alliance and the Peace with A: no betrayal record, no Gold, no cooldown, nothing remembered (`CallAnswered{joined: false}`); an unanswered call lapses at the end of its window and counts as a decline (`CallLapsed`). A call also lapses when a team is eliminated, when the Alliance with the caller ended or changed (`alliance_version`), when the caller's war ended or changed (`war_version`) or when Y is already at War with A (`call_void_reason`). Checks (`check_call_answer`): only the called team, inside the window, call not void; Join is refused when A is also Y's ally ("leave that Alliance first, or decline"), a Peace guarantee with A holds, or a defender A would bring in holds guaranteed Peace with Y (`call_join_blocked`, `join_blocked`); Decline is always legal. Thus accepting a call respects every truce the resulting wars would break. `DiplomaticAction.calls` on a declaration lists the allies who would be asked (team = Y, enemy = A).
- **Signing during a war** (`DiplomacyState::alliance_wars`, `alliance_effects`). For each war a partner fights: where the partner is the **defender** (`defender_in`: its enemy declared it, the partner did not) the new ally is at War with that enemy at once, same `war_id` (`new_wars`); where the partner declared or joined the war, the new ally gets a call (`calls`), both ways. Refusals as before: the two are already one side, the Alliance would make an empire fight its own ally (`alliance_conflict`), or a defender join would break a guaranteed Peace (`join_blocked`).
- **Peace is between two teams only** (`DiplomacyState::peace_parties`, `required_teams`). The proposer and recipient must agree (`awaiting`, `PeaceProposal.consents`); `make_peace` ends only their pairwise War and gives that pair a 10-turn guarantee. Both teams keep their Alliances, and every war either team or its allies has with anyone else continues. A separate Peace is no betrayal. A permanent teammate shares the same TeamId and is bound with its team. A later call to arms against the former enemy cannot be joined during this pair's truce; another pair's truce is independent.
- **Peace UI:** each incoming Peace offer opens the answering table (`AnswerTable.tsx`; the phone's `PeaceTalksPlate`) once per seat, after the turn's held moments. The Empires tab's Needs your decision section keeps the offer as one row whose Answer button reopens it. Accept, Decline and a counter-offer queue an order with Cancel; Decide later leaves it pending. Make a deal at War opens the deal table on Peace, with Gold and Gold a turn either way, subject to the treasury forecasts and the 999 cap. Counter-offers: see "Counter-offers (rules 178)" below.
- **UI:** a call is one row in the Needs your decision section of Diplomacy's Empires tab (`app/src/ui/AnswerRow.tsx`); its Answer button, like `Next: offer`, opens it on the answering table, `app/src/celebrate/AnswerTable.tsx` (headline "Rome calls you to war with Y", "The Mongols call …", "Join Rome’s war" as the one primary action, Decline beside it, a For-you list with the War it starts, the target's allies it brings against you, and what declining keeps: your Alliance, and your Peace unless another call or an Alliance you already plan to accept brings War with the target; when another call your team plans to join already brings that War (`joinedCall`), the list leaves out the War joining would start, and, when that other call is a later one (higher id), on the web Join is a plain button like Decline and the phone sheet's timing line reads only "Answer by turn N"; the native iPhone empire page still fills Join the war (`NativeRivals.swift::EmpirePageView`)). When your team's queued orders end the call first (`diplomacy.callEnding`), or an earlier call (lower id) it plans to join already brings that War, a Join would do nothing (`diplomacy.joinLapse`; native `waiting_answers`), so the call is no longer a decision: its desktop row moves to a **No reply needed** section and says why; the phone's empire page and Quick deals show a note with nothing to press (`EndedNote` in `app/src/mobile/pages/race/OfferSheet.tsx`), and an offer sheet already open offers no Join. The phone's `OfferSheet` says the same (`callLines`, `callOutlook` in `app/src/diplomacyTerms.ts`). A call is a pending decision (`turnFlow.pendingDecisions`, "Answer call to arms" in the seat bar) answered with A and D; answering is queued and confirmed with Undo like an offer. The report says "came to the defence of", "joined X's war", "called to arms", "declined" and why a call ended (`format.ts`, `CallToArms`/`CallAnswered`/`CallLapsed`), and an attacked ally raises the "Your ally is attacked" alarm. Covered by WASM behavior checks in `app/src/test/diplomacy.wasm.test.ts`. A queued Join that your other plans already settle reads "won’t happen" with the alert mark instead of the check, and why (`callOutlook`; `AnsweredLine` in `mobile/pages/race/OfferSheet.tsx`). The turn's lists of orders and the "Teammate queued" row say so too, with the mark and a short reason ("won’t happen, Byzantium declares War first"), counting the whole team's plans (`joinLapse`, `OrderText`). When an earlier Join is the reason, the row says whose it is ("won’t happen, you join India’s war first", "… Byzantium joins India’s war first"), adding " on X" when the same ally sent both calls (also native `rivals.rs::join_lapse`). The web phone's closed "N orders given" row in This turn shows the alert mark and "Won’t happen" ("None will happen" for two or more) when every order it counts is such a Join, else "N won’t happen" (`ThisTurnSheet.tsx`, `orders.ts::joinWontHappen`). A plan that is a teammate's is said to be theirs (`plannedByTeammate`).
- **AI:** answers each call by value, `Planner::call_value` = `join_war_value(target)` (the war's price: the leader or a team counting down +, the odds, our other wars, danger at home, a hopeless or unreachable war, the army at our gates) + `CALL_SHARED_ENEMY_BONUS` (10) per team of the target's side it already fights (up to 3); Join at 0 or more, Decline otherwise. Each call is evaluated independently of other calls and treaty replies to the same ally. Alliance scoring counts the wars a new ally brings in at once (`new_wars`) and notes the calls (we may decline); it no longer prices wars we would be asked to join. The human-seat proxies (`proxy_playbook/`) accept only Peace, so they sign no Alliance and don't answer calls (legacy `proxy_v4.rs` is retired).
- **Kept as they were:** leaving (protected window, Gold, betrayal records), war on an ally as a betrayal, the permanent human team (same `TeamId`, never at War, shares everything), first contact.
- **Tests:** `crates/core/tests/diplomacy.rs` (defenders join at once, the call and its answers, lapse, void calls, signing in wartime, guarantees, Peace without the decliner, chains), `crates/ai/tests/diplomacy.rs` (`hard_answers_both_calls_from_one_ally`), WASM behavior checks in `app/src/test/diplomacy.wasm.test.ts`, the card in `app/src/ui/AlliesFight.test.tsx`.

**Offers end when answered or overtaken (2026-10-17, playtest 8.9.2 T20 loop).** An offer (`PeaceProposal`, any kind) records
the pair's `relation_version`; `resolve_boundary` drops it when declined (`ProposalRejected`, `PEACE_OFFER_COOLDOWN_TURNS` = 10-turn cooldown for Peace, `DEAL_OFFER_COOLDOWN_TURNS` = 5-turn cooldown for Open Borders and Alliance), withdrawn,
accepted, expired, or when the pair's relation changed this turn: `ProposalInvalidated` with reason `diplomacy::WAR_ENDS_OFFERS`
("War was declared") when the pair is now at War (a surprise war at the start of resolution or a boundary declaration), else
"Relationship changed" (an Alliance left, bought peace). An Alliance offer that the turn's other diplomacy made impossible
(say the proposer signed a guaranteed Peace with the receiver's enemy, so the Alliance would drag it back into that war) is
also withdrawn at the boundary, `ProposalInvalidated` with the reason the accept would give (`check_alliance`), so it never
waits in an inbox as an offer nobody can accept; the AI also skips an Alliance offer to a team at War with anyone whose Peace
it accepts that turn (2026-11-27). So **declaring War on an empire withdraws every pending offer between
the two**, and a declined offer never survives the turn. Core takes **one ordinary diplomatic order per other team per turn**
(`validate_orders`: "One diplomatic order per other team per turn"; `resolve_boundary` keeps the first by PlayerId), so a
decline plus a war toward the same empire is invalid: the war alone settles the offer. The client mirrors this: `queueDiplomacy`
replaces the order toward that team, except that declining an offer from a team the plan already declares War on or leaves an Alliance with is a no-op (`endsOffers`), and `turnFlow.pendingDecisions` counts an offer as settled by a reply or by such an order
toward its sender (`offerSettledBy`), so it is no longer "Answer offer"; on desktop its row moves from Needs your decision to **No reply needed** and reads "Ended by your War on X" ("Ended by Rome's War on X" when a teammate declared it); in the web phone layout the
empire page and Quick deals show the same words as a note with nothing to press (`EndedNote`), and an offer sheet already open offers no answer.
The native iPhone empire page (`crates/native/src/rivals.rs::empire_page`) gives the reason on the card for an offer your team's queued War or exit ends, and for a call ended by your team's War on the caller or its target, by a War on another empire that brings the target in against you, or by leaving the caller; the dock then goes to the next answer, else Make a deal or Back to the map. As on the web, a human teammate's queued diplomacy counts (`legatum_client::diplomacy::team_orders`).

**Leaving** (`BreakTreaty`) takes effect next turn. Inside the protected window it costs the breach
Gold and is a **betrayal**; after it, leaving is free. **War on an ally** needs `DeclareWar{breach:
true}`, takes effect next turn, and is always a betrayal (plus the Gold inside the window).
The Inca, who use no Gold, are refused both inside the window instead ("You use no Gold, so you can't break an Alliance in its first 10 turns.", `diplomacy.rs::afford`, rules 136); after it they leave or declare like anyone.
An existing unit inside former allied land is not expelled when the Alliance ends (`rules/mod.rs` keeps
its position and clears fortification). At Peace in closed foreign land it cannot heal, fortify,
shoot, or attack from there; it may leave. A later declaration makes that land open as wartime
territory, so the staged unit may attack (`rules/movement.rs`, `rules/battle.rs`,
`core/tests/diplomacy.rs::closed_borders_require_progress_to_exit_and_forbid_healing_fortifying_or_attacking`).
This passage and the 10-turn free exit are costs in AI Alliance scoring.

A betrayal is one visible record, `Betrayal{by,against,turn,until = turn + 20}`
(`BETRAYAL_TURNS`, `DiplomacyState::betrayals`, public in `DiplomacyView.betrayals`, event
`AllianceBetrayed`): while it lasts the betrayer cannot propose an Alliance to its victim ("X won't
ally with Y until turn N: betrayed on turn M"); the victim may still offer one. There is no hidden
trust stat.
When both allies declare a breach in the same turn, each pays the protected-window cost and gets
their own betrayal record; the shared Alliance ends once (`diplomacy::resolve_boundary`).

**First contact (2026-10-03)**: an Alliance can be neither offered nor accepted until the two
teams have **met**: one team's own units or cities have seen a unit, city or owned tile of the
other. Contact is mutual and permanent; only native sight counts (an ally's borrowed sight
introduces nobody) and barbarians never count. Peace and War don't
need it. Recorded at game start and at the end of every resolution
(`crates/core/src/visibility.rs::contact_pairs,update_explored`) into `DiplomacyState::contacts`;
checked in `crates/core/src/diplomacy.rs::check_order` (ProposeTreaty and accepting
RespondToProposal, error `diplomacy::NOT_MET`) via `DiplomacyState::met`; views list met teams in
`DiplomacyView::met`. Saves from before the rule have no record (`contacts: None`) and treat every
pair as met; tapes before version 5 replay without it (`wasm/src/tape.rs::initial_state`).
 A third party named in an Alliance-conflict, same-Alliance declaration, guaranteed-peace, call-to-arms or upkeep-waiver reason reads "an unknown empire" until every team that reads it has met that empire (`diplomacy.rs::empire_label_seen`). The reason a finished world wonder can't be built says "completed by an unknown empire" the same way (`economy.rs::great_work_closed`). The Diplomacy panel hides an empire not met yet, as the rivals table does (`offerStatus.ts::hiddenEmpire`: unless the two are at War or a declaration on it is queued): no row, name or actions, one line "N empires not met yet. Explore to meet them: offers need contact first." (2026-11-25). The "You haven't met X yet" line remains only for an unmet empire shown because of a War. The turn a team first meets another, each of its human seats gets the first-contact plate (`celebrate/MeetingTakeover.tsx`, from the growth of `DiplomacyView.met` between two views in `moments.ts::meetingsForTurn`; no core event, so loaded games and replays never show it). Continue (or Return) closes it and takes the map to where they were met (their nearest seen city, else their unit); Esc closes it without moving the map. An Alliance refusal over a War calls the team reading it "you"; the turn-report line both sides read names both (`alliance_conflict`, `reader`).

The Diplomacy action and an attack that requires a declaration open the same full-screen War plate. It lists the public army points, defenders, calls to arms, Alliance costs and any refusal; the attack entry retains its attack order when confirmed. Keep the Peace, Return and Escape cancel, and a refused declaration has no confirm button.

**War**: declaring against a team at plain Peace is a **surprise war** — effective immediately,
same turn, before ranged fire/movement; a unit can be ordered into enemy territory with the
declaration in one submission (G20). Order validation (`rules::project_unit_orders_before_cities`,
`rules::units::validate_unit_order`) projects each valid surprise declaration together with its
immediate direct defensive joins (`DiplomacyState::declare_wars`, excluding delayed Alliance
breaches and optional offensive calls) onto `ranged_state` (for ranged fire, pillage and air
strikes) and onto a separate lazy war view (`OrderCheckViews::at_war` via
`forecast::project_wars_on_view`, keeping `plain` isolated for auto-explore and leaving
disband/upgrade/city `after_units` unprojected). Explicit paths (`MoveUnitPath`) check that
projected war view — opening closed borders of both the surprise target and its direct defenders
while refusing paths through a known visible unit or city of either the direct target or a
defensive entrant where resolution does (Mongols excepted), and refusing explicit-path egress
from newly opened wartime land into a peaceful third party's closed borders just as resolution
does — while `MoveUnit` accepts either the plain view or the projected war view plus `declared`. **At Peace a unit cannot enter the other empire's territory**
(except with Open Borders when deals are on, below, or across a Yam Relay Station holder's land via `goals::holds_open_road`, §8; Mongol Scout and civilian Peace passage was removed 2026-11-06); allies may. Only an Alliance shares vision.
The AI uses that same opening turn for ranged attacks and eligible melee attacks. Its combat
forecast projects valid surprise declarations before planning the assault
(`crates/ai/src/scripted.rs::attack_view`, `city_assault.rs::city_assault_succeeds`,
`military.rs::press_strike`). The aircraft planner uses the projected view after diplomacy
orders are chosen (`scripted.rs::projected_attack_view`, `air.rs::air_orders`). A declaration that breaches an Alliance
still takes effect next turn and is never projected as a surprise war.
The player's battle preview projects them the same way (#2099): `diplomacy.ts::queuedWarTeams` lists
the teams a queued surprise declaration puts at War at once (the target and the allies in its
`DiplomaticAction.new_wars`), the map reads hover intent, Peace hints and attack routes from
`withQueuedWars` (and so does the shot-or-charge choice: `commands.ts::moveSelected`, `ui/unitCardModel.ts::canShoot`, `map/MapCards.tsx::useMapPreview` `aim`; the phone's tags, air tray and forecast strip use `map/targetTags.ts::warForecast`), and every forecast call passes them (`pendingWars`; wasm `pending_wars_json`,
online `pending_wars`) to core `forecast::project_wars_on_view`, which sets the relation to War
only where `diplomacy::surprise_war` allows. So the forecast card appears on the turn War is
declared. A War you are only asked about (the Declare War page) is not contact: an empire not met yet stays unnamed in its forecast until you queue the War. A declaration that starts next turn (a War on an ally) is not projected: hovering its
target says "War with X starts next turn. You can attack then." (`PeaceHint`, `warQueuedLater`).

**Coalition pact (rules 97, #891, `diplomacy/pact.rs`).** A real, single-purpose pact against the race panel's coalition target (`pact::pact_target`: a team holding its victory target first (the longest hold), else the team with the fewest VP left among those within `NEAR_VICTORY_VP` 2 of their target, ties to the lowest team id, as on the race panel (`rivalWin.ts::nearestRival`); else the leader once it leads the next living team by `PACT_LEAD` 3 VP on a 10-VP race). `Order::Coalition { against, join }` joins or leaves at the turn boundary (one per turn; `pact::check_pledge`: the target must be the race panel's, met, not your ally, not you). Joining is free and not an Alliance (no upkeep, no vision, no call to arms). One pact at a time (`DiplomacyState::pact`, omitted when `None`); a pledge against a new target replaces a pact whose target lost the lead. **Launch** (`pact::launch`, start of `resolve_turn`, before surprise wars): only standing members count (`standing_members`: not leaving with a valid Leave queued this turn, and already at War with the target or able to declare on it now, so a truce, a Peace guarantee or an Alliance with the target keeps a member out). When two or more standing members' reach-weighted armies (`team_army` × `reach_percent`: 100% if one of the member's cities is within `FULL_REACH` 8 tiles of one of the target's, linear to 0% at `NO_REACH` 16; cities only) reach `LAUNCH_PERCENT` 100% of the target's army, or the target holds its victory target (one standing member is enough), or the target is at War with a member as defender or declares War on one with a valid order this turn (the same resolution), the pact launches and every standing member at Peace with the target gets a `DeclareWar` added to its first living player's orders (skipped when the target declares on it this turn, when its own orders already name the target, or when the ordinary checks refuse it); it resolves as a normal surprise war. A launch is recorded and reported only when a War follows (a declaration added, the target's own declaration, or a member already at War). A launched pact declares the same way for later joiners. **Leaving and dissolving** (`pact::resolve`, end of `resolve_boundary`): after a launch, a member not at War with the target at the end of a turn after it joined leaves (a separate Peace is allowed); the pact dissolves when the target is no longer `pact_target`, is eliminated, or no member is left. With Limited wars on, `pact::finalize` makes both checks again after settlements and scoring, against the coming turn's target, so a pact never outlives a treaty or an expired conquest point that changed it. `Event::Coalition { target, team, change: Joined | Left | Launched { reason } | Dissolved }` is public. `DiplomacyView::pact` shows the standing pact (or an empty one against the current target), its members, `strength`, `target_strength`, `launch_percent` and the viewer's `join_blocked`, plus `parts` (view only, no rules change, 2026-12-05): before a launch one `PactPart { team, army, distance, reach, no_city, counted, points }` per member, the breakdown of `strength` (`army` is `team_army`; `reach` is `reach_percent`, 0 for a member that is not `counted` (not standing); `distance` is `pact::city_distance`, tiles from its nearest city to one of the target's, sent only for a counted member strictly between `FULL_REACH` and `NO_REACH`, where `reach` already implies it, so the view never reveals where unseen cities are; `no_city` names the side with no city (the member, else the target) for a counted member; `points` is `army` × `reach`, or 0 when not counted), so the parts add up to `strength`; empty once launched. The race panel strip lists members and their army points near the leader, and with nobody to ally with yet its **Join the coalition** is the pledge (`victory-and-scoring.md`). Hard AI pledges by a fresh seeded draw each turn at half its hidden wariness of the target (gene `coalition_pact`, default 1, `runaway.rs::coalition_pledge`).

**Coalition warning** (engine and AI; the race panel's leader row also offers **Declare War and join** (`rivalWin.ts::DECLARE_AND_JOIN`), a War declaration plus Alliance offers when others already fight the leader, `victory-and-scoring.md`) is a derived warning, separate from the pact: flags when one team's VP pressure (and
optionally city count) pulls far enough ahead, and lists Alliances signed against it
(`coalition_target`). A team holding its VP target (counting down, §6) is always the target: it
outranks every non-holder even on equal progress; of two holders the one with fewer turns left
(then higher pressure) is, and holders tied on both leave no target (`coalition::select`;
`pressure_view` adds `HOLD_PRESSURE` 1000 minus turns left). The view still carries `DiplomacyView::coalition` and `SecurityTreaty::coalition_target`, which nothing in the app reads. This warning target changes no Alliance price (`diplomacy/coalition.rs`); the pact above uses its own target. Separately, on Hard,
`Planner::containment_target` can name a conqueror from public conquest evidence (captures,
eliminations, wars, armies at the border, momentum) well before VP or city-count would trigger a
formal coalition, and that target feeds the same Alliance-forming logic below
(`ai::diplomacy::containment_target`).

**AI** (`crates/ai/src/diplomacy.rs`): across all difficulties, Peace pricing uses the named enemy's danger rather than danger from every war, gives a small value to peeling one member off a hostile Alliance while the ally's war continues, and keeps `plan.rs::peace_would_be_broken` pair-specific.

An Alliance starts at −10. Shared enemies, a common coalition target and protection against a
nearby army can raise its value. The AI weighs those benefits against lost opportunities for war,
the wars each side would join, military readiness, upkeep, existing commitments and bloc size.
It also considers whether the pact helps or hinders the leader. For the full calculation see
`Planner::treaty_score_with_veto` in `crates/ai/src/diplomacy.rs`.

By default Hard charges 5 points per city for shared vision and up to 15 for military passage.
Passage and the security benefit scale with distance to the nearest known city or unit
(100% within 6 hexes, 60% within 10, 30% within 14, otherwise zero). Hard halves the security
benefit because a partner can leave after the protected period. The response saves the signed
contributions to the final score, grouping excess terms under “Other factors”. Diplomacy’s replies list, and a declined offer on the phone’s empire page, give one reason line (`replyReason`) and, behind “How they decided”, a table of the parts in plain names, the grouped ones as “Everything else” (`replyScore`, `SCORE_LINES` in `app/src/diplomaticReplies.ts`; no table when the saved parts don’t add up to the score). A demand that
forces refusal replaces the score with −100.

Offers to us are answered best first against the budget earlier acceptances leave. Refused when the partner is at
≥60% victory progress, has an active betrayal against us, or a non-zero-upkeep alliance cannot be covered for
20 turns of any deficit the upkeep leaves (`TreatyCost::affordable`; zero-upkeep alliances, including those waived by `PlayerView::alliance_upkeep_waived_by` when either side fights a team close to winning or holding victory, are treated as affordable regardless of treasury in `diplomacy.rs::treaty_cost`; with Deals on across Easy, Normal, and Hard, an incoming connected offer carrying at least `20 * current_upkeep` upfront lump-sum Gold also lifts this check for a non-bankrupt empire that is already 20-turn solvent without the new upkeep — see the Deals AI section below). **Against a shared
leader or active rival hold (Hard, 2026-10-07, playtest 8.4; the opt-in active-hold extension `vp_hold_contain_coalition` of 2026-11-30, #607, was removed with its code, retired at 0 in `params.rs`)**: when both teams are at war
with a team counting down, with our diplomatic target, or with the strict public VP leader at 50%
or more (`diplomacy.rs::shared_leader_war`), the 20-turn deficit check for non-zero-upkeep alliances is relaxed to solvency and a non-negative treasury (zero-upkeep/waived alliances remain affordable regardless of treasury; bankrupt or negative treasuries still refuse non-zero-upkeep alliances), the score gains
`leader_war_value` ((leader progress − 40)/2, 0..30), and a partner past 60% is still accepted while
the leader is 10 points further ahead and the partner under 70%. The AI leaves an Alliance
only when leaving is free: partner ≥70% progress, a growing aggressor, a lapsed coalition reason,
or a forecast bankruptcy. War on an ally is reserved for a coalition leader at ≥90%. An AI waits
`ALLIANCE_ACQUAINTANCE_TURNS` (15) before offering; human recipients need no signing treasury (`crates/ai/src/diplomacy.rs::alliance_acquainted,treaty_cost`). **Calls to arms (2026-10-23):** an AI answers each call by
`Planner::call_value` (§5, "Defenders join at once"): `join_war_value(target)` plus 10 per team of the target's side it already fights. `join_war_value` also charges the front the war
would open at home (`inherited_front_cost`: up to 40 for the share of the army near our cities that would be theirs, and 20 or more more when a campaign against someone else is under way). **Alliance war-join bookkeeping (2026-11-30, #592):** `crates/ai/src/threat.rs` counts distinct initiated `war_id`s rather than pairwise War relations so alliance joins do not inflate `wars_declared` or `offensive`. In `crates/ai/src/diplomacy.rs::rival_redeclare_permille`, a war relation is classified as an inherited alliance join (excluding the +250 direct-declaration term) only when an ally on the viewer's side has a War relation with the same enemy and `war_id` on a strictly earlier `effective_turn` (`r.effective_turn < war.effective_turn`). Because `start_war_effects` assigns identical `war_id`, `declarers`, and `effective_turn` to both the direct target and its pre-existing defending allies and `PlayerView` exposes no separate direct-target field, same-turn ties conservatively retain +250 so the direct victim never loses justified redeclaration-risk evidence. The shared settlement scorer discounts a colony's
site value by 40% per travel turn after the first city, up from 10%, so both UI advice and AI
value reaching a city before rival borders close (`core::settlement::analyze_sites_with_travel`,
`ai::civilians::choose_site`).

## Limited wars (Beta, rules 195, #4041, `RuleExperiments::limited_wars`)

Off by default. The rules are in `crates/core/src/limited_wars.rs`, with hooks in diplomacy, the pact, economy, provinces, capture, missions, great deeds, scoring and elimination. Every other game is unchanged.

- **Occupied cities.** `City::owner` is the empire whose army holds a captured city and `City::occupied_from` its legal owner (`limited_wars::legal_owner`). An occupied city has no yields, growth, upkeep, deposits, roads or bases, can't build, buy, be bought or be razed, and an original capital held this way is no VP. It is not one of its occupier's cities wherever cities are counted (`limited_wars::owned_cities`): the prices of Settlers and Alliances, India's network and Diwan, a wonder's required buildings, the Celts' camp upkeep, the Swiss bounty (none for an occupied city), the turn-limit score and both population tie-breaks, the postgame charts, per-empire building limits, and where a ruin's or a kill's Food or citizen goes. It counts for no mission or great deed either, for or against, until a Peace gives it to its occupier: not as a road's end, a finished mission's city, the seat of a Colonia, Diwan, Station or tomb, a Foundry or campless city, or a place to raise a camp or retire a veteran (`limited_wars::owns`, `owned_cities`). A `Conquer` deed still counts the capture itself. The garrison lock stays. Only a city's first capture in a War halves population (`LimitedWars::stormed`). It can't seat a province. A third team at War with the legal owner that takes the city becomes its occupier; the legal owner's own team gets it straight back; otherwise it goes home at the turn's end. The Celts sack it only when at War with its legal owner (`limited_wars::liberates`, `forecast::returns_home`). An empire is eliminated, and a last capital lost, by legal ownership. The Alliances, border deals, Gold, Food and resource deals, offers and calls of a team a settlement ends finish at that same boundary, as does any Peace offer whose proposer fell or whose cities just moved (`diplomacy::tidy_after_settlements`).
- **Settlements.** `Order::ProposeSettlement { to, cities }` is a Peace offer in the ordinary Peace slot, with Deals on or off. Listed occupied cities become the holder's; every other occupied city between the two teams goes home. A listed city nobody occupies goes to the proposer: it must be known to them and not be a capital, and the Celts can't ask for one (they sack). It loses its Walls if a Mongol gets it. A plain `ProposeTreaty` Peace returns everything and can't carry Gold, Food or resources while cities are occupied. The offer is a snapshot (`Settlement::claims`): if a city changes hands first, even during the turn the offer is sent or declined, it lapses with no cooldown. A plain Peace follows the same rule. So does the offer of an empire that has fallen.
- **Weariness**, per War and side: `min(100, 3 x turns + 4 x units lost to that enemy + 15 x (cities they occupy or destroyed))`, or 100 when every city is occupied and that enemy holds one of them. A unit counts once for each enemy team that had a part in killing it: garrisons and supporters lost to a storm of their city and aircraft lost in its hangar included (`limited_wars::note_loss`, `note_hangar`, counted by `record_losses`). An aircraft shot down before its base falls counts only for whoever shot it down. A city sacked or bombarded away is its legal owner's loss, whoever's army held it (`note_destroyed`). Losses on the turn War is declared count, and a War with a fallen team ends. An empire loses `city Gold x highest weariness / 200` a turn ("War weariness" in the Gold breakdown). The Inca, who use no Gold, feel only the deadline.
- **The deadline.** At 100 on either side Peace is announced (`Event::WarWearied`) and comes at the end of the second full turn after. Each side keeps what it held at the announcement and still holds, less anything its own open offer gives back. So near the end the peace table reads the cities as they would stand then, before the announcement too, if time alone brings it while an offer made now could still be open (`WarFront::due_turn`). An open offer stands until the War's own last turn (`limited_wars::answer_by`); declining it lets its holder keep those cities (`ClaimView::waived`), and an AI leaves such an offer unanswered rather than decline it (`settlement.rs::settlement_left_open`). No Peace can be offered on the last turn (`last_turn`): nobody could answer it. The clock waits while either side holds its victory target (an announcement reads the holds from before that turn's Peaces move any city), but not once a won game goes on (One more turn). The announcement clears the pair's Peace cooldowns and none start while it runs.
- **Conquests.** For 20 turns, each foreign city annexed, sacked or bombarded away is 1 point, none for destroying your own team's city under occupation (an ordered Raze of a city already annexed adds none), 2 for an original capital, and 1 more if it was asked for and never occupied. At 3 the team is the coalition pact's target, after a team near victory and before a mere VP leader (`pact::pact_target`). An AI of any difficulty pledges at once if its team has met that conqueror and one of its cities is under 16 tiles from one of theirs (`PactView::neighbour`, `limited_wars::within_reach`, `runaway.rs::coalition_pledge`). The peace table counts the points still remembered when the Peace would take effect (`ConquestView::at_signing`, `at_answer`).
- **Order at the boundary.** Diplomacy, then settlements and eliminations (`limited_wars::settle`), then the single scoring and victory pass.
- **The AI** (`crates/ai/src/settlement.rs`) values a city at `10 + population`, 30 more for an original capital. It signs when the terms are no worse than what the deadline would leave it (each conquest point from 3 up costs 25 city value, `POINT_COST`), with up to 20 points of give for its own weariness. When offering, it volunteers no conquest that would reach 3 points unless that wins by the last capital (`best_settlement`, `last_capital`). It never signs away its own or a teammate's last city that waiting would save, nor makes any rival the last team with its capital, unless waiting for the deadline would lose the whole team or the game too (`accepts`, `cityless`, `last_capital`). It plays its other Wars out both ways, turn by turn: unpaused deadlines are certain, a treaty it signed or offered may still fall through, and a rival's capital held by another rival may change hands any turn (`paths`, `fate`). Conquests its other Wars may still bring count towards the 3 (`committed`). The first living AI of a team answers and offers settlements for all of it (`settles_for_team`). It makes none with a team holding its victory target, nor on Hard with a runaway leader unless a city its team owns, a teammate's included but not one it only occupies, is about to fall to more than the team's defenders beside it (`settlement_vetoed`, `team_collapsing`). It offers from 30 weariness on either side, or sooner when it has lost a city and is the weaker, and from 60 of its own when no city is occupied. With no city occupied, a side at 60 weariness signs any Peace that asks nothing of it, a gift included (`settlement_answer`, which the price quotes also use); any other Peace carrying Gold, Food or resources is priced as an ordinary deal. The app shows the peace table while a city is occupied, or in a game without Deals, and the ordinary deal table otherwise (`limitedWars.ts::settlementFront`).

A slain occupation garrison without relief returns the city to the legal owner before settlement (`occupation::return_unrelieved`, rules 197). Ownership terms are checked against the changed map. No conquest points are awarded. The first capture still counts for population loss in this war.

## Commercial roads (rules 176, #3377)

The 3D map shows your own deliveries and passing caravans on road links your team sees now, including other empires sharing Food and trading with one another. Each foreign shipment comes from the sender’s forecast. The full player view carries only the visible stretches, direction, era and a rough traffic rate. It omits the parties, goods, exact amounts and any stretch in fog (`caravans::Traffic`, #3947). This changes no delivery.

A commercial path uses linked road tiles. Unowned land and territory at peace with both parties allow goods through without Open Borders. Every tile owned by an enemy of either party closes, even if empty. Hostile military units also block the road tile they occupy. An alternate open path keeps the connection. This grants no unit passage and does not change Industry’s Production corridors (`roads.rs::CommercialSight::components`, `connected_unblocked`).

Standalone Trade and economic terms on treaties require a route, except that Peace can carry lump Gold without one. Treaty offers without economic terms and direct `GiveGold` gifts do not require roads (`diplomacy.rs::requires_route`). Offers and acceptance use known routes, and resolution rechecks the actual map.

Gold and strategic trade can use any city at either end outside resistance, razing and unannexed outposts (`roads.rs::commercial_connected`). Food must reach the actual supplying network. When the last route closes, recurring trade pauses and the term continues to run. Reconnection allows remaining deliveries. Direct war between trading partners cancels the contracts. Suspended strategic leases still reserve the supplier’s exports (`resources.rs::exportable_spare`).

You are told whether your own running deals arrive (user, 2026-12-28, #3695). The true map is read once, on the state the turn starts from (`core::deal_start::DealStart`, carried only by the copy a view or a plan works on): supply, Gold and Food forecasts drop what doesn’t arrive, `SupplyView::undelivered` lists the missing goods by seller and `DiplomacyView::blocked_partners` the partners no open road reaches. Neither says what blocks the road, whose it is or where. A plan is then judged by that result and by the roads you know, never by the true map again, so trying orders out can’t find the blocked road: a plan also sees no farther than the turn’s start does (a bought tile shows nothing new). When several of your networks could take or send the Food, the total is the true one but the cities follow the roads you know, or any road city when those don’t explain it. A Gold deal shows both sides what is really paid, the payer’s Production sent to its other cities left out. New offers (`commercial_partners`), the checks on them and other empires’ deals still use the viewer’s known roads, and turn resolution is unchanged. The offer table limits what you can send to what you have and what the roads you know allow (`spare_supply`, `exportable_food`, `offer_gpt_cap`). Accept (its action’s `blocked_reason`) checks only the roads you know, so a deal can still fall through at turn end if a shipment is missing.

## Deals (rules 61, behind GameSetup::deals)

Sam approved the first slice of "more ways to deal with other empires than war or peace" on 2026-11-25. Everything here
needs `GameSetup::deals` (serde default false, omitted when false); off, each deal is refused with
`diplomacy::DEALS_OFF` ("Deals are off in this game") and nothing else changes: simulations with `--proxy-start war` (every other simulation has deals on), the hill climb, old saves,
tapes and fixtures serialize and resolve exactly as before. The app turns it on for new games. `DiplomacyView::deals`
says whether it is on.

- **Food in offers (rules 176, #3370).** `Order::ProposeTreaty` and `PeaceProposal` carry signed `food_per_turn` (up to 999 Food each turn for 30 turns, `diplomacy.rs::MAX_DEAL_FOOD`, `FOOD_DEAL_TURNS`). Positive means the proposer delivers Food, negative means the proposer asks for it. `DiplomacyState::food_deals` stores the contracts. Sellers can commit their own surplus after covering domestic shortages, including Food normally retained for growth. A pending Peace offer reserves Food on the route that would open after signing. One member of a team must be able to accept the whole offer over a connected road. The quote is the delivered amount. Only the domestic shared portion earns a transport bonus. Retained Food sells one for one. A sale cannot force extra domestic sharing. The supplier needs a road from the source city that is safe for both parties. If the buyer switches to Tomb work or Egyptian construction, contracted deliveries still leave the seller. Cities that cannot grow discard their share and cannot turn it into construction. A smaller harvest can reduce deliveries without changing a separate Gold payment. `DiplomacyView` shows `commercial_partners`, `exportable_food` and signed `effective_food_transfers` (positive for imports). For a running deal, buyers see how much Food arrives. The seller's harvest, orders and other sales stay private. A new offer is forecast at the agreed amount over known routes. Imports cannot be resold or earn a second transport bonus (`food.rs::exportable`, `effective_food_transfers`).
- **Counter-offers (rules 178, #3450).** There is no counter order. `Order::ProposeTreaty` to an empire whose own offer to you
  is open is a counter-offer: at the boundary it replaces theirs (`Event::ProposalInvalidated`, reason `diplomacy::COUNTERED`,
  "A counter-offer replaced it", no cooldown) and becomes the one open offer of the pair. It may change the treaty as well as the
  terms. If the counter is illegal when it resolves, their offer stays open.
  The coalition's Alliance offers (`rivalWin.ts`, `coalition.rs`) leave out an empire whose own offer to you waits. Your own open offer still blocks a second one from
  you. An AI answers a counter yes or no like any other offer and never counters back; two humans can keep countering. The AI
  pays Gold for Peace or a Trade, never for Open Borders or an Alliance, so asking for Gold there is refused.
- **Gold in offers.** `Order::ProposeTreaty { to, kind, gold }` and `PeaceProposal::gold` (both omitted when 0) apply to
  Peace, Alliance and Open Borders offers. Positive: the proposing empire pays that much Gold to the accepting empire;
  negative: the accepting empire pays |gold| to the proposer. At most 999 either way (`MAX_DEAL_GOLD`). Checks
  (`check_order`): the proposer must afford a positive amount now (`afford`, "This offer costs N Gold; ..."), and the
  accepting player must afford an asked amount now ("Accepting this offer costs N Gold; ..."). At resolution
  (`resolve_boundary`, after the turn's purchases), when the treaty would take effect, the payer must still have the
  Gold; if not, the offer ends with `ProposalInvalidated` reason "<Faction> could not pay N Gold" and nothing is signed.
  Otherwise the Gold moves and `Event::GoldGiven { from, to, amount }` follows `ProposalAccepted`. A Peace pays only when
  the Peace is made. `DiplomaticAction::cost` quotes the Gold the ordering empire would pay (an accept of an offer that
  asks for Gold). Deal Gold moves after income, so it is not part of this turn's Swiss interest.
- **Gold per turn (GPT) in offers.** `Order::ProposeTreaty { to, kind, gold, gold_per_turn, food_per_turn, resources }` and
  `PeaceProposal::gold_per_turn` (omitted when 0, at most `MAX_DEAL_GPT = 999` either way) commit a **30-turn**
  per-turn transfer (`data::GPT_DEAL_TURNS = 30`, raised from 10 in rules 107 / #1008; stored as `ActiveGptDeal` in `DiplomacyState::gpt_deals`, validated
  in `validation.rs` for distinct known empires and positive bounded amount/duration, and exposed for the viewer's team
  in `DiplomacyView::gpt_deals`). Solvency cap (`diplomacy::available_gpt`): outgoing GPT cannot exceed the payer's
  positive net Gold per turn (checked at proposal, acceptance, cumulative same-turn orders, and boundary resolution).
  Active GPT deals appear in `economy::player_income` via `economy::effective_gpt_transfers` and settle during
  `cities::process_cities` into each empire's net Gold before `pay_gold` runs, capped by each payer's available funds
  after upkeep in deal order (so payer and recipient always move the exact same amount, zero Gold is minted on
  insolvency, and incoming GPT offsets recipient upkeep before bankruptcy is checked), then decrement `turns_left` and
  expire at 0. Active GPT deals cancel immediately if **War** breaks out
  between the two teams or either empire is **eliminated**. **War-default betrayal (rules 107, #1008):** declaring War
  on a team to whom you currently owe active net GPT (`diplomacy::owes_gpt_to`) records a visible 20-turn `Betrayal`
  (`diplomacy::record_gpt_war_betrayal`, `Event::AllianceBetrayed`, flagged on `DiplomaticAction::betrayal` via `betrays_in`).
  The AI (`crates/ai/src/deals.rs`) values GPT at an **80% discount rate** (`GPT_DISCOUNT_PERCENT = 80`), tracks cumulative same-turn
  commitments (`Planner::gpt_committed`) across incoming responses, outgoing offers, and projected funding, and preserves
  visible `gpt_deals` during search determinization.
- **Strategic resource supply leases & standalone Trade (rules 107, #1008).** `TreatyKind::Trade` allows standalone
  deals between met living teams not at War (requiring at least one non-zero Gold, GPT, Food or resource term; no diplomatic-state
  change; 5-turn `DEAL_OFFER_COOLDOWN_TURNS` on rejection). `Order::ProposeTreaty::resources` and `PeaceProposal::resources`
  (`Vec<ResourceTerm>`, omitted when empty, at most `MAX_DEAL_RESOURCE = 99` either way) lease strategic resource supply
  for **30 turns** (`data::RESOURCE_DEAL_TURNS = 30`, stored as `ActiveResourceDeal` in `DiplomacyState::resource_deals`
  and exposed for the viewer's team in `DiplomacyView::resource_deals`), usable standalone or bundled into a treaty with a commercial connection. Both empires must have revealed the resource, and the supplier must have sufficient own `exportable_spare`
  (imported supply cannot be re-exported; cumulative same-turn and pending outgoing proposals are checked). `resources::supplied`
  applies `resources::effective_resource_transfers` capped at each supplier's deposit supply in insertion order
  so supply is never minted, and `SupplyView::supplied` lists active imports and exports. View-only
  `DiplomacyView::effective_resource_transfers` exposes those same signed per-counterparty deliveries
  for the viewer (`(counterparty, resource, +delivered | -delivered)`, omitted/empty when deals are off).
  Active leases decrement at each
  turn boundary, cancel immediately on War or elimination, and refresh `resources::update_supply` after
  `diplomacy::resolve_boundary` so expiry/cancellation naturally idles newest users. `DiplomacyView::spare_supply` exposes
  each met living empire's `exportable_spare` for mutually revealed strategic resources when deals are on.
- **Atomic lease renewal & 5-turn expiry warnings (rules 185, #3691).** Active strategic resource leases with
  `1 <= turns_left <= LEASE_RENEWAL_WINDOW` (`5`) during planning can be renewed atomically between the exact same
  supplier and buyer without requiring duplicate export capacity: `resources::renewable_exportable_spare` evaluates the
  supplier's exportable supply as if those expiring `(supplier, buyer, resource)` leases were replaced (still capped
  by the supplier's current deposits and domestic usage, so pillaged mines or other buyers' leases are
  never over-committed). At boundary resolution (after `turns_left` decrements by 1, so planning `6 -> 5` is outside
  the window and only `1..=4` remain eligible), `add_deal_resources` replaces the pair's expiring `(from, to, resource)`
  leases (shortest-`turns_left` first) up to the new lease amount while deals are settling so ordinary spare stays
  available to concurrent acceptances and no intervening deal can rely on uncontracted phantom imports. Once all deals
  in the boundary pass have settled, any `exportable_spare` still remaining on a supplier restores those replaced
  expiring leases (longest-`turns_left` first, in settlement order, never exceeding live `exportable_spare`), so failed
  acceptances leave ordinary spare intact for the renewing buyer and no settlement order can over-commit a supplier or
  reverse priority. `DiplomacyView` exposes `renewable_import_spare` and `renewable_export_credit`
  (omitted when empty) for pairs with expiring leases. After `update_supply` at the turn boundary,
  `diplomacy::emit_expiring_lease_warnings` inspects actually-delivered transfers (`effective_resource_transfers`) so
  blocked or empty contracts never warn, and emits team-private
  `Event::ResourceLeaseExpiring { player, from, resource, amount, turns_left }` when a delivering lease reaches `5`
  turns left and letting all leases ending within `<= 5` turns lapse would leave the buyer short of current demand
  (including Industry Munitions/Machines demand).
- **Open Borders** (`TreatyKind::OpenBorders`, no upkeep, no breach cost). Offered and accepted only between two teams
  that have met, are at Peace (not War, not Alliance) and don't already have them. State:
  `DiplomacyState::open_borders` (team pairs, lower id first; omitted when empty); public in
  `DiplomacyView::open_borders`. Accepting emits `ProposalAccepted` (then `GoldGiven` if any) and
  `Event::BordersOpened { a, b, effective_turn }`. Effect: `GameState::passage_allowed` (and its mirror
  `PlayerView::passage_allowed`) let a unit enter land of a team it has Open Borders with; never
  barbarians. No vision, no war duties.
- **Open Borders end** (`Event::BordersClosed { a, b, effective_turn, reason }`, public) when either side orders
  `BreakTreaty { with, agreement: Agreement::OpenBorders }` (free, no betrayal, next turn; "No Open Borders to end"
  otherwise), when the two go to War by any path (surprise war, boundary declaration, defenders joining, calls answered)
  or sign an Alliance (which includes passage), or when a team is eliminated (`close_lapsed_borders`, run after
  `declare_surprise_wars` and at the end of `resolve_boundary`). Units inside stay, like units left in former allied
  land (not expelled; closed-land limits apply). Closing borders does not change the relation's `version`.
- **Gifts:** see `turn-and-orders.md` "Co-op Gold gifts": with deals on, Gold may go to any met empire not at War.
- The one-diplomatic-order-per-other-team-per-turn rule holds for all of it.
- **View:** with deals on, `DiplomacyView::actions` adds, per other living team, `ProposeTreaty{kind: OpenBorders,
  gold: 0}` and `BreakTreaty{agreement: OpenBorders}` with their `blocked_reason`; Gold amounts are the client's to set.
- **UI** (`app/src/ui/DiplomacyPanel.tsx`, `app/src/celebrate/DealTable.tsx`, `app/src/ui/QuickTradeView.tsx`, `app/src/deals.ts`; Gold terms only when `DiplomacyView.deals`), redesigned 2026-12-04 on Civ 6's leader screen and deal table. Diplomacy has three tabs: **Empires** (inbox, then the open empire's leader screen), **Quick deals** (a grid of every met empire × Open Borders, Peace, Alliance, each cell the AI's price from the quote below; an Alliance that asks no Gold shows its upkeep instead, and beside a Gold price the upkeep is a note (`quickTrade.ts::TradeRow.upkeep`), clicking a price opens the deal table at that price; while that empire’s offer to you is open, this and Make a deal open the answering table instead, a price as a counter-offer) and **Relations**. In Quick deals, **Sell** and **Buy** compare prices for the chosen quantity of a strategic resource or Food a turn over 30 turns. Propose queues that quantity and Customize opens the same terms. Sellers see their own Food limit per partner. Buyers ask for a price without seeing the seller’s harvest. The leader screen lists "What X would agree to now" (one price per agreement that can be offered, same cells as Quick deals), then **Make a deal** (primary; opens the deal table on the first agreement they would accept, else the first that can be offered), **Give Gold** (opens `RivalGift` in place: a met empire not at War, a gift to the team's first living member), Close borders or Leave the Alliance, then Declare War below a rule. Offers the core blocks are one muted line, "Not now: Alliance, Open Borders. <reason>". The **deal table** (full-screen plate, `diplomacyTakeover` mode `deal`) has agreement chips (a chip that doesn't fit says why: "Already at Peace."; a reason three or more chips share, such as "At War: make Peace first.", is said once under the row instead, `dealDraft.ts::kindReasons`; the phone page says every reason once under its chips), the treaty's definition and consequences (wars an Alliance joins, its upkeep, the war a Peace ends), two sides "You give" / "X gives" with Gold, Gold a turn, Food a turn and strategic resource terms (a term sits on one side only; a new term on your side starts at what you can spare, at most 50 Gold or 5 a turn), the treasury forecasts (paying more than you can disables Propose deal with the limit in place), and a live verdict from the AI quote for exactly these terms, including Food and strategic leases ("The Mongols would accept these terms now." / "The Mongols want more. They accept if you pay N Gold." / won't agree at any price right now, with the engine's reason when it gives one / won't answer / "The Mongols answer for themselves: a player leads them."; the people is the plural subject, `dealDraft.ts::dealSubject`, native `deals.rs::deal_verdict`; Gold terms appear only when both sides use Gold, else "They want Gold for these terms, but you can't give Gold to the Inca."). The primary button follows the answer: Propose deal when they accept, What would it take? when they want more, neither when they refuse. The phone page (`mobile/pages/race/DealPage.tsx`) shows What would it take? only when they want more and you have the Gold, puts each forecast under its term, and calls the button Offer deal. A price they refuse or won't answer is plain text, not a button. **What would it take?** sets the lump Gold to the quoted price; **Propose deal** queues `ProposeTreaty` with the terms (`withDealTerms`) and replaces any order queued to that empire, which the table says first. An incoming offer (any treaty) opens on the **answering table** (`diplomacyTakeover` mode `offer`): what each side gives, what the treaty means for you, then Accept, Counter-offer, Decline and Decide later. Counter-offer turns the same card into the editable deal table under "Your counter-offer to X", with Send counter-offer and Back to their offer; the filled button is What would it take? when they want more, Send counter-offer when they would accept or a player answers, Back to their offer when no terms work. A queued order (offer, gift, Accept or Decline of an incoming offer, answer to a call to arms) replaces its
  button with one ready line and a separate Cancel ("✓ Open Borders offer: sent when you end the turn. You ask 40 Gold. Cancel"; "Accept Peace: happens when you end the turn."), `ui/QueuedDiplomacyLine.tsx` used by `Action` in `DiplomacyPanel.tsx`, `AnswerRow.tsx` and `GiftControl` in `GiveGold.tsx` (2026-11-27), so a second click cannot silently take the order back; Cancel takes focus when the order was just queued. An incoming
  offer's headline and For-you terms carry both lump-sum Gold and 30-turn Gold/turn ("Switzerland asks 40 Gold for Peace", "… offers Peace and 5 Gold/turn (30 turns)"); the turn button and the advisor name it by kind
  (`turnFlow.ts::offerDecisionLabel`: "Open Borders with X: your units may enter each other’s land · asks 40 Gold ·
  answer by turn N"). Open Borders are drawn as emblem plus word, like Peace, on every surface (panel row, rivals
  table, report lines): `TreatyEmblem kind="OpenBorders"` is Peace's ring with a two-way arrow in place of the star.
  The report says "Open Borders with X begin.", "X closed the borders." (or "Open Borders with X end: War."), "You
  gave Sparta 40 Gold for Open Borders" (a `GoldGiven` right after a `ProposalAccepted` with Gold), and an offer line
  reads "Peace offer from Sparta · they ask 40 Gold · answer by turn N" ("… to Sparta · they answer by turn N" for one you sent, "Sparta asks 40 Gold · answer due by turn N" between two other empires). App passage (`diplomacy.ts::canEnter`, used by routes, reach and the unit card) honours
  `open_borders`; cities stay closed. Closing borders ends no pending offer (`endsOffers`), and the same treaty with
  other Gold counts as the same offer (`sameDiplomaticAction`). New local games and online rooms set `deals: true`
  (`lobby.ts`, `staging.ts::configFromLobby`, `StagingConfig::deals` in `crates/wasm/src/host/staging.rs`); a loaded save
  keeps its own setup. Polish from live play (2026-11-25, all from the view and the session's turn reports, no core
  state; `app/src/offerStatus.ts`): while your offer to an empire is open, your other offers to it read, where
  they would stand (above Give Gold), "Not now: Alliance, Open Borders. Waiting for Athens’ answer to your Open Borders offer,
  due turn 6." in place of core's "You already have an open offer with them" (their offer to you blocks nothing: yours would be
  a counter-offer, and Quick deals' one-click resource offer says "Ends their Alliance offer to you", `endsTheirOffer`); our offer they declined, let lapse or that was
  invalidated shows on their row for 5 turns ("Declined your Open Borders offer · turn 5", "Didn’t answer your …",
  "Your Peace offer ended: War was declared · …"; `recentOfferOutcomes` over `reportHistory`, so only this session's
  last 20 turns) until you have the same offer open again (on the desktop empire row and the phone’s empire page a declined Alliance also says why, `replyReason` through `recentOfferOutcomes`; the phone folds its score under that, `replyScore`); with a diplomatic order toward an empire queued, each other
  action button says "Replaces your Open Borders offer" under it (`replacesText`). A treaty taking effect for the
  viewer's team (`ProposalAccepted` naming it, then any `GoldGiven`) plays a moment card (`moments.ts::treatyMoment`;
  no kicker, the title "Open Borders with Athens" names the event): our crest, the treaty emblem and their crest, the
  one-line rule, the deal Gold in green "+40 Gold from Athens" or red "−40 Gold to Athens" ("Your teammate: " first
  when it was the teammate's) with the treasury counter tick. Peace and Open Borders are the small notable card; an
  Alliance is the framed major card and adds its upkeep in red, "Upkeep −3 Gold a turn" ("No upkeep for now" when waived) (`allianceTerms`: one per viewer city,
  minimum one, as Diplomacy prices it); on the phone it is a strip, where the deal Gold and any upkeep due replace the one-line rule (`mobile/moments/PhoneMoment.tsx`); its sound is the `vpGained` feel call voiced by the card's tier (`sting.notable`, `sting.major` for an Alliance). Tour:
  `app/e2e/tour/deals.spec.ts`.
- **Native iPhone client** (2026-12-21, `plans/native-client.md`): the deal table, the coalition's call and the Score ledger are ports of the web's, not new rules. The logic lives in `crates/client/src/{deals,coalition,ledger}.rs` and its wording matches `deals.ts`, `dealDraft.ts`, `rivalWin.ts` and the ledger's; `app/src/client.wasm.test.ts` checks the two against each other. Not yet on native: the Quick deals tab, a Counter-offer button (#3456, parked; Make a deal while their offer waits sends one, and the deal page says "Sending a counter-offer ends their offer."), goal controls and online games' quotes.
- **AI** (`crates/ai/src/deals.rs`, wired into `diplomacy.rs::plan_diplomacy`; every scripted difficulty unless noted,
  only when `DiplomacyView::deals` is on for Gold/Open Borders). "Losing" a war (`deals.rs::losing_war`): an enemy army
  presses one of our cities (`endangered_by`), a city is collapsing, our side's public army is at most 70%
  (`LOSING_PERCENT`) of theirs. "Winning"
  (`deals.rs::winning_war`): our side's public army is at least 150% (`WINNING_PERCENT`) of theirs, none of our cities
  is in danger.
  - A losing AI's Peace offer pays 20% of its free Gold, at most 200 (nothing if that is under 20); on Hard, `deal_gold`
    never dips below a live held Swiss VP hoard (`SWISS_HOARD_GOLD` plus any turn deficit). It pays for a Peace it is asked to
    pay for while losing (up to a third of its free Gold, at most 300; when answering a freshly-arrived incoming Peace
    proposal created last turn, `created_turn + 1 == turn`, across Easy, Normal, and Hard, `deal_response_with_veto`
    allows a 1-turn drift grace of `10%` [min `2` Gold, never exceeding liquid `deal_gold`] on `truce_cap`, `price/20`
    [min `2` Gold] on winning tribute, and `+5` on the base score, and `wants_peace_why` counts 1-turn-old
    `remembered_threats` within 3 tiles of own cities at `15` each in `home_pressure`, #2239), or on Hard when fighting 2+ living rivals and
    buying peace with a secondary rival (`pragmatic_two_front_tribute_ok`: 0 GPT, not `winning_war`, not the routed
    plan's war target, up to `two_front_truce_cap`: 25% of free Gold above `deficit_reserve` and any held Swiss hoard,
    at most 200, 0 while bankrupt; strategic vetoes are never overridden). On Hard, `diplomacy.rs::severe_war_reversal`
    also reassesses Peace when heavily outnumbered (`war_balance <= 55%`) with advancing enemy units within 8 hexes
    outweighing local own units (or endangering/collapsing a city) and no strike or counterattack on a damaged city,
    adding a `+25` `"war reversal"` peace term when not already `endangered_by` while preserving runaway, VP, operation,
    forecast-capture, and counterattack protections.
  - A winning AI asks 25% of the smallest public treasury among the enemy team's empires, at most 250 (no price under
    20): its own Peace offers carry that ask, and it refuses a Peace that pays under half of it (it must still want
    Peace: with no plan, an army at 130% of the enemy's or more wants Peace only to leave a coalition's war).
  - There is no cap on simultaneous wars and no consolidation of secondary fronts: the opt-in `multifront_war_cap` (2026-11-30, #608) was removed with its code and is retired at 0 in `params.rs`.
    - **Remaining vetoes:** secondary-front consolidation still respects countdown holders (`rival_hold_of`, bonus 0),
      a primary `diplomatic_target` with no stronger/urgent other enemy (bonus 0), Sparta follow-up/chain cities,
      `leader_peace_continuation_value` (when not endangered by `other`), an active routed plan targeting `other`, an
      active positive-value campaign, a live forecast city capture, Hard's counterattack on a damaged nearby city,
      `persist_conquest`/`strike_against`, `primitive_persist_siege`, and (when deals are on and the dominant army
      still clears `winning_war` overall) refusing unpaid Peace below half its tribute ask.
  - Gold paid to the AI adds a point of treaty score per 10 Gold; it never pays for an Alliance or for Open Borders. When an incoming positive-upkeep Alliance would otherwise fail the AI's 20-turn deficit runway (`TreatyCost::affordable`, non-bankrupt and already solvent over 20 turns without the new upkeep), across Easy, Normal, and Hard with Deals on, upfront lump-sum Gold of at least `20 * current_upkeep` (a public floor revealing no private income; promised GPT, Food, and strategic goods do not lower this cash floor) lifts the affordability veto without the +50 unaffordable surcharge and still credits full deal value once in both live responses and "What would it take?" quotes (current-turn forecast; disconnected pairs, moneyless Inca pairs, bankrupt or already-insolvent empires, and games with Deals off still refuse this cash-funding rescue, while Hard's shared-leader exception still applies independently).
  - Gold its open offers may still pay is held back from the turn's purchases (`Planner::gold_left`), as is Gold it
    agrees to pay.
  - Open Borders: offered and accepted when a known city of the partner lies between one of ours and a known city (within
    20 hexes) of a team we are at War with or our diplomatic target, and the partner is no threat: not the strict VP
    leader or our top threat, no army stronger than ours within 10 hexes, no military unit within 5 hexes of our
    cities. A harmless partner that pays for them is accepted anyway. Ended (`BreakTreaty`) when the partner becomes a
    threat with a margin: the strict leader at half its target or our diplomatic target, an army 25% stronger nearby,
    or three military units within 3 hexes of our cities.
  - Coalition Gold (Hard only): every fifth turn, a solvent AI (positive income, not bankrupt, and not a moneyless Inca empire) gives 10% of its Gold
    above its reserve, 10 to 50, to the weakest met partner at War with the leader it fights itself
    (`shared_leader_war`), or an ally at War with its diplomatic target (`Order::GiveGold`), filtering to a specific living
    recipient player who uses Gold (core's `gifts.rs` checks the specific giver and recipient player, unlike team treaties
    which check the proposing player and every living member of the recipient team). It skips any team its own
    declarations put at War with it before gifts resolve: a surprise war (from Peace) starts this turn, before
    `GiveGold`, and draws the target's allies in; a breach or other boundary declaration does not block that turn's
    gift, nor does a declaration that core drops because an earlier diplomatic order to the same team took that
    team's one slot (`chosen_orders`) (#1454).
  - **Moneyless Inca deal legality & barter (`no_gold_rules`, #1406 / PR #1408, rules 184 / #3691):** for outgoing team treaties,
    `offer_terms` returns `(0, 0)` and `plan_trade_offers` skips Gold/GPT terms whenever
    the AI proposer itself (`no_gold`) or any living member of the target team (`team_has_no_gold`) uses no Gold, matching
    core's `diplomacy.rs` `INCA_NO_GOLD_REASON` rule; 0-Gold wartime ally resource aid and non-Gold barter (`plan_barter_buy_order`:
    spare strategic-for-strategic swap or surplus connected Food-for-resource swap with `gold = 0, gold_per_turn = 0`) remain legal
    so Inca can acquire Oil and other needed supplies. For coalition gifts
    (`plan_coalition_gift`), `Order::GiveGold` targets a specific player, so a moneyless proposer skips gifting and Gold-using
    proposers filter out living moneyless players when picking a recipient.
  - **Food and commercial roads (rules 176, 185).** The AI looks for connected partners. It can offer 2 Gold per turn per Food needed by cities on roads facing starvation. It avoids another purchase during an active import deal and values incoming Food at the starvation premium up to `food_need()`, plus (only when the actual proposer or AI itself is a moneyless Inca empire via `no_gold_for_food_barter`, never granting growth-Food GPT to a Gold teammate on a mixed team) a modest growth value for connected cities (`TRADE_INCOMING_GPT_PERCENT` = `21` lump Gold per Food/turn, strictly below outgoing Food's `30` cost, capped after existing incoming Food imports so zero arbitrage exists while enabling Inca Food-for-Oil barter; incoming Food can credit outgoing 30-turn strategic resource leases as well as outgoing GPT, never lump cash). Sales use the connected export limit and strategic-resource seller checks (`crates/ai/src/deals.rs::food_need`, `food_terms_value`, `plan_trade_offers`).
  - **Strategic resource leases & standalone Trade AI** (`crates/ai/src/deals.rs`, #1037 / PR #1040, rules 185 / #3691, gated behind
    `DiplomacyView::deals`, so `deals: false` simulations and pins are unchanged): values 30-turn resource leases from
    `supply_value::own_gain_cached` / `own_loss_cached` (and `resource_renewal_buy_gold` for expiring imports within `LEASE_RENEWAL_WINDOW`) with a strict `bid < ask` spread (marginal bid `40` Gold/PPT capped at
    `240`/unit, `0` for unwanted surplus or after pending/same-turn accepted buys in `resource_bought_committed`; ask
    `max(50, 50 * own_loss)` per unit, `85%` for peaceful allies, `0` for warring-ally aid; refused to threats,
    runaway leaders, betrayers, and enemies of our living allies), reading exportability from core
    `DiplomacyView::spare_supply` plus `renewable_export_credit` minus pending/same-turn `resource_committed`. Proactively scales multi-unit bids (up to `3` Oil in Industry when Factories demand Oil and sellers hold spare) and proposes renewals for expiring incoming leases within `5` turns. Standalone `TreatyKind::Trade` uses an
    asymmetric `70%` incoming / `100%` outgoing GPT spread (`trade_gpt_value`: `21` vs `30` lump Gold per GPT) and
    applies `loan_allowed` to any lump-Gold outlay exceeding valued inbound goods. Active invasion targets
    (`deals.rs::is_active_invasion_target`, covering routed war plans, offensive `Operation` targets, active
    `Campaign`s, `diplomatic_target`, and peacetime `strike_against` / Sparta expedition targets; Refs #3463) are refused
    lump-Gold loans (`loan_allowed`), outgoing-GPT standalone `Trade` deals (`deal_response_with_veto`, shared with
    `suggest_deal_gold` quotes), Hard coalition `GiveGold` gifts (`plan_coalition_gift`), and proactive trade buys
    (`plan_trade_offers`). Proactively (`plan_trade_offers`,
    honoring `offer_slot_open` for human teams), the AI sends free spare supply to warring allies lacking it (skipping
    any resource for which this donor already has an active paid or free lease in its own visible
    `DiplomacyView::resource_deals` — `amount > 0`, `turns_left > 0` — to a living member of that ally team, so
    import-only allies whose public `spare_supply` stays `0` under the no-re-export rule do not receive repeated free
    leases every 5 turns; initial aid, gifts of other unleased resources, paid trades, and renewal once the active
    lease expires are preserved; #1700 / PR #1746), buys 1 needed unit when short, and periodically (every 3 turns)
    offers to sell spare units to non-threats lacking them (#1884 / PR #1887): eligible buyers are ranked by lower VP
    standing, then greater hex distance (`nearest_known_city_pair`, with unseen empires treated as farthest), then
    `TeamId`; buyers that cannot cover the lump-sum ask are offered a 30-turn GPT lease at
    `ceil(ask / trade_gpt_value(1))` GPT (when bounded by `1..=MAX_DEAL_GPT` and the buyer's public economy proxy
    covers it); and multi-unit surplus is spread across distinct buyers with at most one trade offer per buyer per
    3-turn window.
  - The proxies (`proxy_playbook/` v6–v8, sim benchmarks; deals are on except with `--proxy-start war`) still decline Open Borders, offers that ask
    them for Gold, and resource leases.
  - **"What would it take?" quote** (`crates/ai/src/deals.rs::suggest_deal_gold`, `suggest_deal_gold_with_resources`, `suggest_deal_gold_with_food`,
    `crates/wasm/src/lib.rs::suggest_deal_gold`, `suggest_trade_gold`, `app/src/ui/dealQuotes.ts`): read-only valuation
    query against the AI recipient's own fogged `PlayerView` (never mutates brain or game state). It takes the offer's
    30-turn Gold a turn (positive: the sender pays; treaty deals count 1 Gold a turn as 24 lump Gold via
    `gpt_lump_equivalent`, while standalone Trade uses `trade_gpt_value`) and binary-searches the lump Gold at which the
    AI accepts, so the deal table's verdict is exact for the terms on it **this turn**. The AI answers the sent offer from its view on a later turn (next turn for Hard), so the answer can differ: its own purchases and the battles of the turn in between change its treasury and war balance, and a Peace it pays for is capped at a share of its free Gold (`truce_cap`). For freshly-arrived incoming Peace proposals (`created_turn + 1 == turn`), `deal_response_with_veto` applies a small 1-turn drift grace (`10%` / min `2` Gold on `truce_cap` capped at liquid `deal_gold`, `price/20` / min `2` Gold on tribute, `+5` base score) and `wants_peace_why` counts 1-turn-old `remembered_threats` (`15` each) in `home_pressure` across all scripted difficulties (#2239), while large same-turn spends can still change the answer. In the 2026-12-16 Russia playtest Sparta quoted "pays up to 47 Gold" on turn 122 with 230 Gold, bought a Spearman for 144 Gold that same turn, and refused on turn 123 at 100 Gold (issue 2100). The deal table therefore says "would accept these terms now", and the Guide says an AI answers from what it holds on the turn it answers. A human recipient gets no verdict ("The Mongols answer for themselves: a player leads them."); both the desktop deal table and the phone deal page (`mobile/pages/race/DealPage.tsx`) say when the offer starts, for an AI and a human recipient alike (desktop, under the buttons: "Sent when you end the turn; Sparta has up to 3 turns to answer. If they accept, it can start on turn N."; phone, above them, when the offer can be sent and isn't doomed: "If accepted, can start on turn N.", the longer sentence for screen readers). The verdict wording is shared (`dealDraft.ts::dealVerdict`). Local WASM games also expose
    `suggest_trade_gold` for Food, resource-lease and standalone `Trade` quotes (checking requester-side legality and
    forwarded through `ScriptedBrain` and `SearchBrain`); the web's online games ask the host with `deal_quote` (the iPhone's native screens ask for no price online yet)
    (`RemoteClient::requestDealGold`, 250 ms after the last edit). For Food, strategic resources or standalone Trade the host must advertise `deal_quote_trade`. It checks the requesting seat and passes the full offer to `crates/wasm/src/lib.rs::suggest_deal_with_resources`. The host only prices a living, all-AI team that the sender's view shows
    as met, using its first living member. Ineligible targets get the same reply as an AI refusal. A host whose
    `welcome` lacks `deal_quotes` gives no prices; one that lacks `deal_quote_gpt` prices only offers without Gold a
    turn ("This game can’t price Gold a turn."). Quick deals
    and the leader screen ask once per AI empire, agreement and turn ("Asking for a price…", then "No price yet / No reply
    yet." if none comes), and so do its Sell and Buy tabs (`dealQuotes.ts::useHostResourceQuotes`; a Gold-a-turn price takes a few asks,
    `quickTrade.ts::leastAccepted`; prices include the signed Food or lease amount and are kept for the turn while that tab stays open, asked again after a visit to Treaties, and a failed ask is retried when the view changes). Both tabs keep an empire with no road and say so (`quickTrade.ts::tradePartners`). The deal table offers "Ask again" after a failed ask. Validates the hypothetical
    incoming response in the sender→AI direction (`incoming_treaty_legal`, so an AI's own betrayal cooldown against the
    player does not block quoting the player's incoming Alliance offer, while a player betrayal against the AI is refused),
    runs the shared live response preparation (`diplomacy.rs::prepare_and_answer_incoming`, `response_base_score`) on a
    read-only brain copy (including `ScriptedBrain`'s opponent assessment / campaign memory selection), and checks Easy's seeded response lapse (`difficulty::order_lapses`), returning `NoAnswer`
    distinctly from `Refused`. For moneyless Inca pairs (`no_gold_rules`, #1406 / PR #1408),
    `crates/wasm/src/lib.rs::suggest_deal_with_resources` checks the exact proposer player (`from_id`) and every living
    member of the recipient team (`to_team`), while the internal team-only `suggest_deal_gold_with_resources` checks any
    living member of the AI's own recipient team (`v.team`) and whether all living members of `from_team` use no Gold. The
    quote API receives no proposed lump Gold amount (it takes `kind`, `gold_per_turn`, `food_per_turn` and optional `resources` and solves
    for lump Gold): for a moneyless pair, requests with non-zero `gold_per_turn` or a `Trade` without Food or resources are refused,
    whereas legal moneyless requests (such as Peace, Alliance, Open Borders, or a resource-carrying `Trade` with
    `gold_per_turn == 0`) return an accepted quote with zero lump Gold when acceptable at zero Gold (and refuse if the AI
    would require non-zero lump Gold). A non-Inca proposer with an Inca teammate retains legal Gold quotes when the
    recipient team has no living Inca. It is a current-turn forecast, since wars, treasuries or other offers can change before the
    AI answers next turn. Taught in the `deals` advisor card ("Click X in the right sidebar, then Make a deal.") and the
    `quickTrade` card ("Compare prices in Quick deals") when `canSuggestDeal` (`quickTrade.ts::canQuoteDeal(client)`) is
    true and an eligible AI rival has a legal treaty offer.
- **Tests:** `crates/core/tests/deals.rs`.
