// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { FACTION_SHEETS } from '../../factionSheets';
import { ROSTER_CHOICES } from './peopleCard';
import { PeopleRoster } from './PeopleRoster';

afterEach(cleanup);

describe('PeopleRoster', () => {
  it('lists Random, then starter peoples, then paid peoples, marking the current choice', () => {
    render(
      <PeopleRoster
        value="Switzerland"
        seat={{ title: 'Your people', own: true }}
        onPick={() => {}}
        onClose={() => {}}
      />,
    );
    const tiles = screen.getAllByTestId('roster-tile');
    expect(tiles).toHaveLength(ROSTER_CHOICES.length);
    expect(tiles[0]!.getAttribute('data-faction')).toBe('Random');
    const swiss = tiles.find((el) => el.getAttribute('data-faction') === 'Switzerland')!;
    expect(swiss.getAttribute('aria-current')).toBe('true');
    expect(swiss.className).toContain('on');
    expect(swiss.textContent).toContain(FACTION_SHEETS.Switzerland.identity);
  });

  it('marks locked paid peoples and disables choosing them on their card', () => {
    const onPick = vi.fn();
    render(
      <PeopleRoster
        value="Switzerland"
        seat={{ title: 'Your people', own: true, locked: (f) => FACTION_SHEETS[f].tier === 'paid' }}
        onPick={onPick}
        onClose={() => {}}
      />,
    );
    const rome = screen.getAllByTestId('roster-tile').find((el) => el.getAttribute('data-faction') === 'Rome')!;
    expect(rome.className).toContain('locked');
    expect(rome.textContent).toContain('Paid');

    fireEvent.click(rome);
    const playBtn = screen.getByTestId('pager-play') as HTMLButtonElement;
    expect(playBtn.disabled).toBe(true);
    expect(playBtn.textContent).toBe('Rome is a paid faction');
    expect(screen.getByText('A paid faction. AI empires can play it.')).toBeTruthy();
    fireEvent.click(playBtn);
    expect(onPick).not.toHaveBeenCalled();
  });
});
