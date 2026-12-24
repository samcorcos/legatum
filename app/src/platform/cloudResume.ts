import { downloadCloudSave, getAccountSession, playerSignedOut, setCampaignOwner, setKnownCloudRevision, setRecordBaseRevision, type CloudSaveSummary } from './accounts';
import type { AutosaveRecord } from './autosaveStore';
import { needsOnlineHost, parseAutosave, useGame, type SaveFile } from '../store';

export type CloudResumeResult =
  | { ok: true }
  /** `downloadFailed`: the save never arrived, so the same game is worth trying again. `signedOut`: who ended the sign-in
   *  meanwhile. A player who did it, or has signed in again since, needs no message; `server` means it had expired. */
  | { ok: false; error: string; downloadFailed?: boolean; signedOut?: 'player' | 'server' };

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
    /** Asked once the download ends: false when the player has gone elsewhere, and then nothing opens. */
    stillWanted?: () => boolean;
  } = {},
): Promise<CloudResumeResult> {
  const session = getAccountSession();
  const text = await downloadCloudSave(summary.campaignId);
  if (options.stillWanted && !options.stillWanted()) return { ok: false, error: '' };
  const now = getAccountSession();
  if (!text && session && now !== session) {
    return { ok: false, error: 'You were signed out. Sign in again to open your synced games.', signedOut: now || playerSignedOut() ? 'player' : 'server' };
  }
  if (!text) {
    return {
      ok: false,
      error: 'Could not download your synced game. Check your connection and try again.',
      downloadFailed: true,
    };
  }
  const save = parseAutosave(text);
  if (!save) {
    return { ok: false, error: 'Your synced game could not be read. Try the device you last played it on.' };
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
  // openSave adopts summary.revision once the save has loaded, before its first autosave uploads; a cross-build handoff
  // carries it too, never an older tab revision. Ownership is set only after continueAutosave succeeds.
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
