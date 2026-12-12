# Tapping an enemy with an Archer marched it in to melee

On touch (and with a desktop right-click), an order on an enemy tile was always a `MoveUnit` unless the
player first entered ranged mode with the Ranged Attack button. Core treats a `MoveUnit` onto an enemy
unit as a melee attack for any unit, so an Archer two tiles from its target walked a hex closer, then
charged. The preview said "Move toward X ... attacks next turn", which a player expecting Civ 6 doesn't
read as "your archer will melee". It looked like the archer shot and then also moved.

Fix (app only): `rangedTargets.ts::shootsOnTap` sends a tap or right-click on a shootable enemy to the
shot when the selected unit fights only at range (`!attacksInMelee`); MapCanvas previews it as a shot
(`aim` replaces `mode` for the preview). Units that both shoot and charge (Keshig) keep the old dual card.
`e2e/ranged-tap-shoots-phone.spec.ts` covers it on an iPhone-size viewport.

Found while chasing a separate one-frame hop in the archer's attack art: two bugs, one report. When a
player says a unit "moved", check the queued order type before the renderer.
