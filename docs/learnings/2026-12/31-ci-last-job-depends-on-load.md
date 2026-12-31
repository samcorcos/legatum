# Which job CI waits for depends on how busy it is

**Date:** 2026-12-31

`tools/ops/constraints.py` gave the longest job and the longest wait inside a CI run, but not which job the run waited for at the end. The constraint loop therefore named only the Mac jobs (`map-3d`), and another session found first that `render-3d` often decides the length of a run.

138 full, green pull request runs from 04:10 to 18:24 UTC on 31 December:

| Hours (UTC) | Runs | `map-3d` last | `render-3d` last |
| --- | --- | --- | --- |
| 04 to 12 | 90 | 87 | 0 |
| 12 to 18 | 46 | 22 | 24 |

- **Busy hours:** the wait for one of five Macs decides. It was typically 21 to 30 minutes from 04:00 to 10:00.
- **Quiet hours:** Macs are free almost at once, and the 20-minute `render-3d` job decides about half the runs.
- **Over the whole period** `map-3d` finished 35.5 hours after the next kind of job, `render-3d` 4.2.

A sample from a few quiet hours ranks the two the wrong way round. Compare CI changes at the same load, or over a whole day. The hourly report now names the job that finished last (issue 4790).
