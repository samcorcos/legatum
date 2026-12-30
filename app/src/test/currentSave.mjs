import { rulesVersion } from '../../rules-version.mjs';

// Repository fixtures only. Never stringify the inner game in JS: bitsets can exceed 2^53.
export function currentGame(game) {
  const marker = '"save_version":"current"';
  if (JSON.parse(game).save_version !== 'current' || game.split(marker).length !== 2) {
    throw new Error('Expected one top-level current fixture marker');
  }
  return game.replace(marker, `"save_version":${rulesVersion}`);
}

export function currentSave(text) {
  const wrapper = JSON.parse(text);
  wrapper.game = currentGame(wrapper.game);
  return JSON.stringify(wrapper);
}
