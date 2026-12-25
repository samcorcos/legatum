# A planned war also brings War with the empires that defend its target (2026-12-24)

The call to arms still offered Join, and still promised Peace with its target, when another planned war was against an
ally of that target. The target then defends: a declaration voids the call before a Join resolves, and another joined
call ends the Peace. Check the queued orders' `new_wars` (`diplomacy.ts::bringsWar`), not only orders that name the
same empire.
