# A mistyped noreply number credits a stranger

A commit co-author line written by hand as `<number>+<login>@users.noreply.github.com` carried a wrong number (two digits swapped). GitHub credits such an address by the number alone and ignores the login, so the commit showed an unrelated GitHub account as author and the squash merge listed that account as co-author. No outside code was involved, only a wrong identity typed by an agent.

Master's history is not rewritten for it. The `commit-identity` gate (`tools/gates/commit_identity.py`) now fails a branch whose commits use a known login with the wrong number, and `docs/ops/multi-agent.md` says to copy commit addresses exactly rather than type numbered ones.
