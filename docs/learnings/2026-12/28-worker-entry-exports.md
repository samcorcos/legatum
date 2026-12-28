# A Worker whose entry file exports a plain value does not start (2026-12-28)

`infra/feedback/src/index.ts` exported a number for its tests. Typecheck and 8 unit tests passed; `wrangler dev` answered every request with "Incorrect type for map entry 'FEEDBACK_PER_ADDRESS': the provided value is not of type 'function or ExportedHandler'" (compatibility date 2026-10-01). The test pool imports the module itself, so it never sees this.

- Export only the handler and Durable Object classes from a Worker's entry file; `infra/feedback/test/feedback.test.ts` checks that. Types are fine.
- Send one real request through `wrangler dev` before calling a new Worker done.
- `infra/ask/src/index.ts` exports numbers in the same way. Not checked here: run it before it is turned on.
