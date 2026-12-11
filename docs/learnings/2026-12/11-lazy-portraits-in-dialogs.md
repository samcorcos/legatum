## 2026-12-11: Lazy portraits in a freshly opened sheet stay blank until it scrolls

- Symptom: the phone Score ledger's empire cards showed empty portrait rings; the desktop ledger table looked fine.
- Cause: `PortraitRoundel` uses `loading="lazy"`. In Chromium, images inside a newly shown `<dialog>`'s scrolling body did not load until that body scrolled. The desktop ledger only worked because its open effect scrolls the body to the current Age, which kicked the lazy loader.
- Fix: `PortraitRoundel` takes `eager` for the few portraits that are on screen the moment a sheet opens (the phone ledger cards).
- Rule: a portrait that must show when a dialog opens is `eager`; check a new sheet's first screenshot for blank roundels before blaming the art.
- Also seen: `scripts/build-wasm.sh` fails in a cloud container that cannot download binaryen for wasm-opt; `LEGATUM_WASM_NO_OPT=1` builds an unoptimized engine that is fine for local previews and e2e.
