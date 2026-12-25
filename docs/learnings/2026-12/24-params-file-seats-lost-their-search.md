# A params file also took away the seat's search (2026-12-24, #2969)

In `legatum-sim`, a Hard seat with `--ai-params` or `--opponent-params` was built as the plain scripted Hard, while a
seat without a file played the shipped Hard, which adds the look-ahead search. So a head-to-head with one file compared
two different AIs, and one with two files measured the gene on an AI players never face. In `scenario`, a file did the
same to the opponents.

The old test hid it: it compared an empty file with `--legacy-hard`, not with a run that has no file. Both paths now use
`make_tuned_brain`, next to `make_brain`, and the test checks that an empty file changes nothing, in every seat or in half.
Some tools in `crates/sim/examples` still build plain Hard seats from a file; read their `--brain` options before quoting
them as the shipped AI.

The first version of the `scenario` test proved nothing: on `rush-offense.json` it passed with the old fault put back,
because that short game plays the same with or without the search. So do 13 of the other 60 checked-in scenarios. Put the
fault back once before trusting a "nothing changed" test, and pick a position where the fault shows.
