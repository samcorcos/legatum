import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';

const tab = (era: number) => renderToStaticMarkup(createElement(EraTab, { era }));

it('numbers the Modern and Future eras, so a Main Battle Tank is not marked as an Electronic Age Tank', () => {
  expect(tab(unitEra('Tank'))).toContain('>VII<');
  expect(tab(unitEra('MainBattleTank'))).toContain('>VIII<');
  expect(tab(unitEra('MainBattleTank'))).toContain('Modern era');
  expect(tab(unitEra('AutonomousArmour'))).toContain('>IX<');
});
