import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import type { ReportEmpire } from '../postgame';
import { HistoryChart } from './HistoryChart';

const empire: ReportEmpire = { id: 0, team: 0, faction: 'Rome', name: 'Rome', label: 'You', ink: '#000', mine: true, winner: false, alive: true };

const gridLabels = (values: number[], height: number) => {
  const html = renderToStaticMarkup(createElement(HistoryChart, {
    first: 1, last: values.length, lines: [{ empire, values, drawn: values.length }], eras: [],
    height, label: 'Cities over the game', unit: 'Cities', focus: null, onFocus: () => {},
  }));
  return [...html.matchAll(/<g class="hc-grid">.*?<text[^>]*>([^<]*)<\/text>/g)].map((m) => m[1]);
};

it('labels each whole-number grid line once when every line peaks at 1', () => {
  expect(gridLabels(Array(12).fill(1), 320)).toEqual(['0', '1', '2']);
});

it('keeps round steps for larger values', () => {
  expect(gridLabels([0, 10, 40], 320)).toEqual(['0', '20', '40', '60']);
});
