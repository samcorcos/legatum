# A queue that lets a later job pass an earlier one can deadlock (#4827, 2027-01-01)

Drawing jobs wait in one line for the graphics chip, first come, first served.
A replay of one day's jobs said that agents taking turns would cut the waiting
per agent by about 30%: the next turn would go to the agent with the least chip
time in the last hour. The rule was written and tested with private copies. It was never
installed, and the queue stays first come, first served.

**Why it was dropped.** Any rule that lets a later job pass an earlier one can
deadlock with a lock the queue does not know about:

1. Job A waits for the chip. Job B arrives later and is allowed to pass it.
2. The program that started A holds a file lock and waits for A to finish.
3. B has the chip and needs that file lock before it can draw.
4. B waits for the lock, the lock's owner waits for A, and A waits for the chip.
   Every other job waits behind them.

First come, first served avoids this case, because A runs before B.

**What was tried**

- A job that had reserved processor cores never let another pass. Without that,
  a test with a copy of the real core scheduler stopped for ever.
- A job also kept its place if it held a lock, or if a program that started it
  did. This cannot close the gap: the starting program can take the lock just
  after the check, while the job already waits behind others.
- A first version, which grew from 116 to about 450 lines, failed thirteen
  reviews. A smaller one that only changed whose turn is next failed sixteen and
  still reached 357 lines. The first deadlock through a lock outside the queue
  was found in the twelfth of those sixteen. All the supplied tests had passed.

**For the next queue**

- Before changing the order of a queue, list what a waiting job, and the
  programs that started it, can hold: reserved cores, file locks, build folders.
  If a job that passes could need one of them, keep the order.
- Ask whether the new order can deadlock before writing the rule. Here that
  question came after the tests, the record of turns and the check script.
- Prefer to shorten the line: fewer jobs that need the chip, and shorter turns.
