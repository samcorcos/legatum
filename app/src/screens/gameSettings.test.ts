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
    expect(renderToStaticMarkup(createElement(Victory, { lobby }))).toContain(`the most VP at turn ${RULES.defaultTurnLimit} wins, among teams that have fought.`);
  });

  it('keeps the seed in Advanced and hides voice feedback without approval', () => {
    const html = renderToStaticMarkup(createElement(Settings, { lobby: { ...newLobby('solo', '42'), liveFeedback: true }, onChange: () => {} }));
    const adv = html.slice(html.indexOf('<details class="lobby-advanced"'));
    expect(adv).toMatch(/^<details class="lobby-advanced">/);
    expect(adv).not.toContain('Live game feedback');
    expect(adv).not.toContain('live-feedback-note');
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
