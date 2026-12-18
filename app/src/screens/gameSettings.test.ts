import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { newLobby, buildSetup } from '../lobby';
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

  it('starts a short test game only with the blitz switch (issue 2188)', () => {
    const plain = buildSetup(newLobby('solo', '42'));
    expect(plain.turn_limit).toBeNull();
    expect(plain).not.toHaveProperty('rule_experiments');
    const lobby = newLobby('solo', '42', true);
    expect(lobby.mapSize).toBe('Small');
    const setup = buildSetup(lobby, undefined, true);
    expect(setup).toMatchObject({ width: 40, height: 26, turn_limit: 40, rule_experiments: { start_settlers: 3, tech_cost_percent: 33 } });
    expect(setup.players).toHaveLength(4);
    expect({ ...setup, turn_limit: null, rule_experiments: undefined }).toEqual({ ...buildSetup(lobby, undefined, false), rule_experiments: undefined });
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
