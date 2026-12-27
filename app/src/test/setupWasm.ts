import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { Game, initSync, mission_trees } from '../wasm-pkg/legatum.js';

initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
(globalThis as { __legatumClientCall?: (view: string, request: string) => string }).__legatumClientCall =
  (view, request) => Game.client_call(view, request);
(globalThis as { __legatumLobbyCall?: (request: string) => string }).__legatumLobbyCall =
  (request) => Game.lobby_call(request);
// The missions' words, as the app reads them once its engine is loaded (missions/catalog.ts).
(globalThis as { __legatumMissionTrees?: () => string }).__legatumMissionTrees = mission_trees;
