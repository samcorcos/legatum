## 2027-01-01: mounted panels stay in memory until a test pauses (#4777)

- `app/src/ui/buildRows.wasm.test.tsx` mounts about 90 city panels in tests that never wait for anything. Each closed panel kept
  about 50 MB, so CI-sized workers (2 GB of heap) ended with "JavaScript heap out of memory". Vitest reports that as an
  unhandled error with every finished test still passing.
- Unmounting is not enough: React finishes freeing a tree in later tasks. Waiting 50 ms in `afterEach` keeps the heap between
  250 and 650 MB for the whole file. `--logHeapUsage` shows the growth for each test.
