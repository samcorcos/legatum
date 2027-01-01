import { readdirSync, readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
const dir = resolve('app/src/wasm-pkg');
const m = await import(pathToFileURL(`${dir}/legatum.js`));
m.initSync({ module: readFileSync(`${dir}/legatum_bg.wasm`) });
const all = { goal: [], seat: [] };
for (const f of readdirSync('out').filter((f) => f.endsWith('.save'))) {
  const [me, city, army] = readFileSync(`out/${f.replace('.save', '.meta')}`, 'utf8').split(' ').map(Number);
  const json = readFileSync(`out/${f}`, 'utf8');
  const seat = [], goal = [];
  const g = m.Game.load(json);
  const view = g.view(me);
  const orders = JSON.stringify([{ type: 'SetWarGoal', cities: [city] }]);
  let n = 0;
  for (let i = 0; i < 4; i++) { const t = performance.now(); n = JSON.parse(m.war_goal_preview(view, orders)).orders.length; goal.push(performance.now() - t); }
  for (let k = 0, left = 1; left && k < 12; k++) { const t = performance.now(); left = g.plan_ahead(); seat.push(performance.now() - t); }
  const best = Math.min(...goal), mean = seat.reduce((a, b) => a + b, 0) / seat.length;
  all.goal.push(best); all.seat.push(...seat);
  console.log(`TIME ${f} army=${army} orders=${n} goal_first=${goal[0].toFixed(0)} goal_best=${best.toFixed(0)} seat_mean=${mean.toFixed(0)} seat_max=${Math.max(...seat).toFixed(0)}`);
}
const med = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
console.log(`TIME all goal median=${med(all.goal).toFixed(0)} max=${Math.max(...all.goal).toFixed(0)} seat median=${med(all.seat).toFixed(0)} max=${Math.max(...all.seat).toFixed(0)}`);
