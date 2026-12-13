import { downloadCloudSave, getAccountSession, setCampaignOwner, setKnownCloudRevision, type CloudSaveSummary } from './accounts';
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
  // Claim ownership before continueAutosave so the post-load writeAutosave can sync updates cleanly;
  // if the load fails, no local autosave was written.
  if (session) {
    setCampaignOwner(summary.campaignId, session.account.id);
    if (typeof summary.revision === 'number') setKnownCloudRevision(summary.campaignId, summary.revision);
  }
  await useGame.getState().continueAutosave(record, save);
  const failure = useGame.getState().error;
  if (failure) {
    return { ok: false, error: failure };
  }
  return { ok: true };
}
