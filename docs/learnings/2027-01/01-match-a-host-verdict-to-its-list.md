# Compare each host verdict with the one before it

2027-01-01, #5029. Online, only the host's engine can say which orders a cancelled War carried with it. Three versions that watched for the answer after each cancel failed review:

- The first took the next change of `errors` in the store as the answer. A new view of the same turn also replaces `errors`.
- The next waited for the verdict on its own list. A second cancel, or any edit, replaced that list, so the wait ended and the refused orders stayed.
- Ready waited on the same promise, so a host that never answered held it for ever.

What works: every edit is one message, and the host answers every message in order. Two verdicts in a row therefore differ by one edit. When that edit took out a War, an order taken in the first and refused in the second needed it. `cancelWar.ts::hostAnswered` compares each verdict with the one before (`State.hostVerdict`), so it does not matter how many cancels or edits are on their way.

- This relies on the engine checking each order against the valid orders before it only. A refused order never makes a later one valid.
- A reconnect loses the answers on their way. `RemoteClient` sends a War it held on joining again before the next edit, and Ready sends the current orders again (`checkAgain`).
- If the answer to the list with the War is lost for good, the order stays and is shown as refused. Taking it away would be a guess.
- Every wait for a host needs a time limit, and compares game, seat and turn, never the `views` array, which every view replaces.

`cancelWar.test.tsx` plays random sequences of these steps against the real engine.
