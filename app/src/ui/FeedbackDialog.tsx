import { useId, useRef } from 'react';
import { FEEDBACK_ISSUES, FEEDBACK_NOTE, FEEDBACK_PUBLIC, MAX_FEEDBACK, useFeedbackForm } from '../sendFeedback';
import { useModalDialog } from './useModalDialog';
import './EndTurnConfirmation.css';
import './FeedbackDialog.css';

/** Send feedback on a computer. The phone's is mobile/pages/FeedbackPage.tsx. */
export function FeedbackDialog({ onClose }: { onClose: () => void }) {
  const form = useFeedbackForm(onClose);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  const { dialogProps } = useModalDialog({ onClose: form.close, initialFocus: field });
  return <dialog {...dialogProps} className="modal end-turn-confirmation feedback-dialog" data-testid="feedback-dialog" data-game-overlay="" aria-labelledby={`${id}t`}>
    <button className="btn end-turn-close" onClick={form.close} title="Close (Esc)">Close <span className="kbd">Esc</span></button>
    <h2 id={`${id}t`}>{form.url ? 'Thank you' : 'Send feedback'}</h2>
    {form.url ? <div role="status">
      <p>Your feedback is posted. Follow it on GitHub to see what happens to it.</p>
      <div className="end-turn-actions"><a className="btn primary" href={form.url} target="_blank" rel="noreferrer" autoFocus>Open your issue</a></div>
    </div> : <form onSubmit={(e) => { e.preventDefault(); void form.send(); }}>
      <label htmlFor={`${id}f`}>What went wrong, or what would make the game better?</label>
      <textarea ref={field} id={`${id}f`} rows={5} maxLength={MAX_FEEDBACK} value={form.text} readOnly={form.sending} aria-describedby={`${id}n`} onChange={(e) => form.write(e.target.value)} />
      <p className="feedback-public" id={`${id}n`}><strong>{FEEDBACK_PUBLIC}</strong> {FEEDBACK_NOTE}</p>
      <dl>{form.details.map(([key, label, value]) => <div key={key}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
      {form.trouble && <p className="feedback-trouble" role="alert">{form.trouble.text}{form.trouble.check && <> <a href={FEEDBACK_ISSUES} target="_blank" rel="noreferrer">See posted feedback</a></>}</p>}
      <div className="end-turn-actions"><button className="btn primary" disabled={form.sending || !form.text.trim()}>{form.sending ? 'Posting…' : 'Post publicly'}</button></div>
    </form>}
  </dialog>;
}
