# Preserve generation prompts in the established period-art provenance location

The Rome cinematic's historical character description tripped the public-tree privacy scrub in the cinematic directory (#477, #492, #501). A `gate-allow` annotation does not grant an exception to `tools/release/scrub.py`; its class-specific path rules are separate from review-gate annotations.

Keep the exact generation record in the established period-art prompt location, `app/src/assets/art/cinematic-first-contact-rome.prompt.txt`, and point the asset provenance table there. Preserve the original prompt bytes; do not rewrite what was sent to the generator, broaden privacy patterns, or add a new exemption to make CI green. This location is appropriate because the text describes fictional historical art, not real personal data. Compare hashes before and after moving it, run the existing scrub regression suite, and check the full tracked tree.

When propagating this narrow repair through stacked branches, inspect directory-rename inference: a parent with only one encounter prompt can make Git infer a whole-directory move on a child with many prompts. Abort that cherry-pick and move only the intended file; retain unrelated production work and existing annotations.
