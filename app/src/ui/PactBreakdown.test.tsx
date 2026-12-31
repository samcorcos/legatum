import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import type { PactView, PlayerView } from '../types';
import { meetEveryone } from '../test/meetEveryone';
import { FixtureClient } from '../test/fixtureEngine';
import { PactBreakdown } from './RivalWin';

const text = (view: PlayerView, pact: PactView) => renderToStaticMarkup(<PactBreakdown view={view} pact={pact} />).replace(/<[^>]+>/g, ' ').replaceAll('&#x27;', "'").replace(/\s+/g, ' ');

it('the coalition tooltip gives a total only when you know every army in it (#4644)', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const all = meetEveryone(client.view(0)), me = all.team;
  const knowing = (...met: number[]): PlayerView => ({ ...all, diplomacy: { ...all.diplomacy, met, relations: [] } });
  const pact: PactView = { target: 1, members: [me, 2], strength: 8297, target_strength: 8888, launch_percent: 100, parts: [
    { team: me, army: 520, reach: 100, counted: true, points: 520 },
    { team: 2, army: 7777, reach: 100, counted: true, points: 7777 },
  ] };
  expect(text(all, pact)).toMatch(/Total 8,297 .*Needed to declare War together: 8,888 army points/);

  const member = text(knowing(me, 1), pact);
  expect(member).toMatch(/An unknown empire: army strength unknown Needed .* You haven't met every member, so you can't tell/);
  expect(member).toContain('8,888');
  expect(member).not.toMatch(/Total|7,777|8,297/);

  const leader = text(knowing(me, 2), pact);
  expect(leader).toContain("You haven't met the leader, so you can't tell how close they are to declaring War.");
  expect(leader).not.toMatch(/Total|8,888|Needed|tiles/);
}, 30_000);
