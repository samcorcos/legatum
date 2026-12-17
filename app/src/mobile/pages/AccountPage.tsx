// Account on a phone (the menu's Account or Sign in row, and Settings' Account row): a page, never the desktop dialog.
// Signed out it asks for an email, then the 6-digit code, with the step's one filled button in the dock. Signed in it
// lists the synced games as rows (Continue on each), then Sign out, and Delete account armed by a second tap. The steps
// are the desktop dialog's (platform/accountFlow.ts).
import { useEffect, useRef, useState } from 'react';
import { calendarLabel } from '../../data';
import { feel } from '../../feel';
import { deleteCloudSave, refreshCloudSaves, signOut } from '../../platform/accounts';
import { cloudPeoplesLabel, syncStatusLabel, useAccountFlow } from '../../platform/accountFlow';
import { PRIVACY_URL } from '../../platform/gameUpload';
import type { SaveFile } from '../../store';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { Page } from '../kit/Page';
import './turnPages.css';

export function AccountPage({ onClose, onHostSave, modal = true }: { onClose: () => void; onHostSave?: (save: SaveFile) => void; modal?: boolean }) {
  const flow = useAccountFlow({ onClose, onHostSave });
  const { session, syncState, cloudSaves, loadingSaves, step, email, code, devCode, busy, resumingId, importable, importing, error } = flow;
  const [deleting, setDeleting] = useState(false);
  const disarm = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(disarm.current), []);
  const back = () => { if (!busy && !resumingId) onClose(); };

  const importRow = importable && <li data-testid="import-local-save">
    <div className="m-row">
      <span className="m-row-art m-emblem"><LineIcon name="save" /></span>
      <span className="m-row-text"><span className="m-row-line"><b>Turn {importable.turn}</b> on this phone</span><small>{importable.faction || importable.label} · not synced yet</small></span>
      <button type="button" className="m-btn m-row-btn" disabled={importing || busy} onClick={() => void flow.importLocal()}>{importing ? 'Syncing…' : 'Sync'}</button>
    </div>
  </li>;
  const alert = error && <p className="m-alert" role="alert">{error}</p>;

  if (!session) {
    const onEmail = step === 'email';
    const submit = (e: React.FormEvent) => { e.preventDefault(); feel.select(); void (onEmail ? flow.sendCode() : flow.submitCode()); };
    return (
      <Page modal={modal} title="Sign in" backLabel="Close sign in" onBack={back} className="m-account" testid="account-page"
        dock={<>
          {!onEmail && <button type="button" className="m-link m-dock-link" disabled={busy} onClick={flow.changeEmail}>Change email</button>}
          <button type="submit" form="m-account-form" className="m-go" data-primary-action disabled={busy}>{onEmail ? (busy ? 'Sending…' : 'Send code') : busy ? 'Signing in…' : 'Sign in'}</button>
        </>}>
        <form id="m-account-form" onSubmit={submit}>
          {onEmail ? <>
            <p className="m-hint">Keep your games across devices. We email you a 6-digit code: no password.</p>
            <label className="m-label" htmlFor="m-account-email">Email address</label>
            <div className="m-field"><input id="m-account-email" className="m-input" type="email" autoComplete="email" placeholder="you@example.com" value={email} disabled={busy}
              aria-invalid={!!error || undefined} onChange={(e) => flow.setEmail(e.target.value)} /></div>
          </> : <>
            <p className="m-hint">Enter the 6-digit code sent to <b>{email.trim()}</b>.</p>
            {devCode && <p className="m-hint" data-testid="dev-code-hint">Local dev code: <b>{devCode}</b></p>}
            <label className="m-label" htmlFor="m-account-code">6-digit code</label>
            <div className="m-field"><input id="m-account-code" className="m-input m-code" type="text" inputMode="numeric" autoComplete="one-time-code" maxLength={7} placeholder="000000"
              value={code} disabled={busy} aria-invalid={!!error || undefined} onChange={(e) => flow.setCode(e.target.value)} /></div>
          </>}
        </form>
        {alert}
        {importRow && <ul className="m-rows">{importRow}</ul>}
        <p className="m-foot-line">Your email is only used for sign-in and synced saves. <a href={PRIVACY_URL} target="_blank" rel="noreferrer">Privacy</a></p>
      </Page>
    );
  }

  return (
    <Page modal={modal} title="Account" backLabel="Close account" onBack={back} side={syncStatusLabel(syncState)} className="m-account" testid="account-page">
      <p className="m-hint m-account-email" data-testid="account-email">{session.account.email}</p>
      <h2 className="m-sec">Synced games
        <span className="m-grow" />
        <button type="button" className="m-link m-sec-link" disabled={loadingSaves} onClick={() => void refreshCloudSaves()}>{loadingSaves ? 'Refreshing…' : 'Refresh'}</button>
      </h2>
      {loadingSaves && cloudSaves.length === 0 ? <p className="m-hint">Looking for synced games…</p>
        : cloudSaves.length === 0 && !importable ? <p className="m-hint">No synced games yet. Your games sync after each turn.</p>
        : <ul className="m-rows" data-testid="cloud-saves-list">
          {cloudSaves.map((s) => <li key={s.campaignId}>
            <div className="m-row">
              <span className="m-row-text"><span className="m-row-line"><b>{cloudPeoplesLabel(s)}</b> · Turn {s.turn}</span>
                <small>{calendarLabel(s.turn)} · {new Date(s.savedAt).toLocaleString(undefined, { dateStyle: 'short', timeStyle: 'short' })}</small></span>
              <button type="button" className="m-btn m-row-btn" disabled={resumingId !== null || busy} onClick={() => { feel.select(); void flow.resume(s); }}>
                {resumingId === s.campaignId ? 'Loading…' : 'Continue'}</button>
              <button type="button" className="m-x" aria-label={`Remove ${cloudPeoplesLabel(s)}`} disabled={resumingId !== null || busy}
                onClick={() => void deleteCloudSave(s.campaignId)}><Icon name="ui-cross" size={14} /></button>
            </div>
          </li>)}
          {importRow}
        </ul>}
      {alert}
      <ul className="m-rows m-account-foot">
        <li><button type="button" className="m-row" disabled={busy} onClick={() => { feel.select(); void signOut(); }}>
          <span className="m-row-art m-emblem"><LineIcon name="exit" /></span>
          <span className="m-row-text"><span className="m-row-line">Sign out</span><small>Games on this phone stay</small></span>
        </button></li>
        <li><button type="button" className={`m-row m-danger-row${deleting ? ' armed' : ''}`} data-testid="account-delete" disabled={busy}
          onClick={() => {
            if (!deleting) { setDeleting(true); feel.select(); window.clearTimeout(disarm.current); disarm.current = window.setTimeout(() => setDeleting(false), 5000); return; }
            window.clearTimeout(disarm.current);
            void flow.removeAccount().then(() => setDeleting(false));
          }}>
          <span className="m-row-art m-emblem"><Icon name="ui-cross" size={16} /></span>
          <span className="m-row-text"><span className="m-row-line">{busy && deleting ? 'Deleting…' : deleting ? 'Tap again to delete your account' : 'Delete account'}</span>
            <small>{deleting ? 'Your synced saves go too. Games on this phone stay.' : 'And every synced save'}</small></span>
        </button></li>
      </ul>
    </Page>
  );
}
