import { downloadCloudSave, getAccountSession, setCampaignOwner, setKnownCloudRevision, setRecordBaseRevision, type CloudSaveSummary } from './accounts';
import type { AutosaveRecord } from './autosaveStore';
import { needsOnlineHost, parseAutosave, useGame, type SaveFile } from '../store';

export type CloudResumeResult =
  | { ok: true }
  | { ok: false; error: string; downloadFailed?: boolean };

/**
 * Shared cloud-save resume path used by both TitleScreen and AccountDialog.
 *
 * Never writes to local autosaveStore before the engine accepts the save:
 * `continueAutosave` -> `openSave` commits local autosaves only after `client.load()` succeeds,
 * preserving the player's local autosave history if a cloud save fails to download or load.
 */
export async function resumeCloudSave(
  summary: CloudSaveSummary,
  options: {
    onHostSave?: (save: SaveFile) => void;
    hostUnavailableError?: string;
  } = {},
): Promise<CloudResumeResult> {
  const session = getAccountSession();
  const text = await downloadCloudSave(summary.campaignId);
  if (!text) {
    return {
      ok: false,
      error: 'Could not download your synced game. Check your connection and try again.',
      downloadFailed: true,
    };
  }
  const save = parseAutosave(text);
  if (!save) {
    return { ok: false, error: 'Your synced save could not be read.', downloadFailed: true };
  }
  if (needsOnlineHost(save)) {
    const online = useGame.getState().online;
    if (online?.relay && options.onHostSave) {
      options.onHostSave(save);
      return { ok: true };
    }
    return {
      ok: false,
      error: options.hostUnavailableError ?? 'This game has other players. Open it from the Title screen to host it online.',
    };
  }
  const record: AutosaveRecord = {
    id: `${summary.campaignId}:${save.turn}`,
    campaign: summary.campaignId,
    turn: save.turn,
    savedAt: save.savedAt,
    label: summary.label,
    faction: summary.faction,
    text,
  };
  // Adopt downloaded revision and ownership ONLY after continueAutosave succeeds without error;
  // pass summary.revision explicitly so cross-build handoff carries the downloaded revision, never an older tab revision.
  await useGame.getState().continueAutosave(record, save, summary.revision);
  const failure = useGame.getState().error;
  if (failure) {
    return { ok: false, error: failure };
  }
  if (session) {
    setCampaignOwner(summary.campaignId, session.account.id);
    if (typeof summary.revision === 'number') {
      setKnownCloudRevision(summary.campaignId, summary.revision);
      setRecordBaseRevision(summary.campaignId, save.turn, save.savedAt, summary.revision);
    }
  }
  return { ok: true };
}
