# 30 December 2026 — Count independent rules history entries (#4244)

Each new rules change adds a uniquely named file. Counting files from a fixed base preserves the existing release number and advances it once per change merged on master. This works from a source snapshot without Git history. Two preview builds can still have equal numbers. Use the build identifier to distinguish them.

Only repository fixtures use a marker. Tests and measurement tools supply the real number before validation. Keep save, import and tape readers strict. Keep exact-commit review and the existing old-build retention policy.
