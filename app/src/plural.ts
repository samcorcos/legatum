/** A count with its noun, agreeing in number: `counted(1, 'order')` is "1 order", `counted(0, 'order')` is "0 orders". */
/** Peoples named in the plural take a plural verb: "the Aztecs are", against "Rome is". */
export const pluralPeople = (name: string) => /^(Mongols|Celts|Aztecs|Inca)\b/.test(name);
/** "a University", "a European", "a One-Day Market": a vowel letter that sounds like "you" or "wuh" takes "a". */
export const vowelSound = (name: string) => /^[AEIOU]/i.test(name) && !/^(uni|use|usu|eu|one\b)/i.test(name);
export const counted = (n: number, noun: string, plural = `${noun}s`) => `${n} ${n === 1 ? noun : plural}`;
