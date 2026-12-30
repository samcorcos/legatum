//! This turn's great-deed actions and a received broadcast's free technologies. Mirrors `app/src/goalActions.ts`
//! (`pendingAction`, `freeTechTarget`); every rule and number comes from the core's view
//! (`rules::actions::ActionsView`).

use legatum_core::orders::Action;
use legatum_core::view::PlayerView;
use legatum_core::{Order, TechId};

/// The tag of an action (`"Broadcast"`, `"RetireVeteran"`...), as the order's JSON names it.
pub fn action_tag(action: &Action) -> &'static str {
    match action {
        Action::Tomb { .. } => "Tomb",
        Action::Broadcast => "Broadcast",
        Action::ChooseFreeTechs { .. } => "ChooseFreeTechs",
        Action::RetireVeteran { .. } => "RetireVeteran",
        Action::CallTheWild => "CallTheWild",
    }
}

/// TS `pendingAction`: this turn's order of action `tag`, if any.
pub fn pending_action<'o>(orders: &'o [Order], tag: &str) -> Option<&'o Action> {
    orders.iter().find_map(|o| match o {
        Order::Action { action } if action_tag(action) == tag => Some(action),
        _ => None,
    })
}

/// TS `freeTechTarget`: how many technologies the free choice asks for.
pub fn free_tech_target(view: &PlayerView) -> usize {
    let Some(free) = &view.actions.free_techs else {
        return 0;
    };
    let open = if !free.choices.is_empty() {
        free.choices.len()
    } else {
        view.research
            .catalog
            .iter()
            .filter(|o| o.researchable)
            .count()
    };
    (free.pending as usize).min(open)
}

/// The free technologies ordered this turn, if any.
pub fn ordered_free_techs(orders: &[Order]) -> Option<Vec<TechId>> {
    match pending_action(orders, "ChooseFreeTechs") {
        Some(Action::ChooseFreeTechs { techs }) => Some(techs.clone()),
        _ => None,
    }
}
