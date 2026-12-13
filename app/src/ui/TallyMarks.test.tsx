// @vitest-environment happy-dom
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { RecordTally, TallyMarks } from './TallyMarks';

describe('TallyMarks', () => {
  it('paints one mark per count and reads the count aloud', () => {
    const { container, getByRole } = render(<TallyMarks kind="kill" count={3} cap={12} size={20} />);
    expect(container.querySelectorAll('.icon')).toHaveLength(3);
    expect(getByRole('img').getAttribute('aria-label')).toBe('3 enemies destroyed');
  });
  it('caps a long record and shows the rest as +N', () => {
    const { container } = render(<TallyMarks kind="battle" count={17} cap={12} size={20} />);
    expect(container.querySelectorAll('.icon')).toHaveLength(12);
    expect(container.querySelector('.tally-more')?.textContent).toBe('+5');
  });
  it('shows nothing for a unit that has not fought, and skips empty kinds', () => {
    expect(render(<RecordTally record={{}} />).container.innerHTML).toBe('');
    const { container } = render(<RecordTally record={{ battles: 2, cities: 1 }} />);
    expect([...container.querySelectorAll('[data-tally]')].map((e) => e.getAttribute('data-tally'))).toEqual(['battle', 'city']);
    expect(container.textContent).toBe('2 battles1 city taken');
  });
});
