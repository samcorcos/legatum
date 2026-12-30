# 30 December 2026 — Rules numbers and test positions (#4244)

The WASM save writer adds the rules number after the engine hashes the state. Changing just the number used to rewrite 61 compressed scenarios and 21 saves without changing a single state hash. Keep the marker in those test copies. In JavaScript, replace the field in the original game string so 64-bit bitsets keep their exact values.

History files affect the engine even though they are Markdown. Check the Git tree for changed or missing entries and count only direct regular files. Check the compiled engine against the UI before publishing a retained build, including when reusing WASM.
