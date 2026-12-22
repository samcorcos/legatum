import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { newLobby, buildSetup, removeSlot, setBlitz, setMapSize } from '../lobby';
import { Settings } from './lobby/Settings';
import { RULES } from '../data';
import { Victory } from './LobbyScreen';

describe('game settings', () => {
  it('has no turn limit, barbarians or AI alliances setting; the game ends at the default last turn', () => {
    const lobby = newLobby('host', '42');
    const html = renderToStaticMarkup(createElement(Settings, { lobby, onChange: () => {} }));
    expect(buildSetup(lobby)).not.toHaveProperty('speed');
    for (const gone of ['Turn limit', 'Barbarians', 'AI alliances']) expect(html).not.toContain(`aria-label="${gone}"`);
    expect(renderToStaticMarkup(createElement(Victory, { lobby }))).toContain(`the most VP at turn ${RULES.defaultTurnLimit} wins.`);
  });

  it('sends a standard setup unchanged and a Blitz setup as only blitz: true on a Small map (issue 2188)', () => {
    const plain = buildSetup(newLobby('solo', '42'));
    expect(plain.turn_limit).toBeNull();
    expect(plain).not.toHaveProperty('blitz');
    expect(plain).not.toHaveProperty('rule_experiments');
    const lobby = setBlitz(newLobby('solo', '42'), true);
    expect(lobby.mapSize).toBe('Small');
    const setup = buildSetup(lobby);
    expect(setup).toMatchObject({ width: RULES.blitz.smallMap[0], height: RULES.blitz.smallMap[1], turn_limit: null, blitz: true });
    expect(setup).not.toHaveProperty('rule_experiments');
    expect(setup.players).toHaveLength(4);
    const { blitz: _blitz, ...rest } = setup;
    expect(rest).toEqual({ ...buildSetup({ ...lobby, blitz: false }), width: RULES.blitz.smallMap[0], height: RULES.blitz.smallMap[1] });
  });

  it('trims a big lobby when Blitz is picked, and puts Standard back only if nothing was changed', () => {
    const start = newLobby('solo', '42');
    expect(start.slots).toHaveLength(6);
    const blitz = setBlitz(start, true);
    expect(blitz.slots.length).toBeLessThanOrEqual(4);
    const back = setBlitz(blitz, false);
    expect(back.mapSize).toBe('Standard');
    expect(back.slots).toHaveLength(6);
    expect(back.blitz).toBe(false);
    // The player changed the map afterwards: Standard leaves it alone.
    const changed = setBlitz(setMapSize(blitz, 'Large'), false);
    expect(changed.mapSize).toBe('Large');
    // The player removed an empire: Standard leaves the count alone.
    const fewer = setBlitz(removeSlot(blitz, blitz.slots.length - 1), false);
    expect(fewer.mapSize).toBe('Small');
    expect(fewer.slots).toHaveLength(blitz.slots.length - 1);
  });

  it('reads the Blitz victory card from the rules file', () => {
    const html = renderToStaticMarkup(createElement(Victory, { lobby: setBlitz(newLobby('solo', '42'), true) }));
    const b = RULES.blitz;
    // The Game control already says when it ends; the card says how VP are scored.
    expect(html).not.toContain('The highest score after turn');
    expect(html).toContain('+1 VP for each rival city you hold');
    expect(html).toContain('Move a unit into a ruin and it becomes your city.');
    expect(html).toContain(`Builds cost ${b.productionPercent}% of the usual price.`);
    expect(html.match(/class="[^"]*lobby-blitz-icon[^"]*"/g)).toHaveLength(3);
    expect(html).not.toContain('reaching');
  });

  it('keeps live game feedback and the map seed in a closed Advanced section', () => {
    const html = renderToStaticMarkup(createElement(Settings, { lobby: newLobby('solo', '42'), onChange: () => {} }));
    const adv = html.slice(html.indexOf('<details class="lobby-advanced"'));
    expect(adv).toMatch(/^<details class="lobby-advanced">/);
    expect(adv).toContain('aria-label="Live game feedback"');
    expect(adv).toContain('aria-label="Map seed"');
  });

  it('opens Advanced when the map seed needs fixing', () => {
    const html = renderToStaticMarkup(createElement(Settings, { lobby: { ...newLobby('solo', '42'), seed: 'abc' }, onChange: () => {} }));
    expect(html).toContain('<details class="lobby-advanced" open="">');
  });

  it('hides Advanced from a viewer who cannot change it', () => {
    const html = renderToStaticMarkup(createElement(Settings, { lobby: newLobby('host', '42') }));
    expect(html).not.toContain('lobby-advanced');
  });
});
