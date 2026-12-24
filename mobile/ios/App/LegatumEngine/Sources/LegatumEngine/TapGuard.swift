import QuartzCore
import SwiftUI

/// A quick second tap must not give an order the player never chose (legatum-ui, "Quick second taps"). After the page,
/// the foot or the selected unit changes, another button stands under the finger: for `seconds`, taps that give an
/// order or end the turn are ignored. Panning, scrolling, closing and typing always work.
enum TapGuard {
    static let seconds = 0.35

    /// The requests that wait (`NativeGame.send`): each gives an order, leads on to the next decision, or
    /// reopens the page a second tap on Done just closed.
    private static let guarded: Set<String> = [
        "end_turn", "next_decision", "next_unit", "confirm", "found", "skip", "sleep", "cancel_order", "unit_order",
        "open_production", "build", "research", "queue_tech", "research_first", "remove_tech",
        "queue_build", "raise_build", "remove_build", "buy_item", "buy_tile", "buy_city", "set_campaign", "launch_campaign",
        "air_strike", "air_recon", "rebase", "upgrade_aircraft", "hold_air", "cancel_air_order", "promote_aircraft",
        "disband_aircraft", "confirm_goal", "confirm_free_techs", "declare_war", "end_treaty", "offer", "answer",
        "offer_deal", "pledge_coalition", "join_coalition", "give_gold", "give_gold_to", "pay_age_card",
        // The × that takes a queued order back stands where the button that gave it was.
        "cancel_diplomacy", "cancel_answer", "cancel_gift", "cancel_gift_to", "cancel_coalition", "cancel_age_payment",
        "cancel_goal",
        "open_decision", "cancel_given", "put_back", "undo", "look_attack", "look_shoot", "look_war",
    ]

    /// Whether the request gives an order: opening the unit's page and putting its promotion off do not.
    static func givesOrder(_ request: [String: Any]) -> Bool {
        guard let name = request["m"] as? String, guarded.contains(name) else { return false }
        return !["page", "put_off_promotion"].contains(request["do"] as? String ?? "")
    }
}

extension NativeGame {
    /// The buttons under the finger just changed: order taps are ignored.
    var isSettling: Bool { CACurrentMediaTime() < settledAt }

    /// A view changed the foot or the page by itself (a change in the session's answers settles on its own).
    func settle() { settledAt = CACurrentMediaTime() + TapGuard.seconds }
}

/// The game settles as it opens, and when something that covers the map comes or goes without the session: Settings,
/// the players, the guide or a map tool uncovers the turn button.
struct SettlesUnderPages: ViewModifier {
    let game: NativeGame
    let covers: [Bool]

    func body(content: Content) -> some View {
        content
            .onAppear { game.settle() }
            .onChange(of: covers) { _ in game.settle() }
    }
}
