# The AI no longer picks Walls work while its city is under attack

Date: 2026-12-10. Refs #1262, PR #1370.

Core holds Walls work (Walls and their tiers, Upgrade/Repair Walls, Walls of Constantinople) while a city is under attack (`rules::cities::walls_work_blocked`: hit this turn or last, or an at-war military unit adjacent). Production toward it waits. `CityDetail.walls_blocked` exposes this, but no AI code read it.

1. **The Walls pick under siege came from anticipatory defense, not routine scoring.** A gate in the routine option loop alone changed nothing on the paired human gate (all rows identical). Temporary logging on `rome-2` storm showed every blocked Walls pick on turn 22 came through `early_choice("anticipatory defense: shooter or Walls")`: a shooter was already within reach (or `walls_beat_arrival` held), so `first` was `None` and the branch fell back to Walls. Check which `early_choice` gate fired before tuning the routine scorer.
2. **Fix.** While `walls_blocked`, anticipatory defense does not keep Walls under way, a Walls deadline no longer suppresses the shooter, and Walls are not the fallback; routine production also skips Walls work. Stored Walls Production stays banked for when the siege lifts.
3. **Effect.** Paired human gate PASS, no row moved outside noise; `rome-2` storm conquest stays 100% (Lahore still falls), as #1262 predicted: three Spearmen drain the city faster than any unit India can finish. The fix removes a wasted build, not the rush loss.
4. **Census.** Paired 8-player `ai-bench.yml`, 16 x 80 seeded draws (1,280 games, `f83939b2` vs `d74a2723`, run 48499424336, 0 panics): no faction moved significantly. Largest moves India -2.3 pp (p=0.061), Sparta +2.2 (p=0.081), Mongols +1.8 (p=0.145); all others within 1.5 pp.
