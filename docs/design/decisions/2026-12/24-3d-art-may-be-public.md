# The finished 3D art may go into the public repository (2026-12-24)

**Decision (user).** Asked "May the finished 3D art go into the public repository?", he answered: "Yes, publish it". He had been told
that anyone could then copy it, that it can't be undone, and that the lead would do it once the look is final and the licences of
the borrowed models are checked.

**What it covers.** The finished packs the 3D map ships and the town and land-works scripts that build them, through the usual draft
pull requests. The packs land in `assets/tabletop/`, copied only into builds with the 3D map (lead): anything in `app/public` would
add about 42 MB to every 2D build. That was their size that day; as they land they come to 71 MB. The unit builders need private
pictures, so they stay out for now.

**What it does not cover.** Unfinished or rejected art, source paintings that aren't in the repository, models and pictures
made only as experiments, saved games, and any other host or store.

**First (lead).** The look is final, every borrowed part is listed with its licence and compared with its author's own file, and
`THIRD_PARTY_NOTICES.md` names it. The packs then land once, not after every round, because the history keeps every version.
