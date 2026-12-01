## 2026-11-28: Pin remote cinematic content with the app build

- The prepared source loader resolves cinematic cuts from the dedicated public R2 domain, `cinematics.playlegatum.com`. The small checked-in manifest pins logical IDs to immutable SHA-256 URLs, sizes and durations; the app bundles that manifest rather than fetching a mutable latest list at runtime.
- Before removing the eleven bundled cuts, compare each local file's full hash and byte length against the production handoff, and verify full HTTPS downloads and Range 206 independently. Keep every immutable object needed by older builds. Removing current binaries does not rewrite Git history.
- The hosted CSP needs an explicit media-src allowing the dedicated domain and local audio. Keep connect-src unchanged: video playback does not need an unrestricted fetch origin. Test actual decoding under shipping headers, plus unavailable-film fallback and zero remote requests under reduced motion.
- Keep video cuts and masters outside the source tree. Ignore cinematic MP4 paths and assert that the cinematic asset tree contains none, so future forced additions fail normal app tests without adding another governance gate.
- Browser-integrity protection may reject a default urllib user agent. Use normal browser playback and a browser user agent for read-only verification; do not weaken the zone's protection.

- Checkpoint on 2026-11-29: cloud egress blocks the cinematic domain, so independent remote verification is incomplete. Existing tracked cuts are intentionally retained and the new no-binaries asset test remains failing; see `app/src/assets/cinematics/R2.md` for the exact handoff. Do not report the migration as complete.
