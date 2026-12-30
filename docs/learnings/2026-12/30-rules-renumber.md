# A rules number does not affect the state hash

On 30 December 2026, a scratch bump from 200 to 201 changed 61 scenarios and 21 test saves. The eight war order scripts contain no state. The six compressed browser saves and ten plain save wrappers contain escaped game JSON. The other five positions store JSON directly. The scenarios store compressed base64 data. Compare the decoded bytes and preserve every other field, including the scenario hash.

`GameState::hash` hashes the Rust state. WASM adds `save_version` later when writing the save. The sim pins, archived Mongols initial state and zstd tape need no refresh for a number alone. Tape format versions, historical fixtures, training provenance and recorded human games keep their own metadata.

The scenario gate checks the number before the engine runs. The offline UI reads the generated snapshot before WASM starts. Both need an actual number. Use the workflow skill’s pure bump command for #4244. The number in the analysis reader’s upper bound comes from core. Rules 49 still has its own upgrade path.
