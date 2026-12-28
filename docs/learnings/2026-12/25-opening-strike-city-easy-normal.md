# `opening_strike_city` was reachable by Easy/Normal seats (#3163 PR 5b)

- When deleting `crates/ai/src/openings.rs`, `Planner::opening_strike_city()` had no `self.opening.is_some()` guard. `campaign.rs::maintain_campaign()` called it unconditionally for non-`plan_routing` seats (Easy and Normal), so removing the call changed `default_ai_tapes_are_pinned` for Easy and Normal while leaving Hard identical.
- Preserving the simplified `self.opening == None` logic as `campaign.rs::wartime_campaign_city()` (`WALLED_DETOUR = 6`, `self.ctx.reachable(...)`) keeps Easy/Normal/Hard behavior bit-for-bit identical without bumping `RULES_VERSION`.
