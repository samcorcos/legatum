# 2026-12-27: a missing lazy stylesheet stops an older build's Continue

- A kept build whose lazy stylesheet answers 404 shows its title page, then "Something went wrong" on Continue: the
  loader treats a failed style as a failed screen. Checked in Chromium on builds `9dc2fe5` and `4c3af2b`, with and
  without the lost files (issue 2764).
- All 109 lost files were still on the deployment `0ce54fc8`; the later `5fd11fcb` had none of them. An old Pages
  deployment keeps every file it was published with, so look for lost files on the last deployment before the loss.
- Files need restoring only once. After one deploy holds them, the next one carries them from the live site with no
  fallback.
- To make a save in an old build for such a check, answer 404 for `versions.json` while starting the game: otherwise
  the old build sends a new game to the newest version.
