# Everything in the Guide is sent with every typed question

Date: 2027-01-01 (`app/src/ui/guideExport.test.tsx`, `app/public/guide/phone.json`, `infra/ask/test/ask.test.ts`, #4839)

The Ask worker puts the whole exported Guide (without the Credits) in its prompt. `infra/ask/test/ask.test.ts` caps that
prompt at 200,000 characters. The history articles pushed it over: 19 more technologies took it from 192,672 to 214,630.

The export now leaves out every history article, text and sources, world wonders included. It keeps each article's name
and its "In the game" line, because that line is a rule. The game itself, and the search in it, still show everything:
both read the live Guide, and nothing but the worker reads the exported file.

The app's own tests don't check the limit. After adding a lot of Guide text, run `npm test` in `infra/ask` too.
