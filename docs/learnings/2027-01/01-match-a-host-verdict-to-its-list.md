# Match a host's verdict to the list it is about

2027-01-01, #5029. Online, cancelling a War has to wait for the host to say which orders no longer work. The first version took the next change of `errors` in the store as that answer. It was wrong twice: a new view of the same turn also replaces `errors`, and a refusal can be about an order that never depended on the War.

`State.hostVerdict` now holds each verdict with the list it judged, including verdicts on lists that newer ones have replaced. `cancelWar.ts` waits for the verdict on its own list, and drops an order only if the host had accepted it with the War. Anything that corrects orders after a reply must also hold Ready (`State.hostCheck`), because editing orders clears it.
