import { useEffect, useState } from 'react';
import { gameLine, offeredLevels, LIMITED_WARS_DESCRIPTION, PROVINCES_DESCRIPTION, setBlitz, setColonies, setLimitedWars, setProvinces, DIFFICULTY_INFO, LEVEL_LABEL, MAP_SIZES, levelOf, mapSizeLabel, notes, setDifficulty, setMapSize, type AiLevel, type Lobby, type MapSizeId } from '../../lobby';
import { speechRecognitionSupported } from '../../liveFeedback';
import { randomSeed } from './randomSeed';

const campaignCopy = <span className="lobby-mode-copy">
  <span className="seg-label"><b>Campaigns</b><span className="seg-tag">Beta</span></span>
  <span className="lobby-mode-desc">Assign up to ten units to take or defend one city. They plan three turns ahead and recover 5 extra health when resting nearby.</span>
</span>;

const LEVEL_SUB: Record<AiLevel, string> = { Easy: 'Forgiving', Normal: 'Standard', Hard: 'Ruthless', Training: 'Research tool' };

function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { id: T; label: string; tag?: string; sub?: string; tip?: string; description?: string; disabled?: boolean }[];
  onChange?: (v: T) => void;
}) {
  return (
    <div className="lobby-field">
      <div className="lbl">{label}</div>
      <div className="segmented" role="radiogroup" aria-label={label}>
        {options.map((o) => (
          <button
            key={o.id}
            role="radio"
            aria-checked={value === o.id}
            title={o.tip}
            disabled={o.disabled || (!onChange && value !== o.id)}
            className={value === o.id ? 'on' : ''}
            onClick={() => !o.disabled && onChange?.(o.id)}
          >
            <span className={o.tag ? 'seg-label' : undefined}>
              {o.label}
              {o.tag && <span className="seg-tag" data-testid={`seg-tag-${o.id.toLowerCase()}`}>{o.tag}</span>}
            </span>
            {o.sub && <span className="seg-sub">{o.sub}</span>}
            {o.description && <span className="seg-description">{o.description}</span>}
            {o.tip && <span className="touch-only seg-description">{o.tip}</span>}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Game settings. Without `onChange` it's read-only. */
export function Settings({ lobby, onChange }: { lobby: Lobby; onChange?: (l: Lobby) => void }) {
  const speechSupported = speechRecognitionSupported();
  const seedOk = /^\d{1,20}$/.test(lobby.seed);
  // Advanced opens itself when a seed the player typed needs fixing, and never closes itself:
  // typing the first valid digit must not snap it shut under the player's cursor.
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const seedNeedsFix = !!onChange && !seedOk;
  useEffect(() => { if (seedNeedsFix) setAdvancedOpen(true); }, [seedNeedsFix]);
  const sizes: { id: MapSizeId | 'Custom'; label: string; sub?: string }[] = (Object.keys(MAP_SIZES) as MapSizeId[]).map((id) => {
    const s = MAP_SIZES[id];
    return { id, label: id, sub: `${s.width}×${s.height} · ${s.min === s.max ? s.min : `${s.min}-${s.max}`} empires` };
  });
  if (typeof lobby.mapSize !== 'string') sizes.push({ id: 'Custom', label: mapSizeLabel(lobby.mapSize) });
  const anyAi = lobby.slots.some((s) => s.kind === 'ai');
  const change = onChange ? (p: Partial<Lobby>) => onChange({ ...lobby, ...p }) : undefined;
  const timerText = (seconds: number) => seconds === 0 ? 'Unlimited' : seconds < 60 ? `${seconds} seconds` : `${seconds / 60} minute${seconds === 60 ? '' : 's'}`;
  const advancedSummary = [
    lobby.colonies && !lobby.blitz ? 'Colonies on' : null,
    lobby.provinces && !lobby.blitz ? 'Provinces on' : null,
    lobby.limitedWars && !lobby.blitz ? 'Limited wars on' : null,
    lobby.campaigns ? 'Campaigns on' : null,
    lobby.liveFeedback ? 'Live game feedback on' : null,
  ].filter(Boolean).join(' · ');
  const anyOptionalOn = lobby.campaigns || !lobby.blitz && Boolean(lobby.provinces || lobby.limitedWars || lobby.colonies);
  return (
    <>
    <section className="lobby-card">
      <div className="lobby-card-head">
        <h3>Game settings</h3>
      </div>
      {/* Blitz is offered in solo games only: the online room does not carry it yet. */}
      {onChange && lobby.mode === 'solo' && <>
        <Segmented label="Game" value={lobby.blitz ? 'Blitz' : 'Standard'} options={[{ id: 'Standard', label: 'Standard' }, { id: 'Blitz', label: 'Blitz', tag: 'Beta' }]}
          onChange={(g: 'Standard' | 'Blitz') => onChange(setBlitz(lobby, g === 'Blitz'))} />
        <div className="muted lobby-level-note" data-testid="game-line">{gameLine(lobby)}</div>
      </>}
      <Segmented label="Map size" value={typeof lobby.mapSize === 'string' ? lobby.mapSize : 'Custom'} options={sizes}
        onChange={onChange && ((mapSize: MapSizeId | 'Custom') => { if (mapSize !== 'Custom') onChange(setMapSize(lobby, mapSize)); })} />
      {lobby.mode === 'host' && <div className="lobby-field">
        <label className="lbl" htmlFor="turn-timer">Turn timer</label>
        <select className="lobby-select" id="turn-timer" value={lobby.turnTimerSeconds ?? 0} disabled={!onChange}
          onChange={(e) => change?.({ turnTimerSeconds: Number(e.target.value) })}>
          {[0, 30, 60, 120, 180, 300, 600].map((seconds) => <option key={seconds} value={seconds}>{timerText(seconds)}</option>)}
        </select>
        <div className="muted">When time runs out, the turn ends with your queued orders.</div>
      </div>}
      {notes(lobby).map((n) => (
        <div key={n} className="lobby-note">
          {n}
        </div>
      ))}
      {anyAi && onChange && (
        <Segmented
          label="AI level"
          value={levelOf(lobby)}
          options={offeredLevels().map((d) => ({ id: d, label: LEVEL_LABEL[d], sub: LEVEL_SUB[d], tip: DIFFICULTY_INFO[d] }))}
          onChange={(d) => onChange(setDifficulty(lobby, d))}
        />
      )}
      {anyAi && levelOf(lobby) === 'Training' && <div className="muted lobby-level-note" data-testid="ai-level-note">{DIFFICULTY_INFO.Training}</div>}
      {!onChange && anyOptionalOn && (
        <div className="lobby-field" data-testid="optional-rules-readonly">
          <div className="lbl">Optional rules</div>
          <div className="lobby-mode-list">
            {lobby.campaigns && <div className="lobby-mode-row on">{campaignCopy}</div>}
            {lobby.colonies && <div className="lobby-mode-row on"><div className="lobby-mode-copy">
              <span className="seg-label"><b>Colonies</b><span className="seg-tag">Beta</span></span>
              <span className="lobby-mode-desc">Research Sailing and Banking to cross the Ocean east of home.</span>
            </div></div>}
            {lobby.provinces && (
              <div className="lobby-mode-row on">
                <div className="lobby-mode-copy">
                  <span className="seg-label"><b>Provinces &amp; Outposts</b><span className="seg-tag" data-testid="beta-tag-provinces">Beta</span></span>
                  <span className="lobby-mode-desc">{PROVINCES_DESCRIPTION}</span>
                </div>
              </div>
            )}
            {lobby.limitedWars && (
              <div className="lobby-mode-row on">
                <div className="lobby-mode-copy">
                  <span className="seg-label"><b>Limited wars</b><span className="seg-tag" data-testid="beta-tag-limited-wars">Beta</span></span>
                  <span className="lobby-mode-desc">{LIMITED_WARS_DESCRIPTION}</span>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
      {/* Rarely needed: closed by default. Hidden from a viewer who can't change it (a guest). */}
      {onChange && <details className="lobby-advanced" open={advancedOpen || seedNeedsFix} onToggle={(e) => {
        // A seed that needs fixing keeps the section open, so its red field stays beside the error.
        if (seedNeedsFix && !e.currentTarget.open) e.currentTarget.open = true;
        else setAdvancedOpen(e.currentTarget.open);
      }}>
        <summary onClick={(e) => { if (seedNeedsFix) e.preventDefault(); }}>Advanced settings{advancedSummary ? <span className="lobby-advanced-on"> · {advancedSummary}</span> : null}</summary>
        <div className="lobby-field" data-testid="beta-rules">
          <div className="lbl">Optional rules</div>
          <div className="lobby-mode-list">
            <label className={`lobby-mode-row${lobby.provinces && !lobby.blitz ? ' on' : ''}${lobby.blitz ? ' disabled' : ''}`} data-testid="beta-toggle-provinces">
              <input
                type="checkbox"
                checked={Boolean(lobby.provinces && !lobby.blitz)}
                disabled={Boolean(lobby.blitz)}
                onChange={(e) => onChange(setProvinces(lobby, e.target.checked))}
              />
              <span className="lobby-mode-copy">
                <span className="seg-label">
                  <b>Provinces &amp; Outposts</b>
                  <span className="seg-tag" data-testid="beta-tag-provinces">Beta</span>
                </span>
                <span className="lobby-mode-desc">
                  {lobby.blitz ? 'Available in Standard games.' : PROVINCES_DESCRIPTION}
                </span>
              </span>
            </label>
            <label className={`lobby-mode-row${lobby.campaigns ? ' on' : ''}`} data-testid="beta-toggle-campaigns">
              <input type="checkbox" checked={!!lobby.campaigns} onChange={(e) => onChange({ ...lobby, campaigns: e.target.checked })} />
              {campaignCopy}
            </label>
            <label className={`lobby-mode-row${lobby.limitedWars && !lobby.blitz ? ' on' : ''}${lobby.blitz ? ' disabled' : ''}`} data-testid="beta-toggle-limited-wars">
              <input
                type="checkbox"
                checked={Boolean(lobby.limitedWars && !lobby.blitz)}
                disabled={Boolean(lobby.blitz)}
                onChange={(e) => onChange(setLimitedWars(lobby, e.target.checked))}
              />
              <span className="lobby-mode-copy">
                <span className="seg-label">
                  <b>Limited wars</b>
                  <span className="seg-tag" data-testid="beta-tag-limited-wars">Beta</span>
                </span>
                <span className="lobby-mode-desc">
                  {lobby.blitz ? 'Available in Standard games.' : LIMITED_WARS_DESCRIPTION}
                </span>
              </span>
            </label>
            <label className={`lobby-mode-row${lobby.colonies && !lobby.blitz ? ' on' : ''}${lobby.blitz ? ' disabled' : ''}`} data-testid="beta-toggle-colonies">
              <input
                type="checkbox"
                checked={Boolean(lobby.colonies && !lobby.blitz)}
                disabled={Boolean(lobby.blitz)}
                onChange={(e) => onChange(setColonies(lobby, e.target.checked))}
              />
              <span className="lobby-mode-copy">
                <span className="seg-label">
                  <b>Colonies</b>
                  <span className="seg-tag" data-testid="beta-tag-colonies">Beta</span>
                </span>
                <span className="lobby-mode-desc">
                  {lobby.blitz ? 'Available in Standard games.' : 'Research Sailing and Banking to cross the Ocean east of home. Defend rich colonies that manage their own Production.'}
                </span>
              </span>
            </label>
          </div>
        </div>
        {change && !lobby.observer && (
          <Segmented label="Live game feedback" value={lobby.liveFeedback ? 'On' : 'Off'} options={[
            { id: 'Off', label: 'Off', sub: 'Play normally' },
            { id: 'On', label: 'On', sub: speechSupported ? 'Dictate thoughts as you play' : 'Needs Chrome, Edge, or Safari', disabled: !speechSupported },
          ]} onChange={(value: 'On' | 'Off') => onChange?.({ ...lobby, liveFeedback: value === 'On' && speechSupported })} />
        )}
        {change && !lobby.observer && lobby.liveFeedback && (
          <div className="muted lobby-level-note" data-testid="live-feedback-note">
            Your browser&rsquo;s speech service turns your voice into text (in Chrome, audio goes to Google). Legatum uploads only the text with the game. Nearby voices can be picked up, and you can pause anytime.
          </div>
        )}
        <div className="lobby-field">
          <div className="lbl">Map seed</div>
          <div className="seed">
            <input
              value={lobby.seed}
              readOnly={!change}
              onChange={(e) => change?.({ seed: e.target.value.trim() })}
              className={seedOk ? '' : 'bad'}
              spellCheck={false}
              aria-label="Map seed"
            />
            {change && (
              <button className="icon-btn" onClick={() => change({ seed: randomSeed() })} title="New random map" aria-label="New random map">
                ⟳
              </button>
            )}
          </div>
        </div>
      </details>}
    </section>
    </>
  );
}
