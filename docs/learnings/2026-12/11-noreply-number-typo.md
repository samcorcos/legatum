# A mistyped noreply number credits a stranger

A commit signed `ChatGPT <2662631+samcorcos@users.noreply.github.com>` showed an unrelated GitHub account as its author, and the squash merge listed that account as co-author. The maintainer's account number is 2626231; two digits were swapped. GitHub credits a `<number>+<login>@users.noreply.github.com` address by the number alone and ignores the login, so no outside code was involved, only a wrong identity typed by an agent.

Master's history is not rewritten for it. The `commit-identity` gate (`tools/gates/commit_identity.py`) now fails a branch whose commits use a known login with the wrong number, and `docs/ops/multi-agent.md` says to copy commit addresses exactly rather than type numbered ones.
