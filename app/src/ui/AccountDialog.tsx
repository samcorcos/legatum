import { useEffect, useId, useRef } from 'react';
import { flushSync } from 'react-dom';
import { calendarLabel } from '../data';
import { refreshCloudSaves } from '../platform/accounts';
import {
  accountStatusBad,
  accountStatusLabel,
  canRefreshAccountFlow,
  cloudPeoplesLabel,
  isFlowBusy,
  isFlowMutating,
  savesListLine,
  useAccountFlow,
  useFocusAfterWait,
} from '../platform/accountFlow';
import { useTwoTap } from './useTwoTap';
import { PRIVACY_URL } from '../platform/gameUpload';
import type { SaveFile } from '../store';
import { Icon } from './index';
import { useCoarsePointer } from './useCoarsePointer';
import { useModalDialog } from './useModalDialog';
import { useRowsBelow } from './useRowsBelow';
import './EndTurnConfirmation.css';
import './AccountDialog.css';

function SyncedGames({ children }: { children: React.ReactNode }) {
  const list = useRef<HTMLDivElement>(null);
  const below = useRowsBelow(list, '.account-save-row');
  return (
    <>
      <div ref={list} className="account-saves-list" data-testid="cloud-saves-list">{children}</div>
      <div className="account-games-below">
        {below > 0 && `${below} more ${below === 1 ? 'game' : 'games'} below ↓`}
      </div>
    </>
  );
}

