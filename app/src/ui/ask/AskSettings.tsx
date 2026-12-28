import { ASK_URL, useAskClaude } from './askClaude';

/** Settings: whether typed questions go to Claude. Off until the player says yes here or in the command bar. */
export function AskSettings() {
  const { allowed, allow } = useAskClaude();
  if (!ASK_URL) return null;
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    <label><input type="checkbox" checked={!!allowed} onChange={(e) => allow(e.target.checked)} />Let Claude answer typed questions</label>
    <p className="campaign-note">Sends every question you type there to Anthropic, which makes Claude, with facts from your game such as city names, units and Gold. Leave out private details. Single player only.</p>
  </div>;
}
