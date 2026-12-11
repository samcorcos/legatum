import { useId, useLayoutEffect, useRef } from 'react';
import { AdvisorSettings } from './Advisor';
import { HapticsSettings } from './HapticsSettings';
import { SoundSettings } from './SoundSettings';
import { CombatFxSettings } from './CombatFxSettings';
import { DisplaySettings } from './DisplaySettings';
import { CampaignSettings } from './Campaigns';
import { usePhoneLayout } from './usePhoneLayout';
import { buildLabel } from '../buildLabel';
import { buildTime } from '../buildTime';

export function SettingsDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  // A phone's title has no version line over its painting, so the version is here.
  const phone = usePhoneLayout();
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!el) return;
    el.showModal();
    closeButton.current?.focus({ preventScroll: true });
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="modal settings-modal"
      data-game-overlay=""
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      // A click on the backdrop lands on the dialog element itself.
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <header className="settings-head">
        <h2 id={titleId}>Settings</h2>
        <button ref={closeButton} className="btn quiet" onClick={onClose} aria-label="Close settings">
          Close <kbd>Esc</kbd>
        </button>
      </header>
      <div className="settings-body">
        <AdvisorSettings />
        <CampaignSettings />
        <HapticsSettings />
        <SoundSettings />
        <CombatFxSettings />
        <DisplaySettings />
      </div>
      {phone && <p className="settings-version">{buildTime ? `${buildLabel} · Last updated ${buildTime}` : buildLabel}</p>}
    </dialog>
  );
}
