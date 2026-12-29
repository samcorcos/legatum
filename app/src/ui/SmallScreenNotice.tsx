import './SmallScreenNotice.css';

/** The game is laid out for a computer or a tablet: a smaller window gets this card instead (shown by its stylesheet). */
export function SmallScreenNotice() {
  return (
    <div className="small-screen" data-testid="small-screen">
      <h1>Legatum needs a bigger screen</h1>
      <p>Play it on a computer or a tablet. On a computer, make this window wider.</p>
    </div>
  );
}
