// Settings on a phone (docs/design/phone-native/02-spec.md, section 13): a page of grouped rows with crafted switches
// and sliders, never browser checkboxes or a dialog frame. Sound, Play, Account; the version line at the foot.
// The same preferences as the desktop dialog (ui/SettingsDialog.tsx), read from the same stores.
import { useEffect, useState } from 'react';
import { buildLabel } from '../../buildLabel';
import { buildTime } from '../../buildTime';
import { CAMPAIGN_OFFER_AT, useCampaignOffers } from '../../campaigns';
import { playSound, useCombatFx, useHaptics, useSound, type SoundPrefs } from '../../feel';
import { hapticsAvailable } from '../../feel/haptics';
import { settingsSyncLine, shownSync, useUnsyncedGame } from '../../platform/accountFlow';
import { accountsEnabled, useAccount } from '../../platform/accounts';
import { fullscreenSupported, installApp, runningInstalled, setFullscreen, useDisplay } from '../../platform/display';
import { useAdvisor } from '../../ui/advisorModel';
import { ASK_URL, useAskClaude } from '../shared';
import { Icon } from '../../ui/index';
import { useReducedMotion } from '../../ui/useReducedMotion';
import { inNativeApp } from '../../platform/phone';
import { LineIcon } from '../kit/lineIcons';
import { Page, SliderRow, SwitchRow } from '../kit/Page';

/** In the iPhone app the window is the app: Full screen and Install mean nothing there. */
const inApp = inNativeApp;

export function SettingsPage({ onClose, onAccount }: { onClose: () => void; onAccount?: () => void }) {
  const sound = useSound();
  const update = (p: Partial<SoundPrefs>) => sound.update(p);
  const advisor = useAdvisor();
  const practised = Object.values(advisor.practice).some((n) => (n ?? 0) > 0);
  const [reset, setReset] = useState(false);
  useEffect(() => { if (!reset) return; const t = window.setTimeout(() => setReset(false), 2500); return () => window.clearTimeout(t); }, [reset]);
  const claude = useAskClaude();
  const campaigns = useCampaignOffers();
  const fx = useCombatFx();
  const reduced = useReducedMotion();
  const haptics = useHaptics();
  const fullscreen = useDisplay((s) => s.fullscreen);
  const canInstall = useDisplay((s) => s.installPrompt !== null) && !runningInstalled() && !inApp();
  const canFullscreen = fullscreenSupported() && !inApp();
  const accountNow = useAccount();
  const { session } = accountNow;
  const syncState = shownSync(accountNow);
  const signedIn = !!session;
  const [unsynced] = useUnsyncedGame();
  // An older "off" switch reads as a slider at zero; moving it up turns that part back on.
  const part = (on: 'sfxOn' | 'musicOn', volume: 'sfx' | 'music') => sound[on] ? Math.round(sound[volume] * 100) : 0;

  return (
    <Page title="Settings" onBack={onClose} backLabel="Close settings" modal className="m-settings" testid="settings-page">
      <h2 className="m-sec">Sound</h2>
      <ul className="m-rows">
        <li><SwitchRow label="Sound" on={!sound.muted} onChange={(on) => update({ muted: !on })} testid="settings-sound" /></li>
        <li><SliderRow label="Effects" ariaLabel="Effects volume" value={part('sfxOn', 'sfx')} disabled={sound.muted}
          onChange={(v) => update({ sfx: v / 100, sfxOn: v > 0 })} onRelease={() => playSound('commit')} /></li>
        <li><SliderRow label="Music" ariaLabel="Music volume" value={part('musicOn', 'music')} disabled={sound.muted}
          onChange={(v) => update({ music: v / 100, musicOn: v > 0 })} /></li>
      </ul>

      <h2 className="m-sec">Play</h2>
      <ul className="m-rows">
        <li><SwitchRow label="Show the advisor" sub="One-line tips as you play" on={advisor.enabled} onChange={advisor.setEnabled} testid="settings-advisor" /></li>
        {(practised || reset) && <li>
          {reset ? <div className="m-row"><span className="m-row-text"><span className="m-status" role="status">Every step will show again.</span></span></div>
            : <button type="button" className="m-row" onClick={() => { advisor.resetPractice(); setReset(true); }}>
              <span className="m-row-text"><span className="m-row-line">Show every step again</span><small>Steps you know stop showing after a few turns</small></span>
              <Icon name="ui-chevron-down" size={14} className="m-chev" />
            </button>}
        </li>}
        {ASK_URL && <li><SwitchRow label="Let Claude answer typed questions" sub="Sends them to Anthropic with facts from your game" on={!!claude.allowed} onChange={claude.allow} /></li>}
        <li><SwitchRow label="Offer campaigns" sub={`When ${CAMPAIGN_OFFER_AT} of your units head for one enemy city`} on={campaigns.enabled} onChange={campaigns.setEnabled} /></li>
        <li><SwitchRow label="Map animations" sub={reduced ? 'Off while your phone asks for reduced motion' : 'Off: instant moves; damage numbers still show'}
          on={fx.enabled && !reduced} disabled={reduced} onChange={(on) => fx.update({ enabled: on })} testid="settings-animations" /></li>
        {hapticsAvailable() && <li><SwitchRow label="Vibration" on={haptics.enabled} onChange={haptics.setEnabled} testid="settings-vibration" /></li>}
        {canFullscreen && <li><SwitchRow label="Full screen" on={fullscreen} onChange={(on) => void setFullscreen(on)} /></li>}
        {canInstall && <li><button type="button" className="m-row" onClick={() => void installApp()}>
          <span className="m-row-text"><span className="m-row-line">Install Legatum</span><small>Play in its own window</small></span>
          <Icon name="ui-chevron-down" size={14} className="m-chev" />
        </button></li>}
      </ul>

      {accountsEnabled() && onAccount && <>
        <h2 className="m-sec">Account</h2>
        <ul className="m-rows">
          <li><button type="button" className="m-row" data-testid="settings-account" onClick={onAccount}>
            <span className="m-row-art m-emblem"><LineIcon name="account" /></span>
            <span className="m-row-text">
              <span className="m-row-line"><b>{signedIn ? session.account.email : 'Sign in'}</b></span>
              <small>{signedIn ? settingsSyncLine(syncState, !!unsynced) : 'Keep your games across devices'}</small>
            </span>
            <Icon name="ui-chevron-down" size={14} className="m-chev" />
          </button></li>
        </ul>
      </>}

      <p className="m-foot-line" data-testid="settings-version">{buildTime ? `${buildLabel} · Last updated ${buildTime}` : buildLabel}</p>
    </Page>
  );
}
