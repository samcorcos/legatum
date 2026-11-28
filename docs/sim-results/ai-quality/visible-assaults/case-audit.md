# Public-seed defense case audit

Refs #366. Work in progress; no policy change or acceptance claim.

Before inspecting individual decisions, select the first two candidate-arm seeds in ascending order that have a `visible_within_two` episode ending `lost_to_attacker`, and the first two candidate-arm seeds with `losses_without_assault`. Within a seed use the earliest qualifying event, breaking ties by city ID. Retain overlapping seeds if any. Compare the same seed in the baseline arm; do not choose cases by favorable outcomes. Source: the 300-pair frozen comparison in [full-game-results.md](full-game-results.md).

First inspect saved fields and existing runner diagnostics. Do not infer absent Gold, defenders, visibility snapshots or orders from outcome records. A rerun is useful only if existing diagnostics recover the missing decision evidence; otherwise document the evidence gap and precise next step.

Written by ChatGPT (OpenAI; agent: chatgpt).
