import { useEffect, useRef } from 'react';
import { useGame } from '../store';
import { typedJoinCode, JOIN_CODE_MAX } from '../net/joinCode';
import { Icon } from './bits';
import '../lobby.css'; // The field's own look: a phone never loads the lobby screen that used to bring it.

/** A guest's box for the host's private code on a locked game. Typed once; the seat buttons wait for it.
 *  `optional`: this device has a seat of its own here, which needs no code. */
export function JoinCodeField({ optional = false }: { optional?: boolean }) {
  const text = useGame((s) => s.joinCodeText);
  const rejected = useGame((s) => s.joinCodeRejected);
  const lockout = useGame((s) => s.joinCodeLockout);
  const setText = useGame((s) => s.setJoinCodeText);
  const input = useRef<HTMLInputElement>(null);
  // The host refused this exact code: say so until the player changes it.
  const wrong = rejected !== null && text === rejected;
  useEffect(() => {
    // The box is the next thing to do on a locked game: focus it on arrival, and again (text selected) after a wrong code.
    // Not on arrival on a touch screen: focus there pops the keyboard up over the seats before the player asked to type.
    if (!wrong && (optional || globalThis.matchMedia?.('(pointer: coarse)').matches)) return;
    input.current?.focus();
    if (wrong) input.current?.select();
  }, [wrong, optional]);
  return (
    <div className={`join-code ${wrong ? 'wrong' : ''}`}>
      <label className="join-code-label" htmlFor="join-code-input">Private code</label>
      <input
        ref={input}
        id="join-code-input"
        className="lobby-input"
        value={text}
        maxLength={JOIN_CODE_MAX}
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        aria-invalid={wrong}
        aria-describedby="join-code-hint"
        onChange={(e) => setText(typedJoinCode(e.target.value))}
      />
      <span id="join-code-hint" className="join-code-hint" role={wrong ? 'alert' : undefined}>
        {wrong ? <><Icon name="ui-alert" size={12} className="ui-mark" /> {lockout ?? 'Wrong code. Check it with the host and try again.'}</> : text ? 'Now pick a seat.' : optional ? 'Only needed for a different seat.' : 'Type the code the host gave you, then pick a seat.'}
      </span>
    </div>
  );
}
