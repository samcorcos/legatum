# Campaigns (Beta) is removed

The optional rule that sent up to ten units to take or defend one city is gone (#4845), with everything rules 204 added: `RuleExperiments::campaigns`, `Order::SetCampaign`, `Order::CampaignReport`, `Player::campaigns`, `PlayerView::campaigns` and the 5 extra health for a resting member. It was off by default, so a game without it plays exactly as before and its state hashes are unchanged.

A recording that holds the two orders loads without them. The AI empires' own campaign planning shares the word but not the code, and is unchanged.
