/** A count with its noun, agreeing in number: `counted(1, 'order')` is "1 order", `counted(0, 'order')` is "0 orders". */
/** Peoples named in the plural take a plural verb: "the Aztecs are", "Barbarians have", against "Rome is". */
export const pluralPeople = (name: string) => /^(?:the )?(?:Mongols|Celts|Aztecs|Inca|Barbarians)\b/.test(name);
/** Whether an empire's or team's name takes a plural verb: a plural people, or several empires ("Rome & Sparta win"). */
export const pluralName = (name: string) => pluralPeople(name) || name.includes(' & ');
/** The present-tense verb after an empire's or team's name: "Rome offers", "Mongols offer", "Rome & Sparta offer". */
export const verbFor = (name: string, verb: string) => (pluralName(name) ? verb : `${verb}s`);
export const upperFirst = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
/** "Athens’", "Sparta’s": the possessive of an empire's name. */
export const possessiveName = (name: string) => `${name}’${name.endsWith('s') ? '' : 's'}`;
/** "a University", "a European", "a One-Day Market": a vowel letter that sounds like "you" or "wuh" takes "a". */
export const vowelSound = (name: string) => /^[AEIOU]/i.test(name) && !/^(uni|use|usu|eu|one\b)/i.test(name);
export const counted = (n: number, noun: string, plural = `${noun}s`) => `${n} ${n === 1 ? noun : plural}`;
