import { playSound, useSound, type SoundPrefs } from '../feel';
import { usePhoneLayout } from './usePhoneLayout';
import './SoundSettings.css';

type Part = { label: string; on: 'sfxOn' | 'musicOn'; volume: 'sfx' | 'music' };
const PARTS: Part[] = [
  { label: 'Effects', on: 'sfxOn', volume: 'sfx' },
  { label: 'Music', on: 'musicOn', volume: 'music' },
];

/**
 * One Sound switch with its volume, then an Effects and a Music slider. A slider at zero turns that part off
 * (its stored switch follows the slider), so there is one control per part. Sits next to the Haptics toggle.
 */
export function SoundSettings() {
  const prefs = useSound();
  const update = (p: Partial<SoundPrefs>) => prefs.update(p);
  // Phone: Sound is a slider like Effects and Music (zero is off), so the three rows read and work the same.
  const phone = usePhoneLayout();
  return <div className="hint-settings sound-settings" onKeyDown={(e) => e.stopPropagation()}>
    {phone ? <div className="sound-row">
      <span className="sound-part">Sound</span>
      <input type="range" min={0} max={100} step={5} aria-label="Sound volume"
        value={prefs.muted ? 0 : Math.round(prefs.master * 100)}
        onChange={(e) => { const v = Number(e.target.value); update(v > 0 ? { master: v / 100, muted: false } : { muted: true }); }}
        onPointerUp={() => playSound('commit')} />
    </div> : <div className="sound-row">
      <label><input type="checkbox" checked={!prefs.muted} onChange={(e) => update({ muted: !e.target.checked })} />Sound</label>
      <input type="range" min={0} max={100} step={5} aria-label="Sound volume"
        value={Math.round(prefs.master * 100)} disabled={prefs.muted}
        onChange={(e) => update({ master: Number(e.target.value) / 100 })}
        onPointerUp={() => playSound('commit')} />
    </div>}
    {PARTS.map((part) => {
      // An older "off" switch reads as a slider at zero; moving it up turns that part back on.
      const value = prefs[part.on] ? Math.round(prefs[part.volume] * 100) : 0;
      return <div className="sound-row" key={part.volume}>
        <span className="sound-part" data-off={prefs.muted || undefined}>{part.label}</span>
        <input type="range" min={0} max={100} step={5} aria-label={`${part.label} volume`}
          value={value} disabled={prefs.muted}
          onChange={(e) => {
            const v = Number(e.target.value);
            update({ [part.volume]: v / 100, [part.on]: v > 0 } as Partial<SoundPrefs>);
          }}
          // Let the player hear the new effects level once they let go.
          onPointerUp={() => { if (part.volume === 'sfx') playSound('commit'); }} />
      </div>;
    })}
  </div>;
}
