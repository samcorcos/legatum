// The desktop's Missions page: what the victory race opens in a missions game. The whole tree at the left, the chosen
// mission's card beside it; a rival's tree, read only, from the crests in the head; the score ledger behind its own tab.
import { useEffect, type ReactNode, type RefObject } from 'react';
import { feel } from '../feel';
import { hiddenEmpire } from '../offerStatus';
import { possessiveName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerId, PlayerView } from '../types';
import { PortraitRoundel } from '../ui/premium';
import { playerInk } from '../theme';
import { empireOfPlayer } from '../empires';
import { useMissionTree } from './catalog';
import { MissionActions, MissionCardBody } from './MissionCard';
import { MissionTree } from './MissionTree';
import { missionRows, treeOwners, type MissionNode, type Slot } from './model';
import { useMissionsUi } from './state';

/** The mission a page opens on: one under way, else one you can begin, else the first. */
export function firstSlot(rows: MissionNode[][]): Slot {
  const all = rows.flat();
  const n = all.find((x) => x.order) ?? all.find((x) => x.state === 'active') ?? all.find((x) => x.state === 'available') ?? all.find((x) => x.state === 'scored') ?? all[0]!;
  return { chapter: n.chapter, route: n.route };
}

/** Whose tree the page shows, its missions and the one chosen: shared by the desktop page and the phone's. */
export function useMissionPage(view: PlayerView) {
  const ui = useMissionsUi();
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const readOnly = useGame(isReadOnlyObserver);
  const owners = treeOwners(view, (team) => hiddenEmpire(view, team, orders, errors));
  const player: PlayerId = ui.player !== null && owners.includes(ui.player) ? ui.player : view.me;
  const faction = view.players.find((p) => p.id === player)!.faction;
  const tree = useMissionTree(faction);
  const rows = tree ? missionRows(view, tree, player, orders) : [];
  const chosen = ui.slot;
  const node = chosen ? rows[chosen.chapter - 1]?.[chosen.route - 1] ?? null : null;
  return { ui, owners, player, faction, tree, rows, node, mine: player === view.me, readOnly };
}

/** Yours and every met rival's crest: whose tree to read. */
export function TreeOwners({ view, owners, player, onPick }: { view: PlayerView; owners: PlayerId[]; player: PlayerId; onPick(p: PlayerId): void }) {
  if (owners.length < 2) return null;
  return <div className="ms-owners" role="group" aria-label="Whose missions">
    {owners.map((id) => {
      const p = view.players.find((x) => x.id === id)!;
      const name = id === view.me ? 'Your missions' : upperFirst(`${possessiveName(withThe(empireOfPlayer(view, id)))} missions`);
      return <button key={id} type="button" aria-pressed={id === player} className={id === player ? 'on' : ''} aria-label={name} title={name} data-testid={`mission-owner-${id}`} onClick={() => { onPick(id); feel.select(); }}>
        <PortraitRoundel faction={p.faction} size={30} color={playerInk(id)} />
      </button>;
    })}
  </div>;
}

export function MissionsPage({ view, close, closeRef, ledger }: { view: PlayerView; close(): void; closeRef: RefObject<HTMLButtonElement | null>; ledger: ReactNode }) {
  const p = useMissionPage(view);
  const { ui, tree, rows } = p;
  const slot = p.node ?? (tree ? firstSlot(rows) : null);
  const node = slot ? rows[slot.chapter - 1]?.[slot.route - 1] ?? null : null;
  const select = (s: Slot) => { ui.set({ slot: s }); feel.select(); };
  // Arrow keys walk the tree from the node in focus.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const at = (e.target as HTMLElement | null)?.closest<HTMLElement>('.ms-node');
      const step = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
      if (!at || !step) return;
      // The nearest mission in that direction: the last row holds only one.
      const place = (n: HTMLElement) => n.dataset.at!.split('-').map(Number) as [number, number];
      const [row, col] = place(at);
      const next = [...document.querySelectorAll<HTMLElement>('.ms-node')].map((n) => ({ n, dr: place(n)[0] - row, dc: place(n)[1] - col }))
        .filter(({ dr, dc }) => (step[0] ? dr === step[0] : dr === 0 && dc * step[1]! > 0))
        .sort((a, b) => Math.abs(a.dc) - Math.abs(b.dc))[0]?.n;
      if (next) { e.preventDefault(); next.focus(); next.click(); }
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, []);
  const tabs = <div className="ms-tabs" role="tablist" aria-label="Victory">
    {([['missions', 'Missions'], ['ledger', 'Score ledger']] as const).map(([id, label]) => <button key={id} type="button" role="tab" aria-selected={ui.tab === id} className={ui.tab === id ? 'on' : ''} data-testid={`missions-tab-${id}`} onClick={() => { ui.set({ tab: id }); feel.select(); }}>{label}</button>)}
  </div>;
  if (ui.tab === 'ledger') return <>{tabs}{ledger}</>;
  return <>
    {tabs}
    <header className="ms-head">
      <div>
        <h2 id="vh-sheet-title">{p.mine ? tree?.title ?? 'Missions' : upperFirst(`${possessiveName(withThe(empireOfPlayer(view, p.player)))} missions: ${tree?.title ?? ''}`)}</h2>
        {tree && <p className="ms-ambition">{tree.ambition}</p>}
      </div>
      <TreeOwners view={view} owners={p.owners} player={p.player} onPick={(id) => ui.set({ player: id, slot: null })} />
      <button ref={closeRef} type="button" className="btn quiet vh-close" onClick={close} aria-label="Close missions">Close <kbd className="kbd">Esc</kbd></button>
    </header>
    {tree && node && <div className="ms-page" data-testid="missions-page">
      <div className="ms-scroll"><MissionTree view={view} tree={tree} rows={rows} mine={p.mine} selected={node} onSelect={select} /></div>
      <aside className="ms-card" aria-label={node.text.name} data-testid="mission-card" key={`${p.player}-${node.chapter}-${node.route}`}>
        <MissionCardBody view={view} node={node} tree={tree} mine={p.mine} />
        {p.mine && !p.readOnly && <footer className="ms-foot"><MissionActions view={view} node={node} onOpen={select} /></footer>}
      </aside>
    </div>}
  </>;
}
