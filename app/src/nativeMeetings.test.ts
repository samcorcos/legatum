// The iPhone app's first contact plate says each people's greeting, its first strength and its first price in the web
// plate's words (`mobile/moments/PhoneMoment.tsx` ContactPlate). The native engine carries them as this file:
// `npx vitest run src/nativeMeetings.test.ts -u` writes it again when the words change.
import { expect, it } from 'vitest';
import { GREETING } from './celebrate/greetings';
import { asTheirs } from './celebrate/momentActions';
import { FACTIONS } from './data';
import { FACTION_SHEETS } from './factionSheets';

it('the native first contact plate says what the web one says', async () => {
  const words = Object.fromEntries(FACTIONS.map((faction) => {
    const { pairs } = FACTION_SHEETS[faction];
    const strength = pairs.find((p) => p.strength && !(p.onCard && /\bunlocks it\b/.test(p.strength)));
    const price = pairs.find((p) => p.price);
    return [faction, {
      ...GREETING[faction],
      strength: { icon: strength?.strengthIcon ?? 'vp', text: asTheirs(strength?.strength ?? '') },
      price: { icon: price?.priceIcon ?? 'ui-cross', text: asTheirs(price?.price ?? '') },
    }];
  }));
  await expect(`${JSON.stringify(words, null, 2)}\n`).toMatchFileSnapshot('../../crates/native/src/moments/meetings.json');
});
