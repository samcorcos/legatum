# "The rules already cover it" is not a reason when the rules produced the problem

**Date:** 2026-12-15

A design review rejected #1911 (mobile UI principles learned from a mobile game) because each principle already appeared somewhere in the phone rules in `legatum-ui`. The maintainer overruled it: the shipped phone UI feels like a lazily adapted desktop game, and those rules produced it.

Lesson: step 0's deletion test asks what gets worse without the change. When the maintainer has judged the current outcome bad, "it duplicates our rules" is not an answer; the rules are part of what is being questioned. Before citing a skill as a reason to say no, check whether the person has said that area is failing. One-place still holds: revised rules replace the old ones in the same skill instead of adding a second document.

Also: studying another game's UI for feel is wanted. The line is copying its look (art, palette, layout), which stays out.
