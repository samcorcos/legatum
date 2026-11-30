# 2026-11-29: A stationary scout can be an intentional sentry

Refs #524. Written by ChatGPT (OpenAI; agent: chatgpt).

A private rules-69 recording reproduced 197/197 turn hashes on engine
`9a5ddef3abb52de85da1c2e40ba574a63be38e5e`. Its own-view evidence showed a
six-city empire repeatedly skipping a scout near a peaceful rival while another
contacted empire remained poorly explored. Two neighboring tiles were empty,
owned grassland; four were closed foreign territory. The scout was not literally
boxed in, but that does not prove a safe, valuable frontier route existed.

## Mechanism and limits

In the original `crates/ai/src/civilians.rs`, `plan_scouts` attempts the narrowly
conditioned busy-leader reconnaissance override, then sentry assignment, before
ordinary frontier selection. `post_sentry_at` emits `SkipUnit` when the scout is
already at its observation post and marks it acted. The later `choose_frontier`
therefore cannot redirect that scout. The built-in `sentry` parameter is enabled;
`scouts_needed_for_sites` exempts only empires with fewer than four cities.
`opponents.rs::OpponentAssessment::aggressive_neighbor` can consider a rival's
public war against another empire. A peaceful economic rival does not satisfy
the special busy-leader override's requirement that it already be fighting.

This is consistent with intentional early-warning sentry duty. It is not an exact
branch trace: the original warmed planner was not reproduced in this follow-up,
and other branches can also emit a skip. No AI defect or improvement is established.
No AI parameters, gameplay, or default policies changed.

## Next experiment

Reconstruct the original seeded, persistent brain and verify complete recorded
order bundles through the stationary interval. Trace the first sentry assignment;
compare a diagnostic-only sentry-disabled decision with default, checking own-view
path legality, danger and newly revealed tiles. Only a demonstrated missed safe
opportunity warrants a measured policy candidate. Earlier discovery alone would
not establish that declaring war was sensible or that the AI would win.

The maintainer accepts economic victories enabled by favorable space and rivals
occupied elsewhere as legitimate outcomes. Preserve that variety; investigate
specific information and deployment failures rather than forcing every stronger
neighbor to attack. Raw recordings, map coordinates and identifiers stay private.
