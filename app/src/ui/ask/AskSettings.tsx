import { ASK_URL, useAskClaude } from './askClaude';

/** Settings: whether typed questions go to Claude. Off until the player says yes here or in the command bar. */
export function AskSettings() {
  const { allowed, allow } = useAskClaude();
  if (!ASK_URL) return null;
  return <div className="hint-settings" onKeyDown={(e) => e.stopPropagation()}>
    <label><input type="checkbox" checked={!!allowed} onChange={(e) => allow(e.target.checked)} />Let Claude answer typed questions</label>
    <p className="campaign-note">Sends the question and facts from your game to Anthropic, which makes Claude. Single player only.</p>
  </div>;
}
