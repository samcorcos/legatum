# The unit panel's tallest state is a promotion waiting

Date: 2026-12-23
Issue: #2675.

- **Cause:** each later promotion adds a row of chosen perks, and the third adds "Name unit". With both improvements blocked, the panel overflowed by up to about 170 px at 1000x600 and 70 px at 1440x900. The tour only pictured units with no promotion waiting.
- **Fix:** short facts share a line (the owner with "Name unit", the level with the perks), Move and Auto-explore share a row, and in short windows the Improve heading gives way.
- **Still scrolls at 1000x600:** the Archer, and Sparta's units at tier 3 (Retire). `stillScrolls` in `e2e/tour/unit-panel.spec.ts` lists them.
- **Running the tour in a cloud container:** the app pins its own Playwright, which looks for a browser that is not installed. Use a config that sets `launchOptions.executablePath` to `/opt/pw-browsers/chromium`.
