import { useId, useRef } from 'react';
import { AdvisorSettings } from './Advisor';
import { HapticsSettings } from './HapticsSettings';
import { SoundSettings } from './SoundSettings';
import { CombatFxSettings } from './CombatFxSettings';
import { DisplaySettings } from './DisplaySettings';
import { CampaignSettings } from './Campaigns';
import { AskSettings } from './ask/AskSettings';
import { useModalDialog } from './useModalDialog';

export function SettingsDialog({ onClose }: { onClose: () => void }) {
  const closeButton = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const { dialogProps } = useModalDialog({ onClose, initialFocus: closeButton, backdrop: 'click' });
  return (
    <dialog
      {...dialogProps}
      className="modal settings-modal"
      data-game-overlay=""
      aria-labelledby={titleId}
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
        <AskSettings />
        <HapticsSettings />
        <SoundSettings />
        <CombatFxSettings />
        <DisplaySettings />
      </div>
    </dialog>
  );
}
