import { speechRecognitionSupported } from '../../liveFeedback';
import type { Lobby } from '../../lobby';
import { LIVE_FEEDBACK_CONSENT_TEXT } from '../../useLiveFeedback';
import { SwitchRow } from '../kit/Page';

/** Opt-in voice feedback for the player setting up the game: solo, or the host of an online game. */
export function LiveFeedbackOption({ lobby, onChange }: { lobby: Lobby; onChange: (l: Lobby) => void }) {
  const speechSupported = speechRecognitionSupported();
  return <>
    <ul className="m-rows m-setup-teams">
      <li><SwitchRow label="Live game feedback" on={Boolean(lobby.liveFeedback && speechSupported)} disabled={!speechSupported} testid="setup-live-feedback"
        sub={speechSupported ? 'Dictate thoughts as you play' : 'Needs Chrome, Edge, or Safari'}
        onChange={(on) => onChange({ ...lobby, liveFeedback: on && speechSupported })} /></li>
    </ul>
    {lobby.liveFeedback && speechSupported && (
      <p className="m-hint" data-testid="live-feedback-note">{LIVE_FEEDBACK_CONSENT_TEXT} You can pause anytime.</p>
    )}
  </>;
}
