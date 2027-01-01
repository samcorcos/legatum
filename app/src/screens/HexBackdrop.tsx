import world from '../assets/art/setup-backdrop.webp';

/** The painted world under a strong veil, behind the setup, lobby and join screens. */
export function HexBackdrop() {
  return (
    <>
      <img className="world-backdrop" src={world} alt="" />
      <div className="backdrop-veil" />
    </>
  );
}
