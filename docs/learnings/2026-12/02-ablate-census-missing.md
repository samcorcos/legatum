## 2026-12-02: A tool imported a file the public export leaves out

- `tools/sim/ablate_report.py` loaded its census helpers from `docs/sim-results/ai-quality/.../census.py`, which `export-public.sh` leaves out. So every ablation report on the public repo crashed after the cloud arms had run. The test mocked `report()`, so it never noticed.
- `referenced-excluded.py` only finds a path written as one slash-separated string literal. A path built with `os.path.join("docs", "sim-results", ...)` slips past it.
- Tools keep their helpers under `tools/`. A test runs the real `report()` on tiny fixture runs.
