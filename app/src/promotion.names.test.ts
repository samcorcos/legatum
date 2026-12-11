import { describe, expect, it } from 'vitest';
import { defaultVeteranName } from './promotion';

// Mirrors core `promotion::default_veteran_name` (titles come from rules.generated.json).
describe('defaultVeteranName', () => {
  it('uses the faction and class titles with the unit id as the ordinal', () => {
    expect(defaultVeteranName('Rome', 'Melee', 0)).toBe('1st Legio');
    expect(defaultVeteranName('Rome', 'Melee', 1)).toBe('2nd Praetorian Guard');
    expect(defaultVeteranName('Rome', 'Melee', 10)).toBe('11th Praetorian Guard');
    expect(defaultVeteranName('Rome', 'Mounted', 12)).toBe('13th Equites');
    expect(defaultVeteranName('Sparta', 'Ranged', 20)).toBe('21st Peltast Band');
    expect(defaultVeteranName('Rome', 'Melee', 111)).toBe('112th Legio');
  });
});
