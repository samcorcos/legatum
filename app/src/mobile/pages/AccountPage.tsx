// Account on a phone (the menu's Account or Sign in row, and Settings' Account row): a page, never the desktop dialog.
// Signed out it asks for an email, then the 6-digit code, with the step's one filled button in the dock. Signed in it
// lists the synced games as rows (a tap continues one; its × removes it on a second tap), then Sign out, and Delete
// account armed by a second tap. The steps are the desktop dialog's (platform/accountFlow.ts).
import { useEffect, useRef } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { calendarLabel } from '../../data';
import { feel } from '../../feel';
import { refreshCloudSaves } from '../../platform/accounts';
import {
  accountStatusBad,
  accountStatusLabel,
  canRefreshAccountFlow,
  cloudPeoplesLabel,
  cloudSaveFaction,
  isFlowMutating,
  savedDay,
  savesListLine,
  useAccountFlow,
  useFocusAfterWait,
} from '../../platform/accountFlow';
import { PRIVACY_URL } from '../../platform/gameUpload';
import type { SaveFile } from '../../store';
import { Icon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { Page, Portrait } from '../kit/Page';
import { useTwoTap } from '../kit/useTwoTap';
import './turnPages.css';

export function AccountPage({ onClose, onHostSave, modal = true }: { onClose: () => void; onHostSave?: (save: SaveFile) => void; modal?: boolean }) {
  const flow = useAccountFlow({ onClose, onHostSave });
  const { session, cloudSaves, loadingSaves, phase, canClose, step, email, code, devCode, busy, resumingId, importable, importing, error } = flow;
  // Delete account and a synced game's × are asked by a second tap (never a double tap: kit/useTwoTap.ts).
  const del = useTwoTap(5000);
  const deleting = phase.kind === 'deletingAccount';
  // The synced game whose × was tapped once: the second tap removes it (a save is never deleted by one tap).
  const remove = useTwoTap<string>();
  const removing = remove.armed;
  const field = useRef<HTMLInputElement>(null);
  const refresh = useRef<HTMLButtonElement>(null);
  const mutating = isFlowMutating(phase);
  const refreshDisabled = !canRefreshAccountFlow(phase, loadingSaves);
  // Each step of signing in starts in its field (Change email goes back to the first).
  const signedIn = !!session;
  useEffect(() => { if (!signedIn) field.current?.focus({ preventScroll: true }); }, [signedIn, step]);
  // Reset both two-tap confirmations whenever the session changes.
  useEffect(() => {
    remove.disarm();
    del.disarm();
  }, [session, remove.disarm, del.disarm]);
  // Back to the field after a refusal, to type again; to Refresh once you are signed in.
  useFocusAfterWait(busy, signedIn ? refresh : field);
  // A synced game that did not open: back to its own row, to try again.
  const continued = useRef<HTMLButtonElement | null>(null);
  useFocusAfterWait(resumingId !== null, continued);
  const removeTap = (id: string) => {
    del.disarm();
    if (!remove.tap(id)) return;
    feel.commit();
    void flow.removeSave(id);
  };
  const back = () => { if (canClose) onClose(); };

  const importRow = importable && <li data-testid="import-local-save">
    <div className="m-row">
      <span className="m-row-art m-emblem"><LineIcon name="save" /></span>
      <span className="m-row-text"><span className="m-row-line"><b>Turn {importable.turn}</b> on this phone</span><small>{cloudPeoplesLabel(importable)} · not synced</small></span>
      <button type="button" className="m-btn m-row-btn" disabled={mutating} onClick={() => { remove.disarm(); del.disarm(); void flow.importLocal(); }}>{importing ? 'Syncing…' : 'Sync'}</button>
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
            <p className="m-hint">Continue your games on another device. We&apos;ll email you a 6&#8209;digit code, so you don&apos;t need a password.</p>
            <label className="m-label" htmlFor="m-account-email">Email address</label>
            <div className="m-field"><input ref={field} id="m-account-email" className="m-input" type="email" autoComplete="email" placeholder="you@example.com" value={email} readOnly={busy}
              aria-invalid={!!error || undefined} onChange={(e) => flow.setEmail(e.target.value)} /></div>
          </> : <>
            <p className="m-hint">Enter the 6&#8209;digit code sent to <b>{email.trim()}</b>.</p>
            {devCode && <p className="m-hint" data-testid="dev-code-hint">Local dev code: <b>{devCode}</b></p>}
            <label className="m-label" htmlFor="m-account-code">6&#8209;digit code</label>
            <div className="m-field"><input ref={field} id="m-account-code" className="m-input m-code" type="text" inputMode="numeric" autoComplete="one-time-code" maxLength={7} placeholder="000000"
              value={code} readOnly={busy} aria-invalid={!!error || undefined} onChange={(e) => flow.setCode(e.target.value)} /></div>
          </>}
        </form>
        {alert}
        <p className="m-foot-line">Your email is only used for sign-in and synced games. <a className="m-privacy" href={PRIVACY_URL} target="_blank" rel="noreferrer">Privacy</a></p>
      </Page>
    );
  }

  const listLine = savesListLine(flow, !!importable, 'Tap');
  return (
    <Page modal={modal} title="Account" backLabel="Close account" onBack={back} side={<span role="status" className={accountStatusBad(flow) ? 'm-bad' : undefined}>{accountStatusLabel(flow, !!importable)}</span>} className="m-account" testid="account-page">
      <p className="m-hint m-account-email" data-testid="account-email">{session.account.email}</p>
      <h2 className="m-sec">Synced games
        <span className="m-grow" />
        <button ref={refresh} type="button" className="m-link m-sec-link" aria-disabled={refreshDisabled} onClick={() => { if (!refreshDisabled) void refreshCloudSaves(); }}>{loadingSaves ? 'Refreshing…' : 'Refresh'}</button>
      </h2>
      {listLine && <p className="m-hint m-account-empty">{listLine}</p>}
      {(cloudSaves.length > 0 || importRow) && <ul className="m-rows" data-testid="cloud-saves-list">
          {cloudSaves.map((s) => {
            const name = cloudPeoplesLabel(s);
            const faction = cloudSaveFaction(s);
            const armed = removing === s.campaignId;
            return <li key={s.campaignId} data-testid="cloud-save">
              <div className={`m-row m-save${armed ? ' armed' : ''}`}>
                <button type="button" className={`m-row m-save-go${resumingId === s.campaignId ? ' loading' : ''}`} disabled={mutating} aria-label={`Continue ${name}, turn ${s.turn}`} onClick={(e) => { continued.current = e.currentTarget; remove.disarm(); del.disarm(); feel.select(); void flow.resume(s); }}>
                  <Portrait url={faction ? leaderPortraitUrl(faction) : null} size={40} className="m-row-art" />
                  <span className="m-row-text"><span className="m-row-line"><b>{name}</b> · <span className="m-save-turn">Turn {s.turn}</span></span>
                    <small>{resumingId === s.campaignId ? 'Loading…' : armed ? 'Tap × again to remove this synced game' : [calendarLabel(s.turn), savedDay(s.savedAt)].filter(Boolean).join(' · ')}</small></span>
                  <Icon name="ui-chevron-down" size={14} className="m-chev" />
                </button>
                <button type="button" className={`m-x${armed ? ' armed' : ''}`} data-testid="cloud-save-remove" disabled={mutating}
                  aria-label={armed ? `Tap again to remove ${name}` : `Remove ${name}`} onClick={() => removeTap(s.campaignId)}><Icon name="ui-cross" size={14} /></button>
              </div>
            </li>;
          })}
          {importRow}
        </ul>}
      {alert}
      <ul className="m-rows m-account-foot">
        <li><button type="button" className="m-row" disabled={busy} onClick={() => { remove.disarm(); del.disarm(); feel.select(); flow.signOut(); }}>
          <span className="m-row-art m-emblem"><LineIcon name="exit" /></span>
          <span className="m-row-text"><span className="m-row-line">Sign out</span><small>Games on this phone stay</small></span>
        </button></li>
        <li><button type="button" className={`m-row m-danger-row${del.armed || deleting ? ' armed' : ''}`} data-testid="account-delete" disabled={mutating}
          onClick={() => {
            remove.disarm();
            if (!del.tap(true)) return;
            void flow.removeAccount();
          }}>
          <span className="m-row-art m-emblem"><Icon name="ui-cross" size={16} /></span>
          <span className="m-row-text"><span className="m-row-line">{deleting ? 'Deleting…' : del.armed ? 'Tap again to delete your account' : 'Delete account'}</span>
            <small>{del.armed ? 'Your synced games are deleted too. Games on this phone stay.' : 'Your synced games are deleted too'}</small></span>
        </button></li>
      </ul>
    </Page>
  );
}
