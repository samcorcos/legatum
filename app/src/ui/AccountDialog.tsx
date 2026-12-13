import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { calendarLabel, FACTION_INFO, factionName } from '../data';
import type { Faction } from '../types';
import {
  deleteAccount,
  deleteCloudSave,
  findImportableLocalSave,
  importLocalSaveToAccount,
  refreshCloudSaves,
  requestSignInCode,
  signOut,
  useAccount,
  verifySignInCode,
  type CloudSaveSummary,
} from '../platform/accounts';
import type { AutosaveRecord } from '../platform/autosaveStore';
import { resumeCloudSave as openCloudSave } from '../platform/cloudResume';
import { PRIVACY_URL } from '../platform/gameUpload';
import type { SaveFile } from '../store';
import './EndTurnConfirmation.css';
import './AccountDialog.css';

function cloudPeoplesLabel(save: CloudSaveSummary): string {
  const peoples = (save.faction ?? '').split(' & ').filter((f): f is Faction => f in FACTION_INFO);
  if (peoples.length > 0) {
    const names = peoples.map(factionName);
    return names.length > 2 ? `${names.slice(0, 2).join(', ')} +${names.length - 2}` : names.join(' & ');
  }
  return save.label || 'Saved game';
}

export function AccountDialog({
  onClose,
  onHostSave,
}: {
  onClose: () => void;
  onHostSave?: (save: SaveFile) => void;
}) {
  const { session, syncState, cloudSaves, loadingSaves } = useAccount();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  const [step, setStep] = useState<'email' | 'code'>('email');
  const [email, setEmail] = useState('');
  const [code, setCode] = useState('');
  const [devCode, setDevCode] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [resumingId, setResumingId] = useState<string | null>(null);
  const [importable, setImportable] = useState<AutosaveRecord | null>(null);
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    el.showModal();
    return () => el.close();
  }, []);

  useEffect(() => {
    if (!session) {
      setImportable(null);
      return;
    }
    void refreshCloudSaves();
    let live = true;
    void findImportableLocalSave().then((found) => { if (live) setImportable(found); });
    return () => { live = false; };
  }, [session?.account.id]);

  const sendCode = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!email.trim()) return setError('Enter your email address.');
    setBusy(true);
    setError(null);
    const res = await requestSignInCode(email);
    setBusy(false);
    if (!res.ok) return setError(res.error);
    setDevCode(res.devCode ?? null);
    setStep('code');
  };

  const submitCode = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = code.replace(/\s+/g, '');
    if (!/^\d{6}$/.test(cleaned)) return setError('Enter the 6-digit code from your email.');
    setBusy(true);
    setError(null);
    const res = await verifySignInCode(email, cleaned);
    setBusy(false);
    if (!res.ok) return setError(res.error);
    setCode('');
    setDevCode(null);
    setStep('email');
  };

  const resumeCloudSave = async (summary: CloudSaveSummary) => {
    setResumingId(summary.campaignId);
    setError(null);
    const result = await openCloudSave(summary, {
      onHostSave: onHostSave
        ? (save) => {
            onClose();
            onHostSave(save);
          }
        : undefined,
    });
    setResumingId(null);
    if (result.ok) onClose();
    else setError(result.error);
  };

  const handleImportLocal = async () => {
    if (!importable) return;
    setImporting(true);
    setError(null);
    const ok = await importLocalSaveToAccount(importable);
    setImporting(false);
    if (ok) setImportable(null);
    else setError('Could not sync this game right now. Check your connection and try again.');
  };

  const handleDeleteAccount = async () => {
    setBusy(true);
    setError(null);
    const res = await deleteAccount();
    setBusy(false);
    if (!res.ok) return setError(res.error);
    setConfirmDelete(false);
  };

  const statusLabel =
    syncState === 'syncing' ? 'Syncing…' : syncState === 'offline' ? 'Offline' : 'Synced';

  return (
    <dialog
      ref={dialog}
      className="modal end-turn-confirmation account-dialog"
      data-testid="account-dialog"
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy && !resumingId) onClose();
      }}
    >
      {!session ? (
        <>
          <h2 id={titleId}>Sign in</h2>
          {step === 'email' ? (
            <form onSubmit={(e) => void sendCode(e)}>
              <p>Continue your games on another device. We&apos;ll email you a 6-digit code — no password needed.</p>
              <div className="account-field">
                <label htmlFor="account-email-input">Email address</label>
                <input
                  id="account-email-input"
                  type="email"
                  autoComplete="email"
                  placeholder="you@example.com"
                  value={email}
                  disabled={busy}
                  onChange={(e) => setEmail(e.target.value)}
                  autoFocus
                />
              </div>
              {importable && (
            <div className="account-save-row" data-testid="import-local-save" style={{ marginBottom: 10 }}>
              <div className="account-save-info">
                <span className="account-save-title">
                  Local game on this device · Turn {importable.turn}
                </span>
                <span className="account-save-sub">
                  {importable.faction || importable.label} · not synced to any account yet
                </span>
              </div>
              <button
                type="button"
                className="btn"
                disabled={importing || busy}
                onClick={() => void handleImportLocal()}
              >
                {importing ? 'Syncing…' : 'Sync game'}
              </button>
            </div>
          )}

          {error && <p className="account-error" role="alert">{error}</p>}
              <div className="end-turn-actions">
                <button type="submit" className="btn primary" disabled={busy}>
                  {busy ? 'Sending…' : 'Send code'}
                </button>
                <button type="button" className="btn" disabled={busy} onClick={onClose}>
                  Cancel
                </button>
              </div>
              <p className="account-save-sub" style={{ marginTop: 10 }}>
                Your email is only used for sign-in and synced saves.{' '}
                <a href={PRIVACY_URL} target="_blank" rel="noreferrer">Privacy</a>
              </p>
            </form>
          ) : (
            <form onSubmit={(e) => void submitCode(e)}>
              <p>Enter the 6-digit code sent to <strong>{email.trim()}</strong>.</p>
              {devCode && (
                <p className="account-dev-hint" data-testid="dev-code-hint">
                  Local dev code: <strong>{devCode}</strong>
                </p>
              )}
              <div className="account-field">
                <label htmlFor="account-code-input">6-digit code</label>
                <input
                  id="account-code-input"
                  className="account-code-input"
                  type="text"
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  maxLength={7}
                  placeholder="000000"
                  value={code}
                  disabled={busy}
                  onChange={(e) => setCode(e.target.value)}
                  autoFocus
                />
              </div>
              {importable && (
            <div className="account-save-row" data-testid="import-local-save" style={{ marginBottom: 10 }}>
              <div className="account-save-info">
                <span className="account-save-title">
                  Local game on this device · Turn {importable.turn}
                </span>
                <span className="account-save-sub">
                  {importable.faction || importable.label} · not synced to any account yet
                </span>
              </div>
              <button
                type="button"
                className="btn"
                disabled={importing || busy}
                onClick={() => void handleImportLocal()}
              >
                {importing ? 'Syncing…' : 'Sync game'}
              </button>
            </div>
          )}

          {error && <p className="account-error" role="alert">{error}</p>}
              <div className="end-turn-actions">
                <button type="submit" className="btn primary" disabled={busy}>
                  {busy ? 'Signing in…' : 'Sign in'}
                </button>
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => {
                    setStep('email');
                    setCode('');
                    setError(null);
                  }}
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
            <span className={`account-status${syncState === 'offline' ? ' offline' : ''}`}>
              {statusLabel}
            </span>
          </div>

          <div className="account-section-head">
            <h3>Synced games</h3>
            <button
              type="button"
              className="btn quiet"
              disabled={loadingSaves}
              onClick={() => void refreshCloudSaves()}
            >
              {loadingSaves ? 'Refreshing…' : 'Refresh'}
            </button>
          </div>

          {loadingSaves && cloudSaves.length === 0 ? (
            <p className="account-save-sub">Looking for synced games…</p>
          ) : cloudSaves.length === 0 ? (
            <p className="account-save-sub">
              No synced games yet. Your active games sync automatically after each turn.
            </p>
          ) : (
            <div className="account-saves-list" data-testid="cloud-saves-list">
              {cloudSaves.map((s) => (
                <div key={s.campaignId} className="account-save-row">
                  <div className="account-save-info">
                    <span className="account-save-title">
                      {cloudPeoplesLabel(s)} · Turn {s.turn}
                    </span>
                    <span className="account-save-sub">
                      {calendarLabel(s.turn)} ·{' '}
                      {new Date(s.savedAt).toLocaleString(undefined, { dateStyle: 'short', timeStyle: 'short' })}
                    </span>
                  </div>
                  <div className="account-save-actions">
                    <button
                      type="button"
                      className="btn primary"
                      disabled={resumingId !== null || busy}
                      onClick={() => void resumeCloudSave(s)}
                    >
                      {resumingId === s.campaignId ? 'Loading…' : 'Continue'}
                    </button>
                    <button
                      type="button"
                      className="btn quiet"
                      aria-label={`Remove ${cloudPeoplesLabel(s)}`}
                      disabled={resumingId !== null || busy}
                      onClick={() => void deleteCloudSave(s.campaignId)}
                    >
                      ×
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}

          {importable && (
            <div className="account-save-row" data-testid="import-local-save" style={{ marginBottom: 10 }}>
              <div className="account-save-info">
                <span className="account-save-title">
                  Local game on this device · Turn {importable.turn}
                </span>
                <span className="account-save-sub">
                  {importable.faction || importable.label} · not synced to any account yet
                </span>
              </div>
              <button
                type="button"
                className="btn"
                disabled={importing || busy}
                onClick={() => void handleImportLocal()}
              >
                {importing ? 'Syncing…' : 'Sync game'}
              </button>
            </div>
          )}

          {error && <p className="account-error" role="alert">{error}</p>}

          {confirmDelete ? (
            <div className="account-danger-box">
              <p>
                Delete your account and all synced cloud saves? Games already saved on this device stay.
              </p>
              <div className="end-turn-actions">
                <button type="button" className="btn primary" disabled={busy} onClick={() => void handleDeleteAccount()}>
                  {busy ? 'Deleting…' : 'Delete permanently'}
                </button>
                <button type="button" className="btn" disabled={busy} onClick={() => setConfirmDelete(false)}>
                  Cancel
                </button>
              </div>
            </div>
          ) : (
            <div className="account-footer-links">
              <button
                type="button"
                className="account-delete-trigger"
                disabled={busy}
                onClick={() => setConfirmDelete(true)}
              >
                Delete account
              </button>
              <div className="account-save-actions">
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => void signOut()}
                >
                  Sign out
                </button>
                <button type="button" className="btn primary" disabled={busy} onClick={onClose}>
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
