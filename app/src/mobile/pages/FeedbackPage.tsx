// Send feedback on a phone (the menu's row). The rules and words are the desktop dialog's (sendFeedback.ts).
import { useId } from 'react';
import { feel } from '../../feel';
import { FEEDBACK_ISSUES, FEEDBACK_NOTE, FEEDBACK_PUBLIC, MAX_FEEDBACK, useFeedbackForm } from '../../sendFeedback';
import { Page } from '../kit/Page';
import './feedbackPage.css';

export function FeedbackPage({ onClose }: { onClose: () => void }) {
  const form = useFeedbackForm(onClose);
  const id = useId();
  const dock = form.url
    ? <a className="m-go m-feedback-link" data-primary-action href={form.url} target="_blank" rel="noreferrer">Open your issue</a>
    : <>
      {form.trouble && <p className="m-dock-note bad" role="alert">{form.trouble.text}{form.trouble.check && <> <a href={FEEDBACK_ISSUES} target="_blank" rel="noreferrer">See posted feedback</a></>}</p>}
      <button type="button" className="m-go" data-primary-action disabled={form.sending || !form.text.trim()} onClick={() => { feel.commit(); void form.send(); }}>{form.sending ? 'Posting…' : 'Post publicly'}</button>
    </>;
  return <Page modal title={form.url ? 'Thank you' : 'Send feedback'} backLabel="Keep playing" onBack={form.close} dock={dock} className="m-feedback" testid="feedback-page">
    {form.url ? <p role="status">Your feedback is posted. Follow it on GitHub to see what happens to it.</p> : <>
      <label htmlFor={id}>What went wrong, or what would make the game better?</label>
      <textarea id={id} rows={5} maxLength={MAX_FEEDBACK} value={form.text} readOnly={form.sending} aria-describedby={`${id}n`} onChange={(e) => form.write(e.target.value)} />
      <p className="m-feedback-public" id={`${id}n`}><strong>{FEEDBACK_PUBLIC}</strong> {FEEDBACK_NOTE}</p>
      <dl>{form.details.map(([key, label, value]) => <div key={key}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
    </>}
  </Page>;
}
