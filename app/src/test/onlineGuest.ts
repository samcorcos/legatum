// One saved game in two online rooms: in one the seat is a guest's, in the other it is the host's own connection, which
// is sent everything. What the guest's screens show must not tell the rooms apart.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { gunzipSync } from 'node:zlib';
import type { Event, Order, PlayerView } from '../types';
import { BrowserHost } from '../wasm-pkg/legatum.js';
import { currentGame } from './currentSave.mjs';

type Msg = { type: string; [k: string]: unknown };
export interface Told { view: PlayerView; events: Event[] }
export interface Room { first: PlayerView; orders(orders: Order[]): PlayerView; endTurn(): Told; free(): void }

/** A checked-in save with every empire up to `guest` played by a person, as people take the first seats. `strangers`: the guest has met nobody it is not at War or allied with. `betrayals`: some empires betrayed others lately. `chips`: decadence is on, and the first two empires are Egypt at work on a Royal Tomb, and each empire has a mission under way and one that scores while it holds a city. */
export function guestSave(name: string, guest: number, strangers: boolean, betrayals = false, chips = false): string {
  const file = resolve(process.cwd(), `e2e/saves/${name}.current.legatum.gz`);
  let game = currentGame((JSON.parse(gunzipSync(readFileSync(file)).toString('utf8')) as { game: string }).game);
  const players = (JSON.parse(game) as { players: unknown[] }).players.length;
  let at = 0;
  // Edited as text: the bitsets in a save exceed what JSON.stringify keeps.
  game = game.replace(/"is_human":(true|false)/g, () => `"is_human":${at++ % players <= guest}`);
  if (betrayals) {
    const turn = (JSON.parse(game) as { turn: number }).turn;
    const list = [[1, 4], [1, 6], [2, 3], [4, 6], [7, 0]].map(([by, against]) => ({ by, against, turn: turn - 3, until: turn + 17 }));
    game = game.replace('"contacts":', `"betrayals":${JSON.stringify(list)},"contacts":`);
  }
  if (chips) {
    game = game.replace('"setup":{', '"setup":{"rule_experiments":{"decadence_slope":20},').replaceAll('"faction":"Switzerland"', '"faction":"Egypt"')
      .replaceAll('"faction_goal_done":', '"tomb_work":true,"tomb_turns":6,"decadence_percent":8,"faction_goal_done":');
    const cities = Object.values((JSON.parse(game) as { cities: Record<string, { id: number; name: string; owner: number }> }).cities);
    let player = 0;
    game = game.replaceAll('"faction_goal_done":', () => {
      const own = cities.filter((c) => c.owner === player);
      player++;
      // Slots are numbered from 1, two to a chapter: chapter 1 under way, chapter 4 held.
      const record = (c: { id: number; name: string } | undefined, state: object) => ({ city: c?.id ?? 0, city_name: c?.name ?? '', started: 9, base_population: 1, counts: [], ...state });
      return `"missions":${JSON.stringify({ 1: record(own[0], { active: true }), 7: record(own.at(-1), { done: 30, scoring: true }) })},"faction_goal_done":`;
    });
  }
  if (!strangers) return game;
  for (const list of ['proposals', 'replies', 'calls', 'call_attempts']) game = emptied(game, list);
  return game.replace(/"contacts":(\[\[[\d,[\]]*\]\])/, (_, list: string) =>
    `"contacts":${JSON.stringify((JSON.parse(list) as number[][]).filter((pair) => !pair.includes(guest)))}`);
}

/** `game` with five missions done by empire `leader`, so it leads the race, and `members` in a coalition against it that has not gone to War yet. */
export function formingCoalition(game: string, leader: number, members: number[]): string {
  const turn = (JSON.parse(game) as { turn: number }).turn;
  const done = { city: 0, city_name: '', started: 9, base_population: 1, counts: [], done: 30, scoring: true };
  const missions = Object.fromEntries([1, 2, 3, 4, 5].map((slot) => [slot, done]));
  const pact = { target: leader, members: Object.fromEntries(members.map((m) => [m, turn - 1])), formed_turn: turn - 1 };
  let player = 0;
  return game.replaceAll('"faction_goal_done":', (goal) => (player++ === leader ? `"missions":${JSON.stringify(missions)},${goal}` : goal))
    .replace('"contacts":', `"pact":${JSON.stringify(pact)},"contacts":`);
}

/** `game` with the list or map called `name` empty: nobody writes to an empire that has not met them. */
function emptied(game: string, name: string): string {
  const from = game.indexOf(`"${name}":`) + name.length + 3;
  if (from < name.length + 3) return game;
  const open = game[from]!, shut = open === '[' ? ']' : '}';
  let depth = 0, to = from;
  do { depth += game[to] === open ? 1 : game[to] === shut ? -1 : 0; to++; } while (depth);
  return game.slice(0, from) + open + shut + game.slice(to);
}

/** The room of `save`, everyone seated, with the messages of the person in seat `guest`. `local` seats them on the host's own connection. */
export function openRoom(save: string, guest: number, local: boolean): Room {
  const names = (JSON.parse(save) as { players: { name: string }[] }).players.map((p) => p.name);
  const host = new BrowserHost(save);
  host.open_guest_seats();
  const inbox: Msg[][] = [];
  const conns: number[] = [];
  let gameId = '';
  const send = (who: number, msg: object): Msg[] => {
    host.receive(conns[who]!, JSON.stringify(msg), 0);
    for (const { conn, texts } of JSON.parse(host.drain(0)) as { conn: number; texts: string[] }[]) {
      (inbox[conns.indexOf(conn)] ??= []).push(...texts.map((t) => JSON.parse(t) as Msg));
    }
    return inbox.splice(who, 1, [])[0] ?? [];
  };
  const last = (got: Msg[], type: string) => {
    const found = got.findLast((m) => m.type === type);
    if (!found) throw new Error(`no ${type} in ${JSON.stringify(got).slice(0, 400)}`);
    return found;
  };
  const sit = (seat: number) => {
    conns.push(host.connect(seat === 0 || (local && seat === guest), 0));
    inbox[seat] = [];
    const { token } = last(send(seat, { type: 'game_take', seat }), 'seat_token');
    const got = send(seat, { type: 'join', seat, name: names[seat], token });
    gameId = last(got, 'welcome').game_id as string;
    return last(got, 'view').view as PlayerView;
  };
  for (let seat = 0; seat < guest; seat++) sit(seat);
  const first = sit(guest);
  let view = first;
  const act = (who: number, msg: object) => send(who, { ...msg, game_id: gameId, turn: view.turn });
  return {
    first,
    orders: (orders) => (view = (act(guest, { type: 'orders', orders }).findLast((m) => m.type === 'view')?.view as PlayerView | undefined) ?? view),
    endTurn: () => {
      for (let seat = 0; seat < guest; seat++) act(seat, { type: 'ready', ready: true });
      const got = act(guest, { type: 'ready', ready: true });
      const events = last(got, 'turn').events as Event[];
      view = last(got, 'view').view as PlayerView;
      return { view, events };
    },
    free: () => host.free(),
  };
}
