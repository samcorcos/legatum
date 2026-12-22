## 2026-12-21: a range typed into player text goes stale when the rule changes

- Rules 164 made a Fighter guard as far as it strikes. The code and most text read `RULES`, but the advisor's air-defence tip ("within 2 tiles", "within 4 tiles"), the Stealth Fighter summary and one Guide line had the old numbers typed in. No test failed; three specialist reviews of #2312 found them.
- Player text takes a distance from `guardRange` / `RULES.unitStats[...].range`. The advisor test now asserts the distance for a Fighter and a Biplane.
- When a range changes, search for typed numbers: `grep -rnE "within [0-9]+ tiles|guards? [0-9]+ tiles" app/src`.
