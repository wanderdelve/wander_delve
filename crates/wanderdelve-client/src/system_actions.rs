//! System actions: things keys and menus do, such as autorun or opening your bags, that sit in a
//! bar's slots as abilities do, by an id starting `sys:`. The game server keeps them with the
//! bars. A phone's registers start with them on their taps.

/// What starts a system action's id.
pub const PREFIX: &str = "sys:";

/// Each one: its id, its name, what it does, and the key action it runs.
pub const ACTIONS: [(&str, &str, &str, &str); 15] = [
    (
        "sys:autorun",
        "Auto run",
        "Runs forward till you move back or tap it again.",
        "autorun",
    ),
    ("sys:bags", "Bags", "Opens or closes your bags.", "bags"),
    (
        "sys:character",
        "Character",
        "Opens or closes your character, with what you wear.",
        "character",
    ),
    (
        "sys:quests",
        "Quest log",
        "Opens or closes your quest log.",
        "quests",
    ),
    ("sys:chat", "Chat", "Opens chat to type in.", "chat"),
    (
        "sys:fullmap",
        "Map",
        "Opens the whole map, to move round and zoom.",
        "map",
    ),
    (
        "sys:map",
        "Quick map",
        "Shows the map round you over the whole screen, till you touch it.",
        "quickMap",
    ),
    (
        "sys:target",
        "Target ahead",
        "Targets the enemy in front of you.",
        "targetAhead",
    ),
    (
        "sys:next",
        "Next target",
        "Targets the next enemy near you.",
        "target",
    ),
    (
        "sys:focus",
        "Focus",
        "Makes your target your focus, to watch while you target others. With no target, or your focus targeted, clears it.",
        "focus",
    ),
    (
        "sys:targetfocus",
        "Target focus",
        "Targets your focus.",
        "targetFocus",
    ),
    (
        "sys:talk",
        "Talk ahead",
        "Talks to someone friendly in front of you and near.",
        "talkAhead",
    ),
    (
        "sys:use",
        "Use ahead",
        "Loots or uses what's in front of you and near.",
        "useAhead",
    ),
    (
        "sys:markmenu",
        "Marker menu",
        "Opens the marker menu, to put a mark over your target that your party sees, or clear marks.",
        "markMenu",
    ),
    (
        "sys:markattack",
        "Order an attack",
        "Marks your target with the attack order, for your party. Only your party's leader can.",
        "mark.attack",
    ),
];

/// Whether `id` is a system action's.
pub fn is_system(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The key action system action `id` runs, if it's one.
pub fn action_of(id: &str) -> Option<&'static str> {
    ACTIONS.iter().find(|a| a.0 == id).map(|a| a.3)
}

/// System action `id`'s name, if it's one.
pub fn name_of(id: &str) -> Option<&'static str> {
    ACTIONS.iter().find(|a| a.0 == id).map(|a| a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_action_runs_its_key_action_and_has_a_name() {
        assert_eq!(action_of("sys:bags"), Some("bags"));
        assert_eq!(action_of("sys:talk"), Some("talkAhead"));
        assert_eq!(action_of("smite"), None);
        assert_eq!(name_of("sys:map"), Some("Quick map"));
        assert_eq!(
            (action_of("sys:map"), action_of("sys:fullmap")),
            (Some("quickMap"), Some("map"))
        );
        assert!(is_system("sys:use") && !is_system("attack"));
        assert_eq!(action_of("sys:markattack"), Some("mark.attack"));
    }
}
