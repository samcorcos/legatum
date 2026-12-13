import { useHaptics } from '../feel';
import { hapticsAvailable } from '../feel/haptics';
import { OnOffRow } from './OnOffRow';
import { usePhoneLayout } from './usePhoneLayout';

/** Only where the device can vibrate: on a desktop the toggle would do nothing. */
export function HapticsSettings() {
  const { enabled, setEnabled } = useHaptics();
  const phone = usePhoneLayout();
  if (!hapticsAvailable()) return null;
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    {phone ? <OnOffRow label="Haptics" on={enabled} set={setEnabled} />
      : <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />Haptics</label>}
  </div>;
}
