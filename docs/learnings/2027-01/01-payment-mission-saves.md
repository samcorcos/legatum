# Three filming saves predate payment missions

On 2027-01-01 we found four old attempts in slots that now require payment (#4905).
The `land`, `battle-cavalry` and `siege` clips in `app/e2e/media/launch.media.ts` use these saves.
The fixture helper replaces the version marker with the current number, so they go through
the same checks as player saves. The filming helper removes those attempts and the archive
that describes the original game from its in-memory copy. The recordings stay unchanged.
