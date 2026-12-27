// The Missions tab of the phone's Victory race page: the whole tree two missions to an Age, and a tap on a mission
// opens its card as a page of its own, with its one filled button in the dock.
import { MissionActions, MissionCardBody } from '../../../missions/MissionCard';
import { beforeMissions, missionsOpen } from '../../../missions/model';
import { MissionTree, TreeTodo } from '../../../missions/MissionTree';
import { TreeOwners, useMissionPage } from '../../../missions/MissionsPage';
import { empireOfPlayer } from '../../../empires';
import { possessiveName, upperFirst } from '../../../plural';
import { withThe } from '../../../resources';
import type { PlayerView } from '../../../types';
import { feel } from '../../../feel';
import { Page } from '../../kit/Page';

export function PhoneMissions({ view }: { view: PlayerView }) {
  const { ui, owners, player, tree, rows, node, mine, readOnly, orders } = useMissionPage(view);
  if (!missionsOpen(view)) return <div className="ms-phone" data-testid="missions-later"><p className="ms-why-text">{beforeMissions(view)}</p></div>;
  if (!tree) return null;
  const whose = mine ? null : `${upperFirst(possessiveName(withThe(empireOfPlayer(view, player))))} missions`;
  const open = (slot: { chapter: number; route: number }) => { ui.set({ slot }); feel.select(); };
  return <div className="ms-phone" data-testid="missions-page">
    <header className="ms-head">
      <div><h2>{tree.title}</h2><p className="ms-ambition">{tree.ambition}</p></div>
      <TreeOwners view={view} owners={owners} player={player} onPick={(id) => ui.set({ player: id, slot: null })} />
    </header>
    {whose && <p className="ms-why">{whose}</p>}
    {mine && !readOnly && !view.finished && <TreeTodo view={view} tree={tree} rows={rows} orders={orders} onPick={open} />}
    <MissionTree view={view} tree={tree} rows={rows} orders={orders} mine={mine} selected={null} onSelect={open} />
    {node && <Page key={`${player}-${node.chapter}-${node.route}`} modal title={node.text.name} className="ms-mpage" testid="mission-card" onBack={() => ui.set({ slot: null })} backLabel="Back to the missions"
      dock={mine && !readOnly ? <MissionActions view={view} node={node} orders={orders} onOpen={open} btn="m-btn" primary="m-btn pri" /> : undefined}>
      <MissionCardBody view={view} node={node} tree={tree} mine={mine} orders={orders} heading={false} />
    </Page>}
  </div>;
}
