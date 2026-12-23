# npm 10 drops the `libc` fields from a lockfile

2026-12-22. Regenerating `infra/accounts/package-lock.json` with npm 10.9 removed all 26 `libc` fields. Without them a
Linux install can't tell glibc builds from musl ones and fetches both. npm 11.21 keeps them.

Regenerate lockfiles with npm 11, and compare `grep -c '"libc"' package-lock.json` before and after.
