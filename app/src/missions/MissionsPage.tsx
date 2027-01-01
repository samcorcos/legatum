// The desktop's Missions page: what the victory race opens in a missions game. The whole tree at the left, the chosen
// mission's card beside it; a rival's tree, read only, from the crests in the head; the score ledger behind its own tab.
import { useEffect, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { feel } from '../feel';
import { acceptedOrders } from '../orders';
import { missionDecision } from '../turnFlow';
import { hiddenEmpire } from '../offerStatus';
import { possessiveName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView } from '../types';
import { PortraitRoundel } from '../ui/premium';
import { playerInk } from '../theme';
import { empireOfPlayer } from '../empires';
import { useMissionTree } from './catalog';
import { MissionActions, MissionCardBody } from './MissionCard';
import { MissionTree, reveal, TreeTodo } from './MissionTree';
import { beforeMissions, isYourMove, missionRows, missionsOpen, treeOwners, wonderToChoose, type MissionNode, type Slot } from './model';
import { useMissionsUi } from './state';

/** The mission a page opens on: one whose order the game refused, else one waiting for its world wonder, else one you can begin, else one under way, else one that scores, else the first. */
function firstSlot(view: PlayerView, rows: MissionNode[][], orders: Order[], live: Order[]): Slot {
  const all = rows.flat();
  const n = all.find((x) => x.refused) ?? all.find((x) => wonderToChoose(view, x, orders, live) === 'now') ?? all.find((x) => x.order) ?? all.find((x) => x.state !== 'active' && isYourMove(view, x, orders)) ?? all.find((x) => x.state === 'active') ?? all.find((x) => x.state === 'scored') ?? all[0]!;
  return { chapter: n.chapter, route: n.route };
}

/** Whose tree the page shows, its missions and the one chosen. */
function useMissionPage(view: PlayerView) {
  const ui = useMissionsUi();
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]);
  const live = errors?.length ? acceptedOrders(orders, errors) : orders;
  const readOnly = useGame(isReadOnlyObserver);
  const owners = treeOwners(view, (team) => hiddenEmpire(view, team));
  const player: PlayerId = ui.player !== null && owners.includes(ui.player) ? ui.player : view.me;
  const faction = view.players.find((p) => p.id === player)!.faction;
  const tree = useMissionTree(faction);
  const rows = tree ? missionRows(view, tree, player, orders) : [];
  const chosen = ui.slot;
  const node = chosen ? rows[chosen.chapter - 1]?.[chosen.route - 1] ?? null : null;
  return { ui, owners, player, faction, tree, rows, node, mine: player === view.me, readOnly, orders, live };
}

/** Yours and every met rival's crest: whose tree to read. */
function TreeOwners({ view, owners, player, onPick }: { view: PlayerView; owners: PlayerId[]; player: PlayerId; onPick(p: PlayerId): void }) {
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

/** Arrow keys walk the tree from the node in focus. Handled on the tree itself: the dialog around it stops every key there. */
function walkTree(e: KeyboardEvent<HTMLElement>) {
  const at = (e.target as HTMLElement).closest<HTMLElement>('.ms-node');
  const step = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
  if (!at || !step) return;
  // The nearest mission in that direction: the last row holds only one.
  const place = (n: HTMLElement) => n.dataset.at!.split('-').map(Number) as [number, number];
  const [row, col] = place(at);
  const next = [...e.currentTarget.querySelectorAll<HTMLElement>('.ms-node')].map((n) => ({ n, dr: place(n)[0] - row, dc: place(n)[1] - col }))
    .filter(({ dr, dc }) => (step[0] ? dr === step[0] : dr === 0 && dc * step[1]! > 0))
    .sort((a, b) => Math.abs(a.dc) - Math.abs(b.dc))[0]?.n;
  if (next) { e.preventDefault(); next.focus(); next.click(); }
}

export function MissionsPage({ view, close, closeRef, ledger }: { view: PlayerView; close(): void; closeRef: RefObject<HTMLButtonElement | null>; ledger: ReactNode }) {
  const p = useMissionPage(view);
  const { ui, tree, rows } = p;
  const choice = p.mine && !p.readOnly ? missionDecision(view, p.orders, p.live) : null;
  const slot = p.node ?? (tree ? firstSlot(view, rows, p.orders, p.live) : null);
  const node = slot ? rows[slot.chapter - 1]?.[slot.route - 1] ?? null : null;
  const select = (s: Slot) => { ui.set({ slot: s }); feel.select(); };
  const go = (s: Slot) => { select(s); reveal(s); };
  // The tree opens where you are in it.
  const shown = !!node && ui.tab === 'missions' && missionsOpen(view);
  useEffect(() => {
    if (!shown || !slot) return;
    const button = reveal(slot, false);
    // Return opens the required pair ready for the arrow keys.
    if (choice && ui.slot?.chapter === choice.slot.chapter) button?.focus({ preventScroll: true });
  }, [shown, p.player]); // eslint-disable-line react-hooks/exhaustive-deps
  const tabs = <div className="ms-tabs" role="tablist" aria-label="Victory">
    {([['missions', 'Missions'], ['ledger', 'Score ledger']] as const).map(([id, label]) => <button key={id} type="button" role="tab" aria-selected={ui.tab === id} className={ui.tab === id ? 'on' : ''} data-testid={`missions-tab-${id}`} onClick={() => { ui.set({ tab: id }); feel.select(); }}>{label}</button>)}
  </div>;
  if (ui.tab === 'ledger') return <>{tabs}{ledger}</>;
  if (!missionsOpen(view)) return <>
    {tabs}
    <div className="ms-later" data-testid="missions-later">
      <h2 id="vh-sheet-title">Missions</h2>
      <p>{beforeMissions(view)}</p>
      <button ref={closeRef} type="button" className="btn primary" onClick={close}>Back to the map</button>
    </div>
  </>;
  return <>
    {tabs}
    <header className="ms-head">
      <div>
        <h2 id="vh-sheet-title">{p.mine ? tree?.title ?? 'Missions' : upperFirst(`${possessiveName(withThe(empireOfPlayer(view, p.player)))} missions: ${tree?.title ?? ''}`)}</h2>
        {tree && <p className="ms-ambition">{choice ? `${choice.label} before ending your turn. You can stop it later.` : tree.ambition}</p>}
      </div>
      <TreeOwners view={view} owners={p.owners} player={p.player} onPick={(id) => ui.set({ player: id, slot: null })} />
      <button ref={closeRef} type="button" className="btn quiet vh-close" onClick={close} aria-label="Close missions">Close <kbd className="kbd">Esc</kbd></button>
    </header>
    {tree && p.mine && !p.readOnly && !view.finished && <TreeTodo view={view} tree={tree} rows={rows} orders={p.orders} live={p.live} onPick={go} />}
    {tree && node && <div className="ms-page" data-testid="missions-page">
      <div className="ms-scroll" onKeyDown={walkTree}><MissionTree view={view} tree={tree} rows={rows} orders={p.orders} live={p.live} mine={p.mine} selected={node} onSelect={select} /></div>
      <aside className="ms-card" aria-label={node.text.name} data-testid="mission-card" key={`${p.player}-${node.chapter}-${node.route}`}>
        <MissionCardBody view={view} node={node} tree={tree} mine={p.mine} orders={p.orders} />
        {p.mine && !p.readOnly && <footer className="ms-foot"><MissionActions view={view} node={node} orders={p.orders} onOpen={go} /></footer>}
      </aside>
    </div>}
  </>;
}
