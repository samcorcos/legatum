# Immutable R2 delivery for cinematics

The maintainer chose R2 rather than bundling growing video files in the app.
The dedicated `legatum-cinematics` bucket serves `cinematics.playlegatum.com`;
content-hash object names let old builds retain their exact assets. Track URL,
SHA-256, byte length and duration in the app manifest, and verify full downloads
and HTTP 206 range responses before handing a manifest entry to integration.
Removing tracked MP4s does not remove old Git blobs; do not imply repository
history shrinks or rewrite history as part of this migration.

Local verification initially received Cloudflare 1010 with Python urllib's
default user agent. The domain was active and a browser user agent succeeded;
no security-policy change was needed. Cloud proxy denial is a separate access
problem and does not invalidate successful local public-origin verification.
