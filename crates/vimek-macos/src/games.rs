//! Popular macOS games that automatically receive game mode when `Settings::known_games` is on.
//!
//! Entries are lowercase bundle identifiers or lowercase application/process names without `.app`.

pub const KNOWN: &[&str] = &[
    // Riot
    "com.riotgames.leagueoflegends.gameclient",
    "league of legends",
    // Valve / Steam native
    "com.valvesoftware.dota2",
    "dota2",
    "cs2",
    "csgo_osx64",
    // Blizzard
    "com.blizzard.worldofwarcraft",
    "world of warcraft",
    "com.blizzard.hearthstone",
    "hearthstone",
    "com.blizzard.starcraft2",
    "starcraft ii",
    // Sandbox & casual
    "com.roblox.robloxplayer",
    "robloxplayer",
    "minecraft",
    "com.relogic.terraria",
    "terraria",
    "com.concernedape.stardewvalley",
    "stardew valley",
    "com.innersloth.amongus",
    "among us",
    "com.factorio.factorio",
    "factorio",
    // RPG / Strategy / Action
    "com.larian.bg3",
    "baldur's gate 3",
    "com.teamcherry.hollowknight",
    "hollow knight",
    "com.aspyr.civ6.appstore",
    "com.aspyr.civ6",
    "civilization vi",
    "com.hellogames.nomanssky",
    "no man's sky",
    "com.facepunch.rust",
    "rust",
    "com.grindinggeargames.pathofexile",
    "path of exile",
    "com.gaijinent.warthunder",
    "war thunder",
    "com.ccpgames.eve",
    "com.square-enix.ffxiv",
    "com.cdprojektred.cyberpunk2077",
    "cyberpunk 2077",
    "jp.co.capcom.revillage",
    "jp.co.capcom.re4",
    "com.hoyoverse.honkaistarrail",
    "com.mihoyo.genshinimpact",
    "com.kurogame.wutheringwaves",
];

/// Normalizes a user-supplied macOS app identifier (bundle ID, `.app` name, or path) to a
/// lowercase comparison token.
pub fn normalize_entry(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    let base = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".app").unwrap_or(&lower).trim().to_string()
}

/// Returns true if either `bundle_id` or `app_name` matches any entry in `list`.
pub fn matches_list(list: &[String], bundle_id: &str, app_name: &str) -> bool {
    let bid = normalize_entry(bundle_id);
    let name = normalize_entry(app_name);
    if bid.is_empty() && name.is_empty() {
        return false;
    }
    list.iter().any(|entry| {
        let e = normalize_entry(entry);
        !e.is_empty() && ((!bid.is_empty() && e == bid) || (!name.is_empty() && e == name))
    })
}

/// Returns true if the active app is one of the known macOS games.
pub fn is_known(bundle_id: &str, app_name: &str) -> bool {
    let bid = normalize_entry(bundle_id);
    let name = normalize_entry(app_name);
    if bid.is_empty() && name.is_empty() {
        return false;
    }
    KNOWN
        .iter()
        .any(|&k| (!bid.is_empty() && k == bid) || (!name.is_empty() && k == name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_entries_are_lowercase_unique() {
        for (i, &entry) in KNOWN.iter().enumerate() {
            assert_eq!(entry, entry.to_ascii_lowercase(), "{entry}");
            assert!(!entry.ends_with(".app"), "{entry}");
            assert!(!KNOWN[..i].contains(&entry), "duplicate {entry}");
        }
        assert!(is_known("com.riotgames.leagueoflegends.gameclient", "League of Legends"));
        assert!(is_known("", "Dota2.app"));
        assert!(!is_known("com.apple.Safari", "Safari"));
    }

    #[test]
    fn matches_bundle_id_or_app_name_with_optional_suffix() {
        let list = vec![
            "com.microsoft.VSCode".to_string(),
            "Terminal.app".to_string(),
        ];
        assert!(matches_list(&list, "com.microsoft.vscode", "Code"));
        assert!(matches_list(&list, "com.apple.Terminal", "Terminal"));
        assert!(!matches_list(&list, "com.apple.Notes", "Notes"));
    }
}
