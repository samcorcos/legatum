import { ASK_NOTE, ASK_URL, UNSAVED, useAskClaude } from './askClaude';

/** Settings: whether typed questions go to Claude. Off until the player says yes here or in the command bar. */
export function AskSettings() {
  const { allowed, unsaved, allow } = useAskClaude();
  if (!ASK_URL) return null;
  return <div className="hint-settings ask-settings" onKeyDown={(e) => e.stopPropagation()}>
    <label><input type="checkbox" checked={!!allowed} onChange={(e) => allow(e.target.checked)} />Let Claude answer typed questions</label>
    {unsaved && <p className="campaign-note" role="alert">{UNSAVED[unsaved]}</p>}
    <p className="campaign-note">{ASK_NOTE}</p>
  </div>;
}
