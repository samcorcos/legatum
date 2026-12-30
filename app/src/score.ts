// Numbers in words, shared by every surface: "2nd" and "1,240".
const ORDINALS = ['th', 'st', 'nd', 'rd'];
export const ordinal = (n: number): string => `${n}${n % 100 >= 11 && n % 100 <= 13 ? 'th' : ORDINALS[n % 10] ?? 'th'}`;
export const thousands = (n: number): string => n.toLocaleString('en-US');
