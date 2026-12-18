import { LIVE_FEEDBACK_CONSENT_TEXT, useLiveFeedback } from '../useLiveFeedback';
import './liveFeedback.css';

export { gapWords, OFFLINE_ALERT_AFTER_MS, OFFLINE_ALERT_REPEAT_MS } from '../useLiveFeedback';

const keepMapFocus = (e: React.MouseEvent) => e.preventDefault();

/**
 * Unmistakable, non-intrusive HUD pill shown only when opt-in Live Game Feedback is enabled (#1888).
 * Red dot is driven strictly by Web Speech onstart/onend/onerror; 3-bar indicator animates on
 * onspeechstart/onspeechend; buttons never steal keyboard focus or hotkeys.
 */
export function LiveFeedbackPill() {
  const { enabled, consented, last, snap, view, setEnabled, startWithGesture, togglePause, retry, deleteLast } = useLiveFeedback();

  if (!enabled) return null;

  if (!consented) {
    return (
      <aside className="lf-pill lf-consent" data-testid="live-feedback-pill" data-status="consent" aria-label="Live game feedback consent">
        <span className="lf-consent-text">{LIVE_FEEDBACK_CONSENT_TEXT}</span>
        <span className="lf-controls">
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={startWithGesture}>
            Start listening
          </button>
          <button type="button" className="lf-btn quiet" tabIndex={-1} onMouseDown={keepMapFocus} onClick={() => setEnabled(false)}>
            Cancel
          </button>
        </span>
      </aside>
    );
  }

  const { listening, paused, errored, offline, dotClass, caption, dotLabel } = view;

  return (
    <aside className={`lf-pill${offline || errored ? ' attention' : ''}`} data-testid="live-feedback-pill" data-status={snap.status} data-offline={offline || undefined} aria-label="Live game feedback">
      <span className={`lf-dot ${dotClass}`} title={dotLabel} aria-hidden="true" />
      <span className={`lf-bars${listening && snap.speaking ? ' speaking' : ''}`} aria-hidden="true">
        <i /><i /><i />
      </span>
      <span className={`lf-caption${snap.interim && !offline ? ' interim' : ''}${errored || offline ? ' err' : ''}`} data-testid="live-feedback-caption" title={caption}>
        {caption}
      </span>
      <span className="lf-controls">
        {/* Retry only for a stopped mic; an outage retries on its own, and the player can still pause it. */}
        {errored ? (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={retry}>
            Retry
          </button>
        ) : (
          <button type="button" className="lf-btn" tabIndex={-1} onMouseDown={keepMapFocus} onClick={togglePause}>
            {paused ? 'Resume' : 'Pause'}
          </button>
        )}
        {last && (
          <button type="button" className="lf-btn quiet" tabIndex={-1} onMouseDown={keepMapFocus}
            onClick={() => deleteLast()} title="Delete last captured line">
            Delete last
          </button>
        )}
      </span>
    </aside>
  );
}
