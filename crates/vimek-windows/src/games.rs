//! Popular games, by executable name, that get game mode without being added by hand
//! (`Settings::known_games`). Names are lowercase, as `system::exe_of` gives them. A name shared
//! by ordinary programs (`javaw.exe` for Minecraft Java, a launcher) is left out: game mode there
//! would change how every such program types.

pub const KNOWN: &[&str] = &[
    // Riot
    "league of legends.exe", // League of Legends, Teamfight Tactics (in a match)
    "valorant-win64-shipping.exe",
    // Valve
    "cs2.exe",
    "csgo.exe",
    "dota2.exe",
    "hl2.exe",
    "tf_win64.exe",
    "deadlock.exe",
    // Shooters and battle royale
    "tslgame.exe", // PUBG: Battlegrounds
    "fortniteclient-win64-shipping.exe",
    "r5apex.exe", // Apex Legends
    "r5apex_dx12.exe",
    "overwatch.exe",
    "rainbowsix.exe",
    "rainbowsix_vulkan.exe",
    "cod.exe", // Call of Duty, Warzone
    "modernwarfare.exe",
    "bf2042.exe",
    "destiny2.exe",
    "escapefromtarkov.exe",
    "deltaforceclient-win64-shipping.exe",
    "marvel-win64-shipping.exe", // Marvel Rivals
    "helldivers2.exe",
    "crossfire.exe", // Đột Kích
    "narakabladepoint.exe",
    "rocketleague.exe",
    // Sports
    "fczf.exe", // FC Online
    "fifa4zf.exe", // FIFA Online 4
    // Role-playing and online worlds
    "genshinimpact.exe",
    "yuanshen.exe",
    "starrail.exe",
    "zenlesszonezero.exe",
    "wow.exe",
    "diablo iv.exe",
    "lostark.exe",
    "blackdesert64.exe",
    "pathofexile.exe",
    "pathofexile_x64.exe",
    "warframe.x64.exe",
    "eldenring.exe",
    "monsterhunterwilds.exe",
    "gta5.exe",
    "gta5_enhanced.exe",
    "palworld-win64-shipping.exe",
    "rustclient.exe",
    "deadbydaylight-win64-shipping.exe",
    // Casual and sandbox
    "robloxplayerbeta.exe",
    "minecraft.windows.exe", // Minecraft for Windows (Bedrock)
    "terraria.exe",
    "stardew valley.exe",
    "among us.exe",
    "hearthstone.exe",
];

/// Whether `exe` (lowercase) is one of the known games.
pub fn is_known(exe: &str) -> bool {
    KNOWN.contains(&exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_lowercase_executables_without_duplicates() {
        for (i, name) in KNOWN.iter().enumerate() {
            assert_eq!(*name, name.to_lowercase(), "{name}");
            assert!(name.ends_with(".exe"), "{name}");
            assert!(!KNOWN[..i].contains(name), "duplicate {name}");
        }
        assert!(is_known("league of legends.exe"));
        assert!(!is_known("javaw.exe"));
        assert!(!is_known("chrome.exe"));
    }
}
