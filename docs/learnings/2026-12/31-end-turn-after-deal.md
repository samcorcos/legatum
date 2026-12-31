# End turn after closing a deal (#4573)

Once a negotiating table closes, a new press can open the end-turn confirmation before the 250 ms wait for ending the turn expires. The old confirmation closed even when the guard refused that press. The button now waits on the same timer as the table. Keep the press-time check too. A press can start during the wait and finish after it.

The controlled clock in `termsMatch.test.tsx` exercises that order of events. The original two Alliance test failures had no trace of the guard, so their cause is still unknown.