export function AccountDialog({
  onClose,
  onHostSave,
  onSignedIn,
}: {
  onClose: () => void;
  /** Opened to sign up for something: runs once signed in, in place of the account page. The opener puts this away. */
  onSignedIn?: () => void;
  onHostSave?: (save: SaveFile) => void;
}) {
  const flow = useAccountFlow({ onClose, onHostSave });
  const { session, cloudSaves, loadingSaves, phase, canClose, email, setEmail, code, setCode, importable } = flow;
  const signedIn = session !== null;
  useEffect(() => { if (signedIn) onSignedIn?.(); }, [signedIn]); // eslint-disable-line react-hooks/exhaustive-deps
  const titleId = useId();
  const deleteButton = useRef<HTMLButtonElement>(null);
  const back = () => { if (canClose) onClose(); };
  const { ref: dialog, dialogProps } = useModalDialog({ onClose: back, onNativeClose: 'reopen' });
  const sendCode = async (e: React.FormEvent) => { e.preventDefault(); await flow.sendCode(); };
  const submitCode = async (e: React.FormEvent) => { e.preventDefault(); await flow.submitCode(); };
  const resumeCloudSave = flow.resume;
  const handleImportLocal = flow.importLocal;

  // A synced game's × asks for a second click: one click never deletes a save.
  const remove = useTwoTap<string>();
  useEffect(() => {
    remove.disarm();
  }, [session, remove.disarm]);
  // A removed game takes its × away with it: the keyboard's focus then goes to Refresh, the nearest button that stays.
  const refreshButton = useRef<HTMLButtonElement>(null);
  const removing = useRef(false);
  useEffect(() => {
    if (!removing.current) return;
    removing.current = false;
    if (!dialog.current?.querySelector(':focus')) refreshButton.current?.focus();
  }, [cloudSaves]);
  // Back to the field after a refusal, to type again; to Refresh once you are signed in.
  const field = useRef<HTMLInputElement>(null);
  const busyWait = isFlowBusy(phase);
  useFocusAfterWait(busyWait, session ? refreshButton : field);
  // A synced game that did not open: back to its own Continue, to try again.
  const continued = useRef<HTMLButtonElement | null>(null);
  useFocusAfterWait(phase.kind === 'resumingSave', continued);
  // A tablet gets this window too, and is told to tap.
  const press = useCoarsePointer() ? 'Tap' : 'Click';
  const mutating = isFlowMutating(phase);
  const refreshDisabled = !canRefreshAccountFlow(phase, loadingSaves);
  const error = 'error' in phase ? phase.error : null;

  const isSignedOutPhase =
    phase.kind === 'signedOutEmail' ||
    phase.kind === 'sendingCode' ||
    phase.kind === 'signedOutCode' ||
    phase.kind === 'verifyingCode';

  const visibleImportable = !isSignedOutPhase && session ? importable : null;
  const listLine = savesListLine(flow, !!visibleImportable, press);
  const statusLabel = accountStatusLabel(flow, !!visibleImportable);
  const showingDeleteConfirm =
    phase.kind === 'confirmDeleteAccount' || (phase.kind === 'deletingAccount' && phase.fromConfirm);

  return (
    <dialog
      {...dialogProps}
      className="modal end-turn-confirmation account-dialog"
      data-testid="account-dialog"
      data-game-overlay=""
      aria-labelledby={titleId}
    >
      {isSignedOutPhase || !session ? (
        <>
          <h2 id={titleId}>{onSignedIn ? 'Create a free account' : 'Sign in or create an account'}</h2>
          {phase.kind === 'signedOutEmail' || phase.kind === 'sendingCode' ? (
            <form onSubmit={(e) => void sendCode(e)}>
              <p>A free account lets you play every faction, use Large maps, start games with up to 8 empires, and continue your games on another device.</p>
              <p>We&apos;ll email you a 6&#8209;digit code, so you don&apos;t need a password.{onSignedIn && ' If you already have an account, the code signs you in.'}</p>
              <div className="account-field">
                <label htmlFor="account-email-input">Email address</label>
                <input
                  ref={field}
                  id="account-email-input"
                  type="email"
                  autoComplete="email"
                  placeholder="you@example.com"
                  value={email}
                  // Not `disabled`, which would drop the focus: after a refusal you type again.
                  readOnly={phase.kind === 'sendingCode'}
                  onChange={(e) => setEmail(e.target.value)}
                  autoFocus
                />
              </div>
              {error && <p className="account-error" role="alert">{error}</p>}
              <div className="end-turn-actions">
                <button type="submit" className="btn primary" disabled={phase.kind === 'sendingCode'}>
                  {phase.kind === 'sendingCode' ? 'Sending…' : 'Send code'}
                </button>
                <button type="button" className="btn" disabled={!canClose} onClick={back}>
                  Cancel
                </button>
              </div>
              <p className="account-save-sub" style={{ marginTop: 10 }}>
                We use your email to sign you in, and may email you about Legatum.{' '}
                <a href={PRIVACY_URL} target="_blank" rel="noreferrer">Privacy</a>
              </p>
            </form>
          ) : (
            <form onSubmit={(e) => void submitCode(e)}>
              <p>Enter the 6&#8209;digit code sent to <strong>{email.trim()}</strong>.</p>
              {(phase.kind === 'signedOutCode' || phase.kind === 'verifyingCode') && phase.devCode && (
                <p className="account-dev-hint" data-testid="dev-code-hint">
                  Local dev code: <strong>{phase.devCode}</strong>
                </p>
              )}
              <div className="account-field">
                <label htmlFor="account-code-input">6&#8209;digit code</label>
                <input
                  ref={field}
                  id="account-code-input"
                  className="account-code-input"
                  type="text"
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  maxLength={7}
                  placeholder="000000"
                  value={code}
                  readOnly={phase.kind === 'verifyingCode'}
                  onChange={(e) => setCode(e.target.value)}
                  autoFocus
                />
              </div>
              {error && <p className="account-error" role="alert">{error}</p>}
              <div className="end-turn-actions">
                <button type="submit" className="btn primary" disabled={phase.kind === 'verifyingCode'}>
                  {phase.kind === 'verifyingCode' ? 'Signing in…' : 'Sign in'}
                </button>
                <button
                  type="button"
                  className="btn"
                  disabled={phase.kind === 'verifyingCode'}
                  onClick={flow.changeEmail}
                >
                  Change email
                </button>
              </div>
            </form>
          )}
        </>
      ) : (
        <>
          <h2 id={titleId}>Account</h2>
          <div className="account-header-meta">
            <span className="account-email">{session.account.email}</span>
            <span role="status" className={`account-status${accountStatusBad(flow) ? ' offline' : ''}`}>
              {statusLabel}
            </span>
          </div>

          <div className="account-section-head">
            <h3>Synced games</h3>
            <button
              ref={refreshButton}
              type="button"
              className="btn"
              // Not `disabled`, which would drop the keyboard's focus.
              aria-disabled={refreshDisabled}
              onClick={() => { if (!refreshDisabled) void refreshCloudSaves(); }}
            >
              {loadingSaves ? 'Refreshing…' : 'Refresh'}
            </button>
          </div>

          {listLine && <p className="account-save-sub account-empty">{listLine}</p>}
          {cloudSaves.length > 0 && (
            <SyncedGames>
              {cloudSaves.map((s) => {
                const armed = remove.armed === s.campaignId;
                const resumingThis = phase.kind === 'resumingSave' && phase.campaignId === s.campaignId;
                return <div key={s.campaignId} className={`account-save-row${armed ? ' armed' : ''}`}>
                  <div className="account-save-info">
                    <span className="account-save-title">
                      {cloudPeoplesLabel(s)} · Turn {s.turn}
                    </span>
                    <span className="account-save-sub">
                      {armed ? `${press} × again to remove this synced game`
                        : `${calendarLabel(s.turn)} · ${new Date(s.savedAt).toLocaleString(undefined, { dateStyle: 'short', timeStyle: 'short' })}`}
                    </span>
                  </div>
                  <div className="account-save-actions">
                    <button
                      type="button"
                      className="btn"
                      disabled={mutating}
                      onClick={(e) => { continued.current = e.currentTarget; remove.disarm(); void resumeCloudSave(s); }}
                    >
                      {resumingThis ? 'Loading…' : 'Continue'}
                    </button>
                    <button
                      type="button"
                      className="btn quiet account-save-remove"
                      aria-label={armed ? `${press} again to remove ${cloudPeoplesLabel(s)}` : `Remove ${cloudPeoplesLabel(s)}`}
                      disabled={mutating}
                      onClick={() => { if (remove.tap(s.campaignId)) { removing.current = true; void flow.removeSave(s.campaignId); } }}
                    >
                      <Icon name="ui-cross" size={14} />
                    </button>
                  </div>
                </div>;
              })}
            </SyncedGames>
          )}

          {visibleImportable && (
            <div className="account-save-row" data-testid="import-local-save" style={{ marginBottom: 10 }}>
              <div className="account-save-info">
                <span className="account-save-title">
                  Turn {visibleImportable.turn} on this device
                </span>
                <span className="account-save-sub">
                  {cloudPeoplesLabel(visibleImportable)} · not synced
                </span>
              </div>
              <button
                type="button"
                className="btn"
                disabled={mutating}
                onClick={() => { remove.disarm(); void handleImportLocal(); }}
              >
                {phase.kind === 'importingSave' ? 'Syncing…' : 'Sync'}
              </button>
            </div>
          )}

          {error && <p className="account-error" role="alert">{error}</p>}

          {/* Keyed, or React turns Done into Cancel in place and `autoFocus` never runs. */}
          {showingDeleteConfirm ? (
            <div key="confirm" className="account-danger-box">
              {/* One sentence a line: no word is left alone on the second, and no phrase is split. */}
              <p>
                <span>Delete your account and all your synced games?</span>{' '}
                <span>Games on this device stay.</span>
              </p>
              <div className="end-turn-actions">
                {/* The safe choice leads and holds the focus; the one that deletes is a red outline, never filled. */}
                <button
                  type="button"
                  className="btn"
                  autoFocus
                  disabled={phase.kind === 'deletingAccount'}
                  onClick={() => { flushSync(() => flow.cancelDeleteAccount()); deleteButton.current?.focus(); }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn danger"
                  disabled={phase.kind === 'deletingAccount'}
                  onClick={() => void flow.removeAccount()}
                >
                  {phase.kind === 'deletingAccount' ? 'Deleting…' : 'Delete permanently'}
                </button>
              </div>
            </div>
          ) : (
            <div className="account-footer-links">
              <button
                ref={deleteButton}
                type="button"
                className="account-delete-trigger"
                disabled={mutating}
                onClick={() => { remove.disarm(); flow.promptDeleteAccount(); }}
              >
                Delete account
              </button>
              <div className="account-save-actions">
                <button
                  type="button"
                  className="btn"
                  disabled={busyWait}
                  onClick={() => { remove.disarm(); flow.signOut(); }}
                >
                  Sign out
                </button>
                <button type="button" className="btn primary" disabled={!canClose} onClick={back}>
                  Done
                </button>
              </div>
            </div>
          )}
        </>
      )}
    </dialog>
  );
}
