// Phone-native opt-in Live Game Feedback (#2210): compact floating chip tucked under the menu medallion,
// plus a bottom sheet for first-time consent (starting recognition synchronously inside the tap handler
// to preserve the browser user gesture, #1920) and for viewing/deleting recent turn-stamped notes.
import { useEffect, useState } from 'react';
import { touchHaptic } from '../../feel/haptics';
import { LIVE_FEEDBACK_CONSENT_TEXT, useLiveFeedback } from '../../useLiveFeedback';
import { Icon } from '../../ui/index';
import './liveFeedback.css';

function ControlIcon({ kind }: { kind: 'pause' | 'resume' | 'retry' }) {
  if (kind === 'pause') {
    return (
      <svg viewBox="0 0 16 16" width={14} height={14} aria-hidden="true">
        <path d="M4.5 3v10M11.5 3v10" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
      </svg>
    );
  }
  if (kind === 'resume') {
    return (
      <svg viewBox="0 0 16 16" width={14} height={14} aria-hidden="true">
        <path d="M4.5 3.2 12.5 8l-8 4.8z" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 16 16" width={14} height={14} aria-hidden="true">
      <path d="M13 8a5 5 0 1 1-1.4-3.5M13 2.8v2.5h-2.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function LiveFeedbackChip() {
  const { enabled, consented, entries, last, snap, view, setEnabled, startWithGesture, togglePause, retry, deleteLast } = useLiveFeedback();
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!enabled) setOpen(false);
  }, [enabled]);

  useEffect(() => {
    if (!open && (!enabled || consented)) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (!consented) setEnabled(false);
      else setOpen(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, enabled, consented, setEnabled]);

  if (!enabled) return null;

  if (!consented) {
    return (
      <>
        <div className="m-dim" aria-hidden="true" onClick={() => setEnabled(false)} />
        <section
          className="m-fl m-sheet m-lf-sheet"
          role="dialog"
          aria-label="Live game feedback consent"
          data-testid="live-feedback-pill"
          data-status="consent"
          data-game-overlay=""
        >
          <header className="m-lf-head">
            <span className="m-lf-head-text">
              <h2>Live game feedback</h2>
              <span className="m-mut">Voice notes saved with this game</span>
            </span>
            <button type="button" className="m-x" aria-label="Close live game feedback consent" onClick={() => setEnabled(false)}>
              <Icon name="ui-cross" size={16} />
            </button>
          </header>
          <div className="m-sheet-body m-lf-body">
            <p className="m-lf-consent-text">{LIVE_FEEDBACK_CONSENT_TEXT}</p>
            <div className="m-lf-acts">
              <button
                type="button"
                className="m-lf-btn primary"
                onClick={() => { touchHaptic('commit'); startWithGesture(); }}
              >
                Start listening
              </button>
              <button
                type="button"
                className="m-lf-btn quiet"
                onClick={() => { touchHaptic('select'); setEnabled(false); }}
              >
                Cancel
              </button>
            </div>
          </div>
        </section>
      </>
    );
  }

  const { listening, paused, errored, offline, dotClass, caption, dotLabel } = view;
  const chipLabel = errored
    ? 'Mic stopped'
    : offline
      ? 'Offline'
      : paused
        ? 'Paused'
        : snap.status === 'restarting'
          ? 'Reconnecting…'
          : snap.status === 'starting'
            ? 'Starting…'
            : snap.interim
              ? snap.interim
              : last
                ? last.text
                : 'Listening';
  const controlKind = errored ? 'retry' : paused ? 'resume' : 'pause';
  const controlLabel = errored ? 'Retry microphone' : paused ? 'Resume live feedback' : 'Pause live feedback';

  return (
    <>
      <div
        className={`m-fl m-lf-chip${offline || errored ? ' attention' : ''}`}
        data-testid="live-feedback-pill"
        data-status={snap.status}
        data-offline={offline || undefined}
      >
        <button
          type="button"
          className="m-lf-chip-main"
          aria-label={`${dotLabel}: ${caption}. Open transcript`}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => { touchHaptic('select'); setOpen(true); }}
        >
          <span className={`m-lf-dot ${dotClass}`} aria-hidden="true" />
          <span className={`m-lf-bars${listening && snap.speaking ? ' speaking' : ''}`} aria-hidden="true">
            <i /><i /><i />
          </span>
          <span
            className={`m-lf-chip-text${snap.interim && !offline ? ' interim' : ''}${errored || offline ? ' err' : ''}`}
            data-testid="live-feedback-caption"
          >
            {chipLabel}
          </span>
        </button>
        <button
          type="button"
          className="m-lf-chip-act"
          aria-label={controlLabel}
          onClick={() => {
            touchHaptic('select');
            if (errored) retry();
            else togglePause();
          }}
        >
          <ControlIcon kind={controlKind} />
        </button>
      </div>

      {open && (
        <>
          <div className="m-dim" aria-hidden="true" onClick={() => setOpen(false)} />
          <section
            className="m-fl m-sheet m-lf-sheet"
            role="dialog"
            aria-label="Live game feedback"
            data-testid="live-feedback-sheet"
            data-game-overlay=""
          >
            <header className="m-lf-head">
              <span className="m-lf-head-status" aria-hidden="true">
                <span className={`m-lf-dot ${dotClass}`} />
                <span className={`m-lf-bars${listening && snap.speaking ? ' speaking' : ''}`}>
                  <i /><i /><i />
                </span>
              </span>
              <span className="m-lf-head-text">
                <h2>Live game feedback</h2>
                <span className={`m-mut${errored || offline ? ' m-lf-err' : ''}`}>
                  {errored || offline || snap.lastGapMs !== null
                    ? caption
                    : paused
                      ? 'Paused'
                      : snap.status === 'restarting'
                        ? 'Reconnecting…'
                        : snap.status === 'starting'
                          ? 'Starting mic…'
                          : 'Listening — speak anytime'}
                </span>
              </span>
              <button type="button" className="m-x" aria-label="Close live game feedback" onClick={() => setOpen(false)}>
                <Icon name="ui-cross" size={16} />
              </button>
            </header>
            <div className="m-sheet-body m-lf-body">
              {snap.interim && !offline && (
                <p className="m-lf-interim" data-testid="live-feedback-interim">{snap.interim}</p>
              )}
              {entries.length === 0 ? (
                <p className="m-lf-empty">Nothing recorded yet. Speak anytime while you play.</p>
              ) : (
                <ol className="m-lf-list" data-testid="live-feedback-list">
                  {[...entries].reverse().map((entry, idx) => (
                    <li key={`${entry.ts}-${entries.length - idx}`} className="m-lf-item">
                      <span className="m-lf-turn">T{entry.turn}</span>
                      <span className="m-lf-text">{entry.text}</span>
                    </li>
                  ))}
                </ol>
              )}
              <div className="m-lf-acts">
                {errored ? (
                  <button type="button" className="m-lf-btn primary" onClick={() => { touchHaptic('select'); retry(); }}>
                    Retry
                  </button>
                ) : (
                  <button type="button" className="m-lf-btn" onClick={() => { touchHaptic('select'); togglePause(); }}>
                    {paused ? 'Resume' : 'Pause'}
                  </button>
                )}
                {last && (
                  <button type="button" className="m-lf-btn" onClick={() => { touchHaptic('select'); deleteLast(); }}>
                    Delete last
                  </button>
                )}
                <button
                  type="button"
                  className="m-lf-btn quiet"
                  onClick={() => { touchHaptic('select'); setOpen(false); setEnabled(false); }}
                >
                  Turn off
                </button>
              </div>
            </div>
          </section>
        </>
      )}
    </>
  );
}
